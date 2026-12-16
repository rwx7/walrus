use heck::*;
use minijinja::{Environment, Value};

fn contains(args: &[Value]) -> Result<Value, minijinja::Error> {
    let s = args.first().and_then(|v| v.as_str()).unwrap_or("");
    let substring = args.get(1).and_then(|v| v.as_str()).unwrap_or("");
    Ok(Value::from(s.contains(substring)))
}

// Check if string starts with substring (function version)
// Example: {{ s_starts_with("hello", "he") }} -> true
fn starts_with(args: &[Value]) -> Result<Value, minijinja::Error> {
    let s = args.first().and_then(|v| v.as_str()).unwrap_or("");
    let substring = args.get(1).and_then(|v| v.as_str()).unwrap_or("");
    Ok(Value::from(s.starts_with(substring)))
}

// Check if string ends with substring (function version)
// Example: {{ s_ends_with("hello", "lo") }} -> true
fn ends_with(args: &[Value]) -> Result<Value, minijinja::Error> {
    let s = args.first().and_then(|v| v.as_str()).unwrap_or("");
    let substring = args.get(1).and_then(|v| v.as_str()).unwrap_or("");
    Ok(Value::from(s.ends_with(substring)))
}

pub fn register_filters(env: &mut Environment<'_>) {
    // Convert string to kebab-case (lowercase with hyphens)
    // Example: {{ "HelloWorld" | s_kebab }} -> "hello-world"
    env.add_filter("s_kebab", |s: String| s.to_kebab_case());

    // Convert string to snake_case (lowercase with underscores)
    // Example: {{ "HelloWorld" | s_snake }} -> "hello_world"
    env.add_filter("s_snake", |s: String| s.to_snake_case());

    // Convert string to SHOUTY_SNAKE_CASE (uppercase with underscores)
    // Example: {{ "HelloWorld" | s_shouty_snake }} -> "HELLO_WORLD"
    env.add_filter("s_shouty_snake", |s: String| s.to_shouty_snake_case());

    // Convert string to UpperCamelCase
    // Example: {{ "hello world" | s_pascal }} -> "HelloWorld"
    env.add_filter("s_pascal", |s: String| s.to_upper_camel_case());

    // Convert string to lowerCamelCase
    // Example: {{ "hello world" | s_camel }} -> "helloWorld"
    env.add_filter("s_camel", |s: String| s.to_lower_camel_case());

    // Convert string to SHOUTY-KEBAB-CASE (uppercase with hyphens)
    // Example: {{ "hello world" | s_shouty_kebab }} -> "HELLO-WORLD"
    env.add_filter("s_shouty_kebab", |s: String| s.to_shouty_kebab_case());

    // Convert string to Train-Case (title case with hyphens)
    // Example: {{ "hello world" | s_train }} -> "Hello-World"
    env.add_filter("s_train", |s: String| s.to_train_case());

    // Convert string to title case
    // Example: {{ "hello world" | s_title }} -> "Hello World"
    env.add_filter("s_title", |s: String| s.to_title_case());

    // Trim whitespace from both ends of string
    // Example: {{ "  hello  " | s_trim }} -> "hello"
    env.add_filter("s_trim", |s: String| s.trim().to_string());

    // Trim whitespace from left end of string
    // Example: {{ "  hello" | s_ltrim }} -> "hello"
    env.add_filter("s_ltrim", |s: String| s.trim_start().to_string());

    // Trim whitespace from right end of string
    // Example: {{ "hello  " | s_rtrim }} -> "hello"
    env.add_filter("s_rtrim", |s: String| s.trim_end().to_string());

    // Center string in field of given width with optional fill character
    // Example: {{ "hi" | s_center(5, "*") }} -> "**hi*"
    env.add_filter(
        "s_center",
        |value: &Value, args: &[Value]| -> Result<Value, minijinja::Error> {
            let s = value.as_str().unwrap_or("").to_string();
            if s.is_empty() {
                return Err(minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "s_center: input string cannot be empty",
                ));
            }
            let width = args
                .first()
                .and_then(|v| v.as_i64())
                .unwrap_or(s.len() as i64) as usize;
            let fillchar = args
                .get(1)
                .and_then(|v| v.as_str())
                .unwrap_or(" ")
                .to_string();
            if fillchar.is_empty() {
                return Err(minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "s_center: fill character cannot be empty",
                ));
            }
            let fill = fillchar.chars().next().unwrap_or(' ');
            let total_pad = width.saturating_sub(s.len());
            let left_pad = total_pad / 2;
            let right_pad = total_pad - left_pad;
            let left = fill.to_string().repeat(left_pad);
            let right = fill.to_string().repeat(right_pad);
            Ok(Value::from(format!("{}{}{}", left, s, right)))
        },
    );

    // Reverse the characters in string
    // Example: {{ "hello" | s_reverse }} -> "olleh"
    env.add_filter("s_reverse", |s: String| s.chars().rev().collect::<String>());

    // Repeat string given number of times
    // Example: {{ "ha" | s_repeat(3) }} -> "hahaha"
    env.add_filter(
        "s_repeat",
        |value: &Value, args: &[Value]| -> Result<Value, minijinja::Error> {
            let s = value.as_str().unwrap_or("").to_string();
            if s.is_empty() {
                return Err(minijinja::Error::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "s_repeat: input string cannot be empty",
                ));
            }
            let count = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as usize;
            Ok(Value::from(s.repeat(count)))
        },
    );

    // Register boolean-returning filters as functions too for convenience
    // Functions can be called as: s_contains("hello", "ell") instead of "hello" | s_contains("ell")

    // Check if string contains substring (function version)
    // Example: {{ s_contains("hello", "ell") }} -> true
    register_filter_and_function!(env, "s_contains", contains);

    // Check if string starts with substring (function version)
    // Example: {{ s_starts_with("hello", "he") }} -> true
    register_filter_and_function!(env, "s_starts_with", starts_with);

    // Check if string ends with substring (function version)
    // Example: {{ s_ends_with("hello", "lo") }} -> true
    register_filter_and_function!(env, "s_ends_with", ends_with);
}

#[cfg(test)]
mod tests {
    use super::*;
    use minijinja::Environment;

    fn setup_env() -> Environment<'static> {
        let mut env = Environment::new();
        register_filters(&mut env);
        env
    }

    #[test]
    fn test_s_kebab() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'HelloWorld' | s_kebab }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "hello-world");
    }

    #[test]
    fn test_s_snake() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'HelloWorld' | s_snake }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "hello_world");
    }

    #[test]
    fn test_s_shouty_snake() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'HelloWorld' | s_shouty_snake }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "HELLO_WORLD");
    }

    #[test]
    fn test_s_pascal() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'hello world' | s_pascal }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "HelloWorld");
    }

    #[test]
    fn test_s_camel() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'hello world' | s_camel }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "helloWorld");
    }

    #[test]
    fn test_s_shouty_kebab() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'hello world' | s_shouty_kebab }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "HELLO-WORLD");
    }

    #[test]
    fn test_s_train() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'hello world' | s_train }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "Hello-World");
    }

    #[test]
    fn test_s_title() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'hello world' | s_title }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "Hello World");
    }

    #[test]
    fn test_s_trim() {
        let env = setup_env();
        let template = env.template_from_str("{{ '  hello  ' | s_trim }}").unwrap();
        assert_eq!(template.render(()).unwrap(), "hello");
    }

    #[test]
    fn test_s_ltrim() {
        let env = setup_env();
        let template = env.template_from_str("{{ '  hello' | s_ltrim }}").unwrap();
        assert_eq!(template.render(()).unwrap(), "hello");
    }

    #[test]
    fn test_s_rtrim() {
        let env = setup_env();
        let template = env.template_from_str("{{ 'hello  ' | s_rtrim }}").unwrap();
        assert_eq!(template.render(()).unwrap(), "hello");
    }

    #[test]
    fn test_s_center() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'hi' | s_center(5, '*') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "*hi**");
    }

    #[test]
    fn test_s_reverse() {
        let env = setup_env();
        let template = env.template_from_str("{{ 'hello' | s_reverse }}").unwrap();
        assert_eq!(template.render(()).unwrap(), "olleh");
    }

    #[test]
    fn test_s_repeat() {
        let env = setup_env();
        let template = env.template_from_str("{{ 'ha' | s_repeat(3) }}").unwrap();
        assert_eq!(template.render(()).unwrap(), "hahaha");
    }

    #[test]
    fn test_s_contains() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'hello' | s_contains('ell') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "true");
    }

    #[test]
    fn test_s_starts_with() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'hello' | s_starts_with('he') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "true");

        let template = env
            .template_from_str("{{ 'hello' | s_starts_with('lo') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "false");
    }

    #[test]
    fn test_s_ends_with() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ 'hello' | s_ends_with('lo') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "true");

        let template = env
            .template_from_str("{{ 'hello' | s_ends_with('he') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "false");
    }

    #[test]
    fn test_s_contains_function() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ s_contains('hello', 'ell') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "true");

        let template = env
            .template_from_str("{{ s_contains('hello', 'xyz') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "false");
    }

    #[test]
    fn test_s_starts_with_function() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ s_starts_with('hello', 'he') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "true");

        let template = env
            .template_from_str("{{ s_starts_with('hello', 'lo') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "false");
    }

    #[test]
    fn test_s_ends_with_function() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ s_ends_with('hello', 'lo') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "true");

        let template = env
            .template_from_str("{{ s_ends_with('hello', 'he') }}")
            .unwrap();
        assert_eq!(template.render(()).unwrap(), "false");
    }

    #[test]
    fn test_s_center_empty_string_error() {
        let env = setup_env();
        let template = env
            .template_from_str("{{ '' | s_center(5, '*') }}")
            .unwrap();
        assert!(template.render(()).is_err());
    }

    #[test]
    fn test_s_repeat_empty_string_error() {
        let env = setup_env();
        let template = env.template_from_str("{{ '' | s_repeat(3) }}").unwrap();
        assert!(template.render(()).is_err());
    }
}
