use crate::commands::helpers::{parse_source, resolve_path};
use anyhow::{Context, Result};
use clap::Parser;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;

#[derive(Parser, Debug, Clone)]
#[clap(about = "Merge structured inputs into a template object")]
pub struct MergeArgs {
    /// Output file (optional)
    #[clap(short, long)]
    pub output: Option<String>,
    /// Positional arguments: one or more `SOURCE_SPEC` of the form `NAME=SOURCE`,
    /// followed by a final `TEMPLATE` expression (YAML/JSON-like).
    /// Example: a=file.json b=yamlstr:'{}' '{A: $a, B: $b}'
    pub args: Vec<String>,
}

fn merge_values(target: &mut serde_json::Map<String, Value>, src: &Value) -> Result<()> {
    match src {
        Value::Object(map) => {
            for (k, v) in map.iter() {
                target.insert(k.clone(), v.clone());
            }
            Ok(())
        }
        _ => anyhow::bail!("Cannot spread non-object value"),
    }
}

fn process_template(node: &Value, vars: &BTreeMap<String, Value>) -> Result<Value> {
    match node {
        Value::Object(map) => {
            let mut out_map = serde_json::Map::new();
            // We need to process entries in order, handling spreads
            for (k, v) in map.iter() {
                if k.starts_with('$') && k.ends_with("...") {
                    // spread into parent
                    let inner = &k[1..k.len() - 3]; // strip $ and ...
                    let parts: Vec<&str> = inner.splitn(2, '.').collect();
                    let var = parts[0];
                    let path = if parts.len() > 1 { parts[1] } else { "" };
                    let val = vars
                        .get(var)
                        .ok_or_else(|| anyhow::anyhow!("Unknown variable ${}", var))?;
                    let resolved = if path.is_empty() {
                        val.clone()
                    } else {
                        resolve_path(val, path)
                            .ok_or_else(|| anyhow::anyhow!("Path not found {} in ${}", path, var))?
                    };
                    merge_values(&mut out_map, &resolved)?;
                } else {
                    // regular key
                    let new_key = k.clone();
                    let new_val = match v {
                        Value::String(s) if s.starts_with('$') => {
                            // variable substitution
                            let inner = &s[1..];
                            let parts: Vec<&str> = inner.splitn(2, '.').collect();
                            let var = parts[0];
                            let path = if parts.len() > 1 { parts[1] } else { "" };
                            let val = vars
                                .get(var)
                                .ok_or_else(|| anyhow::anyhow!("Unknown variable ${}", var))?;
                            if path.is_empty() {
                                val.clone()
                            } else {
                                resolve_path(val, path).ok_or_else(|| {
                                    anyhow::anyhow!("Path not found {} in ${}", path, var)
                                })?
                            }
                        }
                        other => process_template(other, vars)?,
                    };
                    out_map.insert(new_key, new_val);
                }
            }
            Ok(Value::Object(out_map))
        }
        Value::Array(arr) => {
            let mut out = Vec::new();
            for item in arr.iter() {
                out.push(process_template(item, vars)?);
            }
            Ok(Value::Array(out))
        }
        Value::String(s) if s.starts_with('$') => {
            let inner = &s[1..];
            let parts: Vec<&str> = inner.splitn(2, '.').collect();
            let var = parts[0];
            let path = if parts.len() > 1 { parts[1] } else { "" };
            let val = vars
                .get(var)
                .ok_or_else(|| anyhow::anyhow!("Unknown variable ${}", var))?;
            if path.is_empty() {
                Ok(val.clone())
            } else {
                resolve_path(val, path)
                    .ok_or_else(|| anyhow::anyhow!("Path not found {} in ${}", path, var))
            }
        }
        other => Ok(other.clone()),
    }
}

pub fn run_merge(args: MergeArgs) -> Result<()> {
    if args.args.len() < 2 {
        anyhow::bail!("merge requires at least one SOURCE_SPEC and a TEMPLATE");
    }
    let template = args.args.last().unwrap().as_str();
    let vars = args.args[..args.args.len() - 1].to_vec();
    // parse variables
    let mut var_map: BTreeMap<String, Value> = BTreeMap::new();
    for entry in vars.iter() {
        // expect NAME=SOURCE
        let mut split = entry.splitn(2, '=');
        let name = split
            .next()
            .ok_or_else(|| anyhow::anyhow!("Invalid var: {}", entry))?;
        let src = split
            .next()
            .ok_or_else(|| anyhow::anyhow!("Invalid var (missing '='): {}", entry))?;
        let v = parse_source(src).with_context(|| format!("Parsing source for var {}", name))?;
        var_map.insert(name.to_string(), v);
    }

    // parse template via YAML to allow relaxed object literals
    let tpl_val: Value =
        serde_yaml::from_str(template).context("Failed to parse template as YAML/JSON")?;

    let result = process_template(&tpl_val, &var_map)?;

    let out_str = serde_json::to_string_pretty(&result)?;
    if let Some(path) = &args.output {
        fs::write(path, out_str).with_context(|| format!("Failed to write to {}", path))?;
    } else {
        println!("{}", out_str);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_yamlstr_var_and_spread() {
        let v = parse_source("yamlstr:{foo: bar, arr: [1,2]}").unwrap();
        let mut map = BTreeMap::new();
        map.insert("v".to_string(), v);
        let tpl = "{ result: $v }";
        let out = process_template(&serde_yaml::from_str(tpl).unwrap(), &map).unwrap();
        assert!(out.get("result").is_some());
    }

    #[test]
    fn test_file_json_and_template() {
        let mut f = NamedTempFile::new().unwrap();
        write!(f, r#"{{"a": {{"b": 1}}, "x": 2}}"#).unwrap();
        let path = f.path().to_str().unwrap().to_string();
        let src = format!("json::{}", path);
        let v = parse_source(&src).unwrap();
        let mut vars = BTreeMap::new();
        vars.insert("s".to_string(), v);
        let tpl = "{ foo: $s.a.b, whole: $s }";
        let tpl_val: Value = serde_yaml::from_str(tpl).unwrap();
        let out = process_template(&tpl_val, &vars).unwrap();
        assert_eq!(out.get("foo").unwrap(), &Value::Number(1.into()));
    }
}
