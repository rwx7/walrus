use crate::commands::helpers::parse_source;
use anyhow::{Context, Result};
use clap::Parser;
use clap::ValueEnum;
use material_colors::color::Argb;
use material_colors::dynamic_color::Variant;
use material_colors::scheme::Scheme;
use material_colors::theme::{CustomColor, ThemeBuilder};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Light,
    Dark,
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Mode::Light => write!(f, "light"),
            Mode::Dark => write!(f, "dark"),
        }
    }
}

#[derive(Parser, Debug, Clone)]
#[clap(about = "Generate a color scheme based on Material Design colors")]
#[clap(long_about = r##"
Generate a color scheme based on Material Design colors

Examples:
  # Generate a theme from a source color and structured custom colors file
  walrus gen-material "#6750a4" --custom-colors colors.yaml

  # Use a JSON file and select a nested path with a fragment
  walrus gen-material "#6750a4" --custom-colors json:theme.json#brand.colors

  # Inline YAML and disable blending
  walrus gen-material "#6750a4" --custom-colors "yamlstr:{accent: '#ff0000'}" --no-blend
"##)]
pub struct Args {
    /// Source color in CSS hex format (e.g., #6750a4)
    pub source_color: String,

    /// Scheme variant (tonal_spot, vibrant, expressive, content, neutral, monochrome, fidelity, fruit_salad, rainbow)
    #[clap(short = 's', long, default_value = "tonal_spot")]
    pub variant: String,

    /// Theme mode (light or dark)
    #[clap(short, long, default_value = "dark")]
    pub mode: Mode,

    /// Output file path (if not specified, prints to stdout)
    #[clap(short, long)]
    pub output: Option<PathBuf>,

    /// Custom key-value pairs to include in the theme JSON
    #[clap(long)]
    pub custom: Vec<String>,

    /// Path or source spec for structured custom colors (see merge --var logic)
    #[clap(long)]
    pub custom_colors: Option<String>,

    /// Whether to blend custom colors with the source color
    #[clap(long)]
    pub no_blend: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct ColorPalette {
    primary: String,
    on_primary: String,
    primary_container: String,
    on_primary_container: String,
    primary_fixed: String,
    primary_fixed_dim: String,
    on_primary_fixed: String,
    on_primary_fixed_variant: String,
    secondary: String,
    on_secondary: String,
    secondary_container: String,
    on_secondary_container: String,
    secondary_fixed: String,
    secondary_fixed_dim: String,
    on_secondary_fixed: String,
    on_secondary_fixed_variant: String,
    tertiary: String,
    on_tertiary: String,
    tertiary_container: String,
    on_tertiary_container: String,
    tertiary_fixed: String,
    tertiary_fixed_dim: String,
    on_tertiary_fixed: String,
    on_tertiary_fixed_variant: String,
    background: String,
    on_background: String,
    surface: String,
    on_surface: String,
    surface_variant: String,
    on_surface_variant: String,
    surface_tint: String,
    surface_container: String,
    surface_container_high: String,
    surface_container_highest: String,
    surface_container_low: String,
    surface_container_lowest: String,
    surface_dim: String,
    surface_bright: String,
    outline: String,
    outline_variant: String,
    error: String,
    on_error: String,
    error_container: String,
    on_error_container: String,
    scrim: String,
    shadow: String,
    inverse_surface: String,
    inverse_on_surface: String,
    inverse_primary: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Metadata {
    source_color: String,
    variant: String,
    mode: Mode,
    format: String,
}

use std::collections::BTreeMap;

#[derive(Debug, Serialize, Deserialize)]
struct Theme {
    metadata: Metadata,
    palette: ColorPalette,
    #[serde(skip_serializing_if = "Option::is_none")]
    custom: Option<BTreeMap<String, serde_json::Value>>,
}

// struct StructuredField {
//     key: String,
//     value: String,
//     comment: String,
// }

fn hex_to_argb(hex: &str) -> Result<Argb> {
    let hex = hex.trim_start_matches('#');

    anyhow::ensure!(hex.len() == 6, "Hex color must be 6 characters long");

    let r = u8::from_str_radix(&hex[0..2], 16).context("Invalid hex color")?;
    let g = u8::from_str_radix(&hex[2..4], 16).context("Invalid hex color")?;
    let b = u8::from_str_radix(&hex[4..6], 16).context("Invalid hex color")?;

    Ok(Argb::new(255, r, g, b))
}

fn argb_to_hex(argb: Argb) -> String {
    format!("#{:02x}{:02x}{:02x}", argb.red, argb.green, argb.blue)
}

fn scheme_to_palette(scheme: &Scheme) -> ColorPalette {
    ColorPalette {
        primary: argb_to_hex(scheme.primary),
        on_primary: argb_to_hex(scheme.on_primary),
        primary_container: argb_to_hex(scheme.primary_container),
        on_primary_container: argb_to_hex(scheme.on_primary_container),
        primary_fixed: argb_to_hex(scheme.primary_fixed),
        primary_fixed_dim: argb_to_hex(scheme.primary_fixed_dim),
        on_primary_fixed: argb_to_hex(scheme.on_primary_fixed),
        on_primary_fixed_variant: argb_to_hex(scheme.on_primary_fixed_variant),
        secondary: argb_to_hex(scheme.secondary),
        on_secondary: argb_to_hex(scheme.on_secondary),
        secondary_container: argb_to_hex(scheme.secondary_container),
        on_secondary_container: argb_to_hex(scheme.on_secondary_container),
        secondary_fixed: argb_to_hex(scheme.secondary_fixed),
        secondary_fixed_dim: argb_to_hex(scheme.secondary_fixed_dim),
        on_secondary_fixed: argb_to_hex(scheme.on_secondary_fixed),
        on_secondary_fixed_variant: argb_to_hex(scheme.on_secondary_fixed_variant),
        tertiary: argb_to_hex(scheme.tertiary),
        on_tertiary: argb_to_hex(scheme.on_tertiary),
        tertiary_container: argb_to_hex(scheme.tertiary_container),
        on_tertiary_container: argb_to_hex(scheme.on_tertiary_container),
        tertiary_fixed: argb_to_hex(scheme.tertiary_fixed),
        tertiary_fixed_dim: argb_to_hex(scheme.tertiary_fixed_dim),
        on_tertiary_fixed: argb_to_hex(scheme.on_tertiary_fixed),
        on_tertiary_fixed_variant: argb_to_hex(scheme.on_tertiary_fixed_variant),
        background: argb_to_hex(scheme.background),
        on_background: argb_to_hex(scheme.on_background),
        surface: argb_to_hex(scheme.surface),
        on_surface: argb_to_hex(scheme.on_surface),
        surface_variant: argb_to_hex(scheme.surface_variant),
        on_surface_variant: argb_to_hex(scheme.on_surface_variant),
        surface_tint: argb_to_hex(scheme.surface_tint),
        surface_container: argb_to_hex(scheme.surface_container),
        surface_container_high: argb_to_hex(scheme.surface_container_high),
        surface_container_highest: argb_to_hex(scheme.surface_container_highest),
        surface_container_low: argb_to_hex(scheme.surface_container_low),
        surface_container_lowest: argb_to_hex(scheme.surface_container_lowest),
        surface_dim: argb_to_hex(scheme.surface_dim),
        surface_bright: argb_to_hex(scheme.surface_bright),
        outline: argb_to_hex(scheme.outline),
        outline_variant: argb_to_hex(scheme.outline_variant),
        error: argb_to_hex(scheme.error),
        on_error: argb_to_hex(scheme.on_error),
        error_container: argb_to_hex(scheme.error_container),
        on_error_container: argb_to_hex(scheme.on_error_container),
        scrim: argb_to_hex(scheme.scrim),
        shadow: argb_to_hex(scheme.shadow),
        inverse_surface: argb_to_hex(scheme.inverse_surface),
        inverse_on_surface: argb_to_hex(scheme.inverse_on_surface),
        inverse_primary: argb_to_hex(scheme.inverse_primary),
    }
}

fn parse_style(style: &str) -> Result<Variant> {
    match style.to_lowercase().as_str() {
        "tonal_spot" | "tonalspot" => Ok(Variant::TonalSpot),
        "vibrant" => Ok(Variant::Vibrant),
        "expressive" => Ok(Variant::Expressive),
        "content" => Ok(Variant::Content),
        "neutral" => Ok(Variant::Neutral),
        "monochrome" => Ok(Variant::Monochrome),
        "fidelity" => Ok(Variant::Fidelity),
        "fruit_salad" | "fruitsalad" => Ok(Variant::FruitSalad),
        "rainbow" => Ok(Variant::Rainbow),
        _ => anyhow::bail!(
            "Invalid style '{}'. Must be one of: tonal_spot, vibrant, expressive, content, neutral, monochrome, fidelity, fruit_salad, rainbow",
            style
        ),
    }
}

fn output_json(theme: &Theme, pretty: bool) -> Result<String> {
    if pretty {
        serde_json::to_string_pretty(theme).context("Failed to serialize JSON")
    } else {
        serde_json::to_string(theme).context("Failed to serialize JSON")
    }
}

/// Build and serialize a Material theme (tonal_spot variant) from a source hex.
/// Shared by `gen-material`-shape consumers (e.g. `air`). `dark` picks the scheme.
pub fn build_theme_json(source_hex: &str, dark: bool) -> Result<String> {
    let argb = hex_to_argb(source_hex)?;
    let builder = ThemeBuilder::with_source(argb).variant(Variant::TonalSpot);
    let theme = builder.build();
    let scheme = if dark {
        &theme.schemes.dark
    } else {
        &theme.schemes.light
    };
    let palette = scheme_to_palette(scheme);
    let metadata = Metadata {
        source_color: source_hex.to_string(),
        variant: "tonal_spot".to_string(),
        mode: if dark { Mode::Dark } else { Mode::Light },
        format: "json".to_string(),
    };
    let theme = Theme {
        metadata,
        palette,
        custom: None,
    };
    output_json(&theme, true)
}

pub fn run_gen_material(args: Args) -> Result<()> {
    let custom_pairs = args
        .custom
        .iter()
        .filter_map(|s| {
            let mut split = s.splitn(2, '=');
            match (split.next(), split.next()) {
                (Some(k), Some(v)) => Some((k.to_string(), v.to_string())),
                _ => None,
            }
        })
        .collect::<Vec<(String, String)>>();

    let source_color = hex_to_argb(&args.source_color)?;

    // Parse style
    let style = parse_style(&args.variant)?;

    let mut builder = ThemeBuilder::with_source(source_color).variant(style);

    // apply core overrides if present in args.custom (optional; already existing code
    // supports custom key/values as JSON map — we only wire structured custom colors below)

    // If user provided a structured custom-colors source, parse and collect top-level
    // string values that look like hex colors and add them as CustomColor entries.
    // collect JSON representation for output (so CLI shows what was added)
    let mut added_custom_json: serde_json::Map<String, serde_json::Value> = serde_json::Map::new();

    if let Some(spec) = args.custom_colors {
        // parse using unified source-spec grammar, see helpers::parse_spec
        let parsed = parse_source(&spec).context("Failed to parse custom-colors source")?;
        let v = parsed;

        if let serde_json::Value::Object(map) = v {
            let mut custom_vec: Vec<CustomColor> = Vec::new();
            for (k, val) in map.into_iter() {
                if let serde_json::Value::String(s) = val {
                    // accept #RRGGBB or RRGGBB
                    let hex = s.trim();
                    let hex_trim = hex.trim_start_matches('#');
                    if hex_trim.len() == 6
                        && let Ok(argb) = hex_to_argb(&format!("#{hex_trim}"))
                    {
                        // use CLI flag to determine blending
                        custom_vec.push(CustomColor {
                            value: argb,
                            name: k.clone(),
                            blend: !args.no_blend,
                        });

                        let mut obj = serde_json::Map::new();
                        obj.insert(
                            "color".to_string(),
                            serde_json::Value::String(format!("#{hex_trim}")),
                        );
                        obj.insert("blend".to_string(), serde_json::Value::Bool(!args.no_blend));
                        added_custom_json.insert(k.clone(), serde_json::Value::Object(obj));
                    }
                }
            }
            if !custom_vec.is_empty() {
                builder = builder.custom_colors(custom_vec);
            }
        }
    }

    let theme = builder.build();

    let selected_scheme = match args.mode {
        Mode::Dark => &theme.schemes.dark,
        Mode::Light => &theme.schemes.light,
    };

    // pretty print serialized palette for debugging using serde_json::to_string_pretty
    // eprintln!(
    //     "Selected scheme: {}",
    //     serde_json::to_string_pretty(&selected_scheme).unwrap()
    // );

    let palette = scheme_to_palette(selected_scheme);

    let metadata = Metadata {
        source_color: args.source_color.clone(),
        variant: args.variant.clone(),
        mode: args.mode,
        format: "json".to_string(),
    };

    // Marshal custom key-value pairs into a map, parsing values as JSON if possible
    let mut custom_map = serde_json::Map::new();
    for (k, v) in &custom_pairs {
        let val = if let Ok(json) = serde_json::from_str(v) {
            json
        } else {
            serde_json::Value::String(v.clone())
        };
        custom_map.insert(k.clone(), val);
    }

    // merge the structured custom colors into the custom map under key "custom_colors"
    if !added_custom_json.is_empty() {
        custom_map.insert(
            "custom_colors".to_string(),
            serde_json::Value::Object(added_custom_json),
        );
    }

    let output = Theme {
        metadata,
        palette,
        custom: if custom_map.is_empty() {
            None
        } else {
            Some(std::collections::BTreeMap::from_iter(custom_map))
        },
    };

    // Always output JSON
    let output_str = output_json(&output, true)?;

    // Write output
    if let Some(path) = args.output {
        fs::write(&path, &output_str)
            .with_context(|| format!("Failed to write to file: {}", path.display()))?;
        eprintln!("✓ Theme written to {}", path.display());
    } else {
        println!("{}", output_str);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use tempfile::NamedTempFile;

    #[test]
    fn test_gen_material_with_custom_colors_yamlstr() {
        let mut out = NamedTempFile::new().unwrap();
        let out_path = out.path().to_path_buf();

        let args = Args {
            source_color: "#6750a4".to_string(),
            variant: "tonal_spot".to_string(),
            mode: Mode::Light,
            output: Some(out_path.clone()),
            custom: vec![],
            custom_colors: Some("yamlstr:{accent: '#ff0000'}".to_string()),
            no_blend: false,
        };

        run_gen_material(args).expect("run_gen_material failed");

        let mut s = String::new();
        out.read_to_string(&mut s).unwrap();
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        // ensure custom.custom_colors.accent exists and has blend=true
        let custom = v
            .get("custom")
            .and_then(|c| c.as_object())
            .expect("custom missing");
        let cc = custom
            .get("custom_colors")
            .and_then(|c| c.as_object())
            .expect("custom_colors missing");
        let accent = cc
            .get("accent")
            .and_then(|a| a.as_object())
            .expect("accent missing");
        assert_eq!(
            accent.get("color").and_then(|c| c.as_str()).unwrap(),
            "#ff0000"
        );
        assert!(accent.get("blend").and_then(|b| b.as_bool()).unwrap());
    }

    #[test]
    fn test_gen_material_with_custom_colors_json_fragment() {
        use std::io::Write;
        // create a JSON file with nested structure
        let mut f = NamedTempFile::new().unwrap();
        write!(f, "{{\"brand\":{{\"colors\":{{\"accent\":\"#00ff00\"}}}}}}").unwrap();
        let path = f.path().to_str().unwrap().to_string();

        let mut out = NamedTempFile::new().unwrap();
        let out_path = out.path().to_path_buf();

        // use `json:.brand.colors::PATH` to indicate format=json and query=brand.colors
        let spec = format!("json:.brand.colors::{}", path);

        let args = Args {
            source_color: "#6750a4".to_string(),
            variant: "tonal_spot".to_string(),
            mode: Mode::Light,
            output: Some(out_path.clone()),
            custom: vec![],
            custom_colors: Some(spec),
            no_blend: false,
        };

        run_gen_material(args).expect("run_gen_material failed");

        let mut s = String::new();
        out.read_to_string(&mut s).unwrap();
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        let custom = v
            .get("custom")
            .and_then(|c| c.as_object())
            .expect("custom missing");
        let cc = custom
            .get("custom_colors")
            .and_then(|c| c.as_object())
            .expect("custom_colors missing");
        let accent = cc
            .get("accent")
            .and_then(|a| a.as_object())
            .expect("accent missing");
        assert_eq!(
            accent.get("color").and_then(|c| c.as_str()).unwrap(),
            "#00ff00"
        );
        assert!(accent.get("blend").and_then(|b| b.as_bool()).unwrap());
    }

    #[test]
    fn test_gen_material_with_custom_colors_no_blend() {
        use std::io::Write;
        // create a simple JSON file
        let mut f = NamedTempFile::new().unwrap();
        write!(f, "{{\"accent\":\"#112233\"}}").unwrap();
        let path = f.path().to_str().unwrap().to_string();

        let mut out = NamedTempFile::new().unwrap();
        let out_path = out.path().to_path_buf();

        let spec = format!("json::{}", path);

        let args = Args {
            source_color: "#6750a4".to_string(),
            variant: "tonal_spot".to_string(),
            mode: Mode::Light,
            output: Some(out_path.clone()),
            custom: vec![],
            custom_colors: Some(spec),
            no_blend: true,
        };

        run_gen_material(args).expect("run_gen_material failed");

        let mut s = String::new();
        out.read_to_string(&mut s).unwrap();
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        let custom = v
            .get("custom")
            .and_then(|c| c.as_object())
            .expect("custom missing");
        let cc = custom
            .get("custom_colors")
            .and_then(|c| c.as_object())
            .expect("custom_colors missing");
        let accent = cc
            .get("accent")
            .and_then(|a| a.as_object())
            .expect("accent missing");
        assert_eq!(
            accent.get("color").and_then(|c| c.as_str()).unwrap(),
            "#112233"
        );
        assert!(!accent.get("blend").and_then(|b| b.as_bool()).unwrap());
    }

    #[test]
    fn build_theme_json_shape_and_mode() {
        let dark = build_theme_json("#6750a4", true).unwrap();
        let v: serde_json::Value = serde_json::from_str(&dark).unwrap();
        assert_eq!(v["metadata"]["source_color"], "#6750a4");
        assert_eq!(v["metadata"]["variant"], "tonal_spot");
        assert_eq!(v["metadata"]["mode"], "dark");
        assert!(v["palette"]["primary"].as_str().unwrap().starts_with('#'));
        assert!(v["palette"]["surface"].as_str().is_some());
        assert!(v.get("custom").is_none());

        let light = build_theme_json("#6750a4", false).unwrap();
        let lv: serde_json::Value = serde_json::from_str(&light).unwrap();
        assert_eq!(lv["metadata"]["mode"], "light");
        assert_ne!(v["palette"]["primary"], lv["palette"]["primary"]);
    }
}
