use crate::color::hct::{get_alpha, parse_color, to_rgba};
use crate::commands::helpers::parse_source;
use anyhow::{Context, Result};
use clap::Parser;
use comfy_table::{Cell, Color as CColor, ContentArrangement, Row, Table};
use serde_json::Value;

/// Options for print output
pub struct PrintOptions {
    pub hcl: bool,
}

#[derive(Parser, Debug, Clone)]
#[clap(about = "Print color names and hex values from a JSON file")]
pub struct PrintArgs {
    /// Source spec to a structured file (reads from stdin if not provided)
    pub file: Option<String>,
    /// Output style: plain (default), tab, or tab_ascii
    #[clap(long, value_parser = ["plain", "tab", "tab_ascii"], default_value = "plain")]
    pub style: String,
    /// Filter pattern (case-insensitive wildcard, e.g. "*.bg*" or multi "quantize,chroma")
    #[clap(short, long)]
    pub filter: Option<String>,
    /// Show HCT column (hue, chroma, tone)
    #[clap(long)]
    pub hct: bool,
}

/// Recursively traverse JSON, printing a table row for each leaf value
/// style: "plain" (no borders), "tab" (UTF-8 borders), or "tab_ascii" (ASCII borders)
pub fn run_print(args: PrintArgs) -> Result<()> {
    let source_spec = match &args.file {
        Some(path) => path,
        None => {
            use std::io::Read;
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .context("Failed to read from stdin")?;
            &format!("yamlstr::{}", buf)
        }
    };
    let json = parse_source(source_spec).context("Failed to parse source spec")?;
    let style = &args.style;
    let filter = args.filter.as_deref();
    let opts = PrintOptions { hcl: args.hct };
    let mut table = Table::new();
    match style.as_str() {
        "plain" => {
            table.load_preset(comfy_table::presets::NOTHING);
        }
        "tab" => {
            table.load_preset(comfy_table::presets::UTF8_FULL);
        }
        "tab_ascii" => {
            table.load_preset(comfy_table::presets::ASCII_FULL);
        }
        _ => {
            table.load_preset(comfy_table::presets::NOTHING);
        }
    }
    table.set_content_arrangement(ContentArrangement::Dynamic);
    if opts.hcl {
        table.set_header(vec![
            Cell::new("Swatch").fg(CColor::White),
            Cell::new("Path").fg(CColor::White),
            Cell::new("Value").fg(CColor::White),
            Cell::new("HCT").fg(CColor::White),
        ]);
    } else {
        table.set_header(vec![
            Cell::new("Swatch").fg(CColor::White),
            Cell::new("Path").fg(CColor::White),
            Cell::new("Value").fg(CColor::White),
        ]);
    }

    // Nested walker that accepts a compiled filter closure for efficiency.
    fn walk(
        value: &Value,
        path: &mut Vec<String>,
        table: &mut Table,
        filter_fn: &dyn Fn(&str) -> bool,
        hcl_col: bool,
    ) {
        match value {
            Value::Object(map) => {
                for (k, v) in map {
                    path.push(k.clone());
                    walk(v, path, table, filter_fn, hcl_col);
                    path.pop();
                }
            }
            Value::Array(arr) => {
                for (i, v) in arr.iter().enumerate() {
                    path.push(i.to_string());
                    walk(v, path, table, filter_fn, hcl_col);
                    path.pop();
                }
            }
            Value::String(s) => {
                let path_str = path.join(".");
                if !filter_fn(&path_str) {
                    return;
                }
                if let Some(hct) = parse_color(s) {
                    let (r, g, b, _a) = to_rgba(hct);
                    let h = (hct.hue() + 360.0) % 360.0;
                    let c = hct.chroma();
                    let t = hct.tone();
                    let a = get_alpha(hct);
                    // Pad to align the = and decimals
                    let hct_str = if a < 1.0 {
                        format!("t={:>5.2} c={:>5.2} h={:>7.2} a={:>5.2}", t, c, h, a)
                    } else {
                        format!("t={:>5.2} c={:>5.2} h={:>7.2}", t, c, h)
                    };
                    if hcl_col {
                        table.add_row(Row::from(vec![
                            Cell::new("    ").bg(CColor::Rgb { r, g, b }),
                            Cell::new(path_str),
                            Cell::new(s),
                            Cell::new(hct_str),
                        ]));
                    } else {
                        table.add_row(Row::from(vec![
                            Cell::new("    ").bg(CColor::Rgb { r, g, b }),
                            Cell::new(path_str),
                            Cell::new(s),
                        ]));
                    }
                } else if hcl_col {
                    table.add_row(Row::from(vec![
                        Cell::new("").fg(CColor::Rgb {
                            r: 120,
                            g: 120,
                            b: 120,
                        }),
                        Cell::new(path_str),
                        Cell::new(s),
                        Cell::new("").fg(CColor::Rgb {
                            r: 120,
                            g: 120,
                            b: 120,
                        }),
                    ]));
                } else {
                    table.add_row(Row::from(vec![
                        Cell::new("").fg(CColor::Rgb {
                            r: 120,
                            g: 120,
                            b: 120,
                        }),
                        Cell::new(path_str),
                        Cell::new(s),
                    ]));
                }
            }
            other => {
                let path_str = path.join(".");
                if !filter_fn(&path_str) {
                    return;
                }
                let type_label = match other {
                    Value::Number(_) => " (number)",
                    Value::Bool(_) => " (boolean)",
                    Value::Null => " (nil)",
                    _ => "",
                };
                let value_str = format!("{} {}", other, type_label);
                if hcl_col {
                    table.add_row(Row::from(vec![
                        Cell::new("").fg(CColor::Rgb {
                            r: 120,
                            g: 120,
                            b: 120,
                        }),
                        Cell::new(path_str),
                        Cell::new(value_str),
                        Cell::new("").fg(CColor::Rgb {
                            r: 120,
                            g: 120,
                            b: 120,
                        }),
                    ]));
                } else {
                    table.add_row(Row::from(vec![
                        Cell::new("").fg(CColor::Rgb {
                            r: 120,
                            g: 120,
                            b: 120,
                        }),
                        Cell::new(path_str),
                        Cell::new(value_str),
                    ]));
                }
            }
        }
    }

    // Internal helper: match a single pattern (already lowercased) against text (lowercased)
    fn single_match(p: &str, text: &str) -> bool {
        let p_bytes = p.as_bytes();
        let t_bytes = text.as_bytes();
        let (mut pi, mut ti) = (0usize, 0usize);
        let (mut star_idx, mut match_idx) = (None::<usize>, 0usize);
        while ti < t_bytes.len() {
            if pi < p_bytes.len() && (p_bytes[pi] == b'?' || p_bytes[pi] == t_bytes[ti]) {
                pi += 1;
                ti += 1;
            } else if pi < p_bytes.len() && p_bytes[pi] == b'*' {
                star_idx = Some(pi);
                pi += 1;
                match_idx = ti;
            } else if let Some(si) = star_idx {
                // backtrack: assume '*' consumes one more char
                pi = si + 1;
                match_idx += 1;
                ti = match_idx;
            } else {
                return false;
            }
        }
        // skip remaining '*' in pattern
        while pi < p_bytes.len() && p_bytes[pi] == b'*' {
            pi += 1;
        }
        pi == p_bytes.len()
    }

    // Precompile filter into a closure that performs case-insensitive, multi-pattern matching.
    let filter_fn: Box<dyn Fn(&str) -> bool> = if let Some(pat) = filter {
        let patterns: Vec<String> = pat
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| format!("*{}*", s).to_ascii_lowercase())
            .collect();
        Box::new(move |text: &str| {
            let t = text.to_ascii_lowercase();
            for p in &patterns {
                if single_match(p, &t) {
                    return true;
                }
            }
            false
        })
    } else {
        Box::new(|_text: &str| true)
    };

    let mut path = Vec::new();
    walk(&json, &mut path, &mut table, &*filter_fn, opts.hcl);
    println!("{}", table);
    Ok(())
}
