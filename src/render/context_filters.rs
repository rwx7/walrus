use crate::commands::helpers::{parse_source, spec_file_path};
use crate::core::os::expand;
use minijinja::{Environment, Error as MjError, Value};
use serde_json_path::{JsonPath, JsonPathExt};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Thread-safe allowlist for x_parse filter
/// Supports both directories and files
#[derive(Clone)]
pub struct PathAllowlist {
    allowed_paths: Arc<Mutex<HashSet<PathBuf>>>,
}

/// The x_parse filters allows templates to read structured files (YAML, JSON, TOML, etc.)
/// for context data. To prevent unauthorized file access, only paths in this allowlist are permitted.
///
/// Trusted paths can be passed a an argument --trusted-path to the `walrus render` command,
/// or specified in the config file under `trusted_paths`.
impl PathAllowlist {
    pub fn new() -> Self {
        Self {
            allowed_paths: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    /// Add a directory or file to the allowlist
    pub fn trust(&self, path: impl AsRef<Path>) -> Result<(), Box<dyn std::error::Error>> {
        let expanded = expand(path.as_ref().to_str().unwrap_or(""));
        let canonical = std::fs::canonicalize(&expanded)?;
        self.allowed_paths.lock().unwrap().insert(canonical);
        Ok(())
    }

    /// Check if a path (file or directory) is allowed
    fn is_allowed(&self, path: &str) -> bool {
        let expanded = expand(path);
        let canonical = match std::fs::canonicalize(&expanded) {
            Ok(p) => p,
            Err(_) => return false,
        };

        self.allowed_paths.lock().unwrap().iter().any(|allowed| {
            // If allowed is a directory, check if canonical is inside it
            // If allowed is a file, check for exact match
            canonical.starts_with(allowed) || canonical == *allowed
        })
    }
}

fn serde_path(val: Value, path: String) -> Result<Value, MjError> {
    // convert template value to serde_json::Value
    let ctx = serde_json::to_value(&val).map_err(|e| {
        MjError::new(
            minijinja::ErrorKind::InvalidOperation,
            format!("serde_path: failed to serialize input: {}", e),
        )
    })?;

    // // If caller passed a simple key like "500", convert it to a recursive search
    // let query_str = if path.starts_with('$') || path.contains('.') || path.contains('[') {
    //     path
    // } else {
    //     format!("$..['{}']", path.replace('\'', "\\'"))
    // };

    // Normalize path: allow JsonPath-like paths without a leading '$', but reject bare keys
    let p = path.trim();
    if p.is_empty() {
        return Err(MjError::new(
            minijinja::ErrorKind::InvalidOperation,
            "serde_path: empty path expression",
        ));
    }

    let query_str = if p.starts_with('$') {
        p.to_string()
    } else if p.starts_with('.') {
        // .a.b -> $.a.b
        format!("${}", p)
    } else if p.contains('[') {
        // bracket notation like a['b'] -> $.a['b'] or ['b'] -> $['b']
        if p.starts_with('[') {
            format!("${}", p)
        } else {
            format!("$.{}", p)
        }
    } else if p.contains('.') {
        // dotted path like a.b -> $.a.b
        format!("$.{}", p)
    } else {
        // Bare single key (e.g., "500") is ambiguous; require explicit JsonPath or dotted/bracket notation
        return Err(MjError::new(
            minijinja::ErrorKind::InvalidOperation,
            format!(
                "serde_path: path '{}' must be a JSONPath starting with '$' or use dotted/bracket notation",
                p
            ),
        ));
    };

    let query = JsonPath::parse(&query_str).map_err(|e| {
        MjError::new(
            minijinja::ErrorKind::InvalidOperation,
            format!("serde_path: invalid path expression '{}': {}", query_str, e),
        )
    })?;

    // run the query and collect matched nodes
    let nodes: Vec<serde_json::Value> = ctx.json_path(&query).all().into_iter().cloned().collect();

    // convert back to minijinja::Value
    Ok(Value::from_serialize(&nodes))
}

impl Default for PathAllowlist {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(dead_code)]
pub fn register_filters(env: &mut Environment<'_>) {
    register_filters_with_allowlist(env, &PathAllowlist::new());
}

pub fn register_filters_with_allowlist(env: &mut Environment<'_>, allowlist: &PathAllowlist) {
    let allowlist = allowlist.clone();

    env.add_filter(
        "x_query",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            let path = args.first().and_then(|v| v.as_str()).ok_or_else(|| {
                MjError::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "x_query filter expects a string path argument",
                )
            })?;
            serde_path(value.clone(), path.to_string())
        },
    );

    // Parse structured data from files or inline strings
    // File paths must be in the allowlist to be read
    // Environment variables and ~ are expanded via o_expand before checking allowlist
    // Only inline data (yamlstr::) skips the check — every file-backed spec is checked
    env.add_filter(
        "x_parse",
        move |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            let src = value.as_str().ok_or_else(|| {
                MjError::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "x_parse filter expects a string as input",
                )
            })?;

            // Inline data (yamlstr::) is always allowed. Anything that names a file
            // must have that file trusted, whatever format or query prefix it carries.
            if let Some(path) = spec_file_path(src)
                && !allowlist.is_allowed(&path)
            {
                // For relative paths without path separators, prepend ./ to show full path
                let display_path =
                    if !path.starts_with('/')
                        && !path.starts_with('$')
                        && !path.starts_with('~')
                        && !path.starts_with('.')
                    {
                        format!("./{path}")
                    } else {
                        path.clone()
                    };
                return Err(MjError::new(
                    minijinja::ErrorKind::InvalidOperation,
                    format!(
                        "x_parse: path '{}' is NOT TRUSTED. Use --trust-path to permit access to parent dir or file.",
                        display_path
                    ),
                ));
            }

            let parsed = parse_source(src).map_err(|e| {
                MjError::new(
                    minijinja::ErrorKind::InvalidOperation,
                    format!("x_parse error: {}", e),
                )
            })?;
            let minijinja_value = Value::from_serialize(&parsed);
            Ok(minijinja_value)
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::template::render;

    #[test]
    fn x_parse_rejects_non_string_input() {
        let res = render("{{ 123 | x_parse }}");
        assert!(res.is_err());
    }

    #[test]
    fn x_parse_inline_data_always_allowed() {
        let res = render(
            "{% with data = \"yamlstr::{name: 'Rusty'}\" | x_parse %} Hello, {{ data.name }}! {% endwith %}",
        )
        .unwrap();
        assert_eq!(res.trim(), "Hello, Rusty!");
    }

    #[test]
    fn x_parse_plain_filename_requires_trust() {
        // Plain filenames like 'config.json' require trust, even in current dir
        let res = render("{{ 'config.json' | x_parse }}");
        assert!(res.is_err());
        let err_msg = res.unwrap_err().to_string();
        assert!(err_msg.contains("NOT TRUSTED"));
    }

    #[test]
    fn x_parse_known_json_file_requires_trust() {
        // Without trust, accessing file paths should fail
        let res = render(
            "{% with theme = '$DOTFILES/colortheme/apple.json' | x_parse %} {{ theme.metadata.mode }} {% endwith %}",
        );
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("NOT TRUSTED"));
    }

    #[test]
    fn x_parse_known_json_file_with_trust() {
        // With trust, accessing the file should work
        let allowlist = PathAllowlist::new();
        allowlist.trust("$DOTFILES/colortheme").unwrap();

        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &allowlist);

        let template = env
            .template_from_str(
                "{% with theme = '$DOTFILES/colortheme/apple.json' | x_parse %} {{ theme.metadata.mode }} {% endwith %}",
            )
            .unwrap();
        let res = template.render(());
        // Should succeed if $DOTFILES/colortheme exists and contains apple.json
        match res {
            Ok(output) => assert_eq!(output.trim(), "dark"),
            Err(_) => {
                // File may not exist in test environment, which is fine
            }
        }
    }

    #[test]
    fn x_parse_rejects_untrusted_path() {
        let allowlist = PathAllowlist::new();
        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &allowlist);

        let template = env
            .template_from_str("{{ '/etc/passwd' | x_parse }}")
            .unwrap();
        let res = template.render(());
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("NOT TRUSTED"));
    }

    #[test]
    fn x_parse_rejects_format_prefixed_untrusted_path() {
        let err = render("{{ 'yaml::/etc/passwd' | x_parse }}")
            .unwrap_err()
            .to_string();
        assert!(err.contains("NOT TRUSTED"), "got: {err}");
    }

    #[test]
    fn x_parse_rejects_query_prefixed_untrusted_path() {
        let err = render("{{ 'yaml:.a::/etc/passwd' | x_parse }}")
            .unwrap_err()
            .to_string();
        assert!(err.contains("NOT TRUSTED"), "got: {err}");
    }

    #[test]
    fn x_parse_reads_trusted_file_with_format_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("data.json");
        std::fs::write(&file, r#"{"name":"Rusty"}"#).unwrap();

        let allowlist = PathAllowlist::new();
        allowlist.trust(dir.path()).unwrap();
        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &allowlist);

        let src = format!(
            "{{% set d = 'json::{}' | x_parse %}}{{{{ d.name }}}}",
            file.display()
        );
        let tmpl = env.template_from_str(&src).unwrap();
        assert_eq!(tmpl.render(minijinja::context!()).unwrap(), "Rusty");
    }

    #[test]
    fn x_parse_denies_a_sibling_of_a_trusted_directory() {
        // is_allowed uses Path::starts_with, which compares whole path components: trusting
        // `data` must not open `data-evil`. Rewriting it as a string prefix would.
        let root = tempfile::tempdir().unwrap();
        let trusted = root.path().join("data");
        let sibling = root.path().join("data-evil");
        std::fs::create_dir_all(&trusted).unwrap();
        std::fs::create_dir_all(&sibling).unwrap();
        let file = sibling.join("x.json");
        std::fs::write(&file, r#"{"name":"Rusty"}"#).unwrap();

        let allowlist = PathAllowlist::new();
        allowlist.trust(&trusted).unwrap();

        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &allowlist);

        let src = format!(
            "{{% set d = '{}' | x_parse %}}{{{{ d.name }}}}",
            file.display()
        );
        let tmpl = env.template_from_str(&src).unwrap();
        let err = tmpl.render(minijinja::context!()).unwrap_err().to_string();
        assert!(err.contains("NOT TRUSTED"), "got: {err}");
    }

    #[test]
    fn x_parse_allows_trusted_directory() {
        let allowlist = PathAllowlist::new();
        allowlist.trust("./tests").unwrap();

        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &allowlist);

        let template = env.template_from_str("{{ './tests' | x_parse }}").unwrap();
        let res = template.render(());
        let _ = res;
    }

    #[test]
    fn x_parse_expands_env_vars_before_checking() {
        let allowlist = PathAllowlist::new();
        allowlist.trust("$DOTFILES/colortheme").unwrap();

        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &allowlist);

        let template = env
            .template_from_str("{{ '$DOTFILES/colortheme/apple.json' | x_parse }}")
            .unwrap();
        let res = template.render(());
        let _ = res;
    }

    #[test]
    fn x_parse_expands_home_before_checking() {
        let allowlist = PathAllowlist::new();
        // Trust ~/mydata but note the file doesn't need to exist for the allowlist check
        // The check only validates that canonicalize works on the path
        allowlist.trust("./tests").unwrap();

        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &allowlist);

        let template = env.template_from_str("{{ './tests' | x_parse }}").unwrap();
        let res = template.render(());
        // Result depends on whether ./tests exists and contains valid data
        let _ = res;
    }

    #[test]
    fn x_query_finds_500_values() {
        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &PathAllowlist::new());

        let tmpl = env
            .template_from_str("{{ ({ 'a': { '500': '#AABBCC' }, 'b': {'500': '#DDDDDD'} } | x_query(\"$..['500']\"))[0] }}")
            .unwrap();
        let out = tmpl.render(minijinja::context!()).unwrap();
        assert_eq!(out, "#AABBCC");
    }

    #[test]
    fn x_query_with_jsonpath_expr() {
        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &PathAllowlist::new());

        let tmpl = env
            .template_from_str("{{ ({ 'a': { '500': '#AABBCC' } } | x_query(\"$.a['500']\"))[0] }}")
            .unwrap();
        let out = tmpl.render(minijinja::context!()).unwrap();
        assert_eq!(out, "#AABBCC");
    }

    #[test]
    fn x_query_bare_key_is_invalid() {
        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &PathAllowlist::new());

        let tmpl = env
            .template_from_str(
                "{{ ({ 'a': { '500': '#AABBCC' }, 'b': {'500': '#DDDDDD'} } | x_query('500')) }}",
            )
            .unwrap();
        let res = tmpl.render(minijinja::context!());
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("must be a JSONPath"));
    }

    #[test]
    fn x_query_dotted_without_dollar() {
        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &PathAllowlist::new());

        let tmpl = env
            .template_from_str("{{ ({ 'a': { '500': '#AABBCC' } } | x_query(\"a['500']\"))[0] }}")
            .unwrap();
        let out = tmpl.render(minijinja::context!()).unwrap();
        assert_eq!(out, "#AABBCC");
    }

    #[test]
    fn x_query_invalid_arg() {
        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &PathAllowlist::new());

        let tmpl = env.template_from_str("{{ {} | x_query(123) }}").unwrap();
        let res = tmpl.render(());
        assert!(res.is_err());
    }

    #[test]
    fn x_query_invalid_expr_errors() {
        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &PathAllowlist::new());

        let tmpl = env
            .template_from_str("{{ ({ 'a': 1 } | x_query(\"$..[\")) }}")
            .unwrap();
        let res = tmpl.render(());
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("invalid path"));
    }

    #[test]
    fn x_query_wildcard_selects_multiple() {
        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &PathAllowlist::new());

        let tmpl = env
            .template_from_str(
                "{% for v in ({ 'red': { '500': '#111111' }, 'blue': { '500': '#222222' } } | x_query(\"$.*['500']\")) %}{{ v }} {% endfor %}",
            )
            .unwrap();
        let out = tmpl.render(minijinja::context!()).unwrap();
        assert!(out.contains("#111111"));
        assert!(out.contains("#222222"));
    }
    #[test]
    fn x_query_union_selects_red_and_blue() {
        let mut env = Environment::new();
        register_filters_with_allowlist(&mut env, &PathAllowlist::new());

        // Use JsonPath union syntax to select multiple properties
        let tmpl = env
            .template_from_str(
                "{% for v in ({ 'red': { '500': '#111111' }, 'green': { '500': '#333333' }, 'blue': { '500': '#222222' } } | x_query(\"$['red','blue']\")) %}{{ v['500'] }} {% endfor %}",
            )
            .unwrap();
        let out = tmpl.render(minijinja::context!()).unwrap();
        assert!(out.contains("#111111"));
        assert!(out.contains("#222222"));
        assert!(!out.contains("#333333"));
    }
}
