use crate::core::file_path::tildify;
use crate::core::os::expand;
use minijinja::{Environment, Value};
use std::env;
use std::path::Path;

fn expand_filter(value: Value, _args: &[Value]) -> Result<Value, minijinja::Error> {
    let s = value.as_str().unwrap_or("");
    Ok(Value::from(expand(s)))
}

fn tildify_filter(value: Value, _args: &[Value]) -> Result<Value, minijinja::Error> {
    let s = match value.as_str() {
        Some(s) => s,
        None => return Ok(Value::from(None::<String>)),
    };
    Ok(Value::from(tildify(Path::new(s))))
}

// Path relative to $HOME, mirroring homebase's fp.RelHome: `$HOME/dotfiles`
// -> "dotfiles". Paths outside $HOME are returned unchanged.
fn relhome_filter(value: Value, _args: &[Value]) -> Result<Value, minijinja::Error> {
    let s = match value.as_str() {
        Some(s) => s,
        None => return Ok(Value::from(None::<String>)),
    };
    let home = env::var("HOME").unwrap_or_default();
    if home.is_empty() {
        return Ok(Value::from(s));
    }
    if s == home {
        return Ok(Value::from("."));
    }
    match s.strip_prefix(home.as_str()) {
        // boundary check: "/home/user2" is not under "/home/user"
        Some(rest) if rest.starts_with('/') => Ok(Value::from(rest.trim_start_matches('/'))),
        _ => Ok(Value::from(s)),
    }
}

fn env_filter(value: Value, _args: &[Value]) -> Result<Value, minijinja::Error> {
    // If the provided value is not a string, return None
    let key = match value.as_str() {
        Some(s) => s,
        None => return Ok(Value::from(None::<String>)),
    };
    if key.is_empty() {
        return Ok(Value::from(None::<String>));
    }
    match env::var(key) {
        Ok(v) => Ok(Value::from(v)),
        Err(_) => Ok(Value::from("")),
    }
}

pub fn register_filters(env: &mut Environment<'_>) {
    env.add_filter("o_expand", expand_filter);
    env.add_filter("o_env", env_filter);
    env.add_filter("o_tildify", tildify_filter);
    env.add_filter("o_relhome", relhome_filter);
}
