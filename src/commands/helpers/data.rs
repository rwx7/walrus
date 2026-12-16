use anyhow::Context;
use serde_json::Value;
use std::fs;

/// Supported structured formats
pub(crate) enum SourceFormat {
    Json,
    Jsonc,
    Toml,
    Yaml,
    YamlStr,
}

/// parse_spec parses a source specification string into a tuple of
/// (format: String, query: String, path: String).
///
/// Valid formats:
///     FORMAT:.QUERY::PATH
///     FORMAT::PATH
///     .QUERY::PATH
///     PATH
///
/// The format and query may be empty strings.
/// Examples:
/// - "json:.a.b::/tmp/file.json" => (SourceFormat::Json, "a.b", "/tmp/file.json")
/// - "yaml::/tmp/file.txxt" => (SourceFormat::Yaml, "", "/tmp/file.txt")
/// - ".a.b::/tmp/file.yml" => (SourceFormat::Yaml, "a.b", "/tmp/file.yml")
/// - "/tmp/file.yml" => (SourceFormat::Yaml, "", "/tmp/file.yml")
/// - "/tmp/file.json" => (SourceFormat::Json, "", "/tmp/file.json")  (legacy, no '::')
///
/// If format is empty, the format will be inferred from PATH extension.
/// Known extensions are: json, jsonc, toml, yaml=yaml|yml which maps to SourceFormat
fn parse_spec(spec: &str) -> anyhow::Result<(SourceFormat, String, String)> {
    // Check if we have the new format with "::"
    if let Some((left, path)) = spec.split_once("::") {
        if path.is_empty() {
            anyhow::bail!("Source spec missing PATH after '::' in '{}'", spec);
        }

        // Parse left side: may be "", "format", ".query", or "format:.query"
        let (format_str, query) = if left.is_empty() {
            ("", "")
        } else if left.starts_with('.') {
            ("", left.trim_start_matches('.'))
        } else if let Some((f, q)) = left.split_once(":.") {
            (f, q)
        } else {
            (left, "")
        };

        // Convert format_str to SourceFormat
        let format = if format_str.is_empty() {
            infer_format_from_path(path)?
        } else {
            parse_format_str(format_str)?
        };

        Ok((format, query.to_string(), path.to_string()))
    } else {
        // Legacy format: no "::" separator
        // Could be "format:path" or just "path"
        if let Some((format_str, path)) = spec.split_once(':') {
            // Check if this looks like a format prefix
            match format_str {
                "json" | "jsonc" | "toml" | "yaml" | "yml" | "yamlstr" => {
                    let format = parse_format_str(format_str)?;
                    Ok((format, String::new(), path.to_string()))
                }
                _ => {
                    // Not a recognized format, treat the whole thing as a path
                    let format = infer_format_from_path(spec)?;
                    Ok((format, String::new(), spec.to_string()))
                }
            }
        } else {
            // Just a path, infer format
            let format = infer_format_from_path(spec)?;
            Ok((format, String::new(), spec.to_string()))
        }
    }
}

/// The file path a source spec reads, if it reads one at all.
///
/// `None` only for inline data (`yamlstr::`). A spec `parse_spec` rejects is passed
/// through as the path, so an extension-less file (`/etc/passwd`) still has to clear
/// the allowlist; `parse_source` keeps reporting the real parse error once it does.
pub(crate) fn spec_file_path(spec: &str) -> Option<String> {
    let (format, _query, path) = match parse_spec(spec) {
        Ok(spec) => spec,
        Err(_) => return Some(spec.to_string()),
    };
    match format {
        SourceFormat::YamlStr => None,
        _ => Some(path),
    }
}

fn parse_format_str(s: &str) -> anyhow::Result<SourceFormat> {
    match s {
        "json" => Ok(SourceFormat::Json),
        "jsonc" => Ok(SourceFormat::Jsonc),
        "toml" => Ok(SourceFormat::Toml),
        "yaml" | "yml" => Ok(SourceFormat::Yaml),
        "yamlstr" => Ok(SourceFormat::YamlStr),
        _ => anyhow::bail!("Unknown format '{}'", s),
    }
}

fn infer_format_from_path(path: &str) -> anyhow::Result<SourceFormat> {
    if path == "-" {
        anyhow::bail!("Cannot infer type for stdin '-'; please supply a format");
    }
    if let Some(dot) = path.rfind('.') {
        let ext = &path[dot + 1..].to_lowercase();
        match ext.as_str() {
            "json" => Ok(SourceFormat::Json),
            "jsonc" => Ok(SourceFormat::Jsonc),
            "toml" => Ok(SourceFormat::Toml),
            "yaml" | "yml" => Ok(SourceFormat::Yaml),
            _ => anyhow::bail!(
                "Unknown file extension '{}' for path '{}' (use explicit format::PATH)",
                ext,
                path
            ),
        }
    } else {
        anyhow::bail!(
            "Cannot determine source type for '{}'; supply a format or use an extension",
            path
        );
    }
}

/// parse_source parses a source spec and returns a JSON object.
/// See `parse_spec` for format details on source `spec`.
///
/// It converts a file based on the source `spec` format to JSON, converting files of different formats.
/// If a query is present, it resolves the path within the parsed JSON value.
/// yamlstr::LITERAL is also supported for direct YAML literals.
///
/// The return type is a serde_json::Value.
pub fn parse_source(spec: &str) -> anyhow::Result<Value> {
    // Use parse_spec to normalize into (format, query, path)
    let (format, query, path) = parse_spec(spec)?;

    // if format is not YamlStr then use shellexpand::full to expand ~ and env vars
    let path = match format {
        SourceFormat::YamlStr => path,
        _ => shellexpand::full(&path)
            .map_err(|e| anyhow::anyhow!("Failed to expand path {}: {}", path, e))?
            .into_owned(),
    };

    // For yamlstr the "path" is actually the literal content to parse
    let v: Value = match format {
        SourceFormat::Json => {
            let s = fs::read_to_string(&path)
                .with_context(|| format!("Failed to read file {}", path))?;
            serde_json::from_str(&s).context("Failed to parse JSON")?
        }
        SourceFormat::Jsonc => {
            let s = fs::read_to_string(&path)
                .with_context(|| format!("Failed to read file {}", path))?;
            // json5 accepts comments and trailing commas
            let v: serde_json::Value = json5::from_str(&s).context("Failed to parse JSONC")?;
            v
        }
        SourceFormat::Toml => {
            let s = fs::read_to_string(&path)
                .with_context(|| format!("Failed to read file {}", path))?;
            let t: toml::Value = toml::from_str(&s).context("Failed to parse TOML")?;
            serde_json::to_value(t).context("Failed to convert TOML to JSON")?
        }
        SourceFormat::Yaml => {
            let s = fs::read_to_string(&path)
                .with_context(|| format!("Failed to read file {}", path))?;
            serde_yaml::from_str(&s).context("Failed to parse YAML")?
        }
        SourceFormat::YamlStr => {
            //let trimmed = path.trim_matches(|c| c == '"' || c == '\'');
            let trimmed = path.trim();
            serde_yaml::from_str(trimmed).context("Failed to parse yamlstr literal")?
        }
    };

    if !query.is_empty() {
        resolve_path(&v, &query)
            .ok_or_else(|| anyhow::anyhow!("Path not found {} in source", query))
    } else {
        Ok(v)
    }
}

/// Resolve a dot/bracket path into a JSON `Value`.
/// Mirrors the behavior that was previously in `merge.rs`.
pub fn resolve_path(v: &Value, path: &str) -> Option<Value> {
    if path.is_empty() {
        return Some(v.clone());
    }
    // Normalize bracket notation a[0] to a.0
    let mut p = String::new();
    let mut chars = path.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '[' {
            // read until ]
            let mut num = String::new();
            for nc in chars.by_ref() {
                if nc == ']' {
                    break;
                }
                num.push(nc);
            }
            if !p.is_empty() {
                p.push('.');
            }
            p.push_str(&num);
        } else if c == '.' {
            p.push('.');
        } else {
            p.push(c);
        }
    }
    let parts: Vec<&str> = p.split('.').filter(|s| !s.is_empty()).collect();
    let mut cur = v;
    for part in parts {
        if let Ok(idx) = part.parse::<usize>() {
            match cur {
                Value::Array(arr) => {
                    if idx >= arr.len() {
                        return None;
                    }
                    cur = &arr[idx];
                }
                _ => return None,
            }
        } else {
            match cur {
                Value::Object(map) => {
                    if let Some(next) = map.get(part) {
                        cur = next;
                    } else {
                        return None;
                    }
                }
                _ => return None,
            }
        }
    }
    Some(cur.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_spec_format_query_path() {
        let (format, query, path) = parse_spec("json:.a.b::/tmp/file.json").unwrap();
        assert!(matches!(format, SourceFormat::Json));
        assert_eq!(query, "a.b");
        assert_eq!(path, "/tmp/file.json");
    }

    #[test]
    fn test_parse_spec_format_path() {
        let (format, query, path) = parse_spec("yaml::/tmp/file.txt").unwrap();
        assert!(matches!(format, SourceFormat::Yaml));
        assert_eq!(query, "");
        assert_eq!(path, "/tmp/file.txt");
    }

    #[test]
    fn test_parse_spec_query_path() {
        let (format, query, path) = parse_spec(".a.b::/tmp/file.yml").unwrap();
        assert!(matches!(format, SourceFormat::Yaml));
        assert_eq!(query, "a.b");
        assert_eq!(path, "/tmp/file.yml");
    }

    #[test]
    fn test_parse_spec_path_infer_yaml() {
        let (format, query, path) = parse_spec("/tmp/file.yml").unwrap();
        assert!(matches!(format, SourceFormat::Yaml));
        assert_eq!(query, "");
        assert_eq!(path, "/tmp/file.yml");
    }

    #[test]
    fn test_parse_spec_path_infer_json() {
        let (format, query, path) = parse_spec("/tmp/file.json").unwrap();
        assert!(matches!(format, SourceFormat::Json));
        assert_eq!(query, "");
        assert_eq!(path, "/tmp/file.json");
    }

    #[test]
    fn test_parse_spec_legacy_json_prefix() {
        let (format, query, path) = parse_spec("json:/tmp/file.json").unwrap();
        assert!(matches!(format, SourceFormat::Json));
        assert_eq!(query, "");
        assert_eq!(path, "/tmp/file.json");
    }

    #[test]
    fn test_parse_spec_legacy_yamlstr_prefix() {
        let (format, query, path) = parse_spec("yamlstr:{name: 'value'}").unwrap();
        assert!(matches!(format, SourceFormat::YamlStr));
        assert_eq!(query, "");
        assert_eq!(path, "{name: 'value'}");
    }

    #[test]
    fn test_parse_spec_infer_jsonc() {
        let (format, query, path) = parse_spec("/tmp/file.jsonc").unwrap();
        assert!(matches!(format, SourceFormat::Jsonc));
        assert_eq!(query, "");
        assert_eq!(path, "/tmp/file.jsonc");
    }

    #[test]
    fn test_parse_spec_infer_toml() {
        let (format, query, path) = parse_spec("/tmp/file.toml").unwrap();
        assert!(matches!(format, SourceFormat::Toml));
        assert_eq!(query, "");
        assert_eq!(path, "/tmp/file.toml");
    }

    #[test]
    fn test_parse_spec_unknown_extension() {
        let result = parse_spec("/tmp/file.unknown");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_spec_empty_path_after_separator() {
        let result = parse_spec("json::");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_spec_yamlstr() {
        let (format, query, path) = parse_spec("yamlstr:{name: 'foo'}").unwrap();
        assert!(matches!(format, SourceFormat::YamlStr));
        assert_eq!(query, "");
        assert_eq!(path, "{name: 'foo'}");
    }
}
