use material_colors::color::Argb;
use material_colors::dynamic_color::Variant;
use material_colors::scheme::Scheme;
use material_colors::theme::ThemeBuilder;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Scheme variant (tonal_spot, vibrant, expressive, content, neutral,
/// monochrome, fidelity, fruit_salad, rainbow).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Serialize, Deserialize)]
pub struct ColorPalette {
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
pub struct Metadata {
    source_color: String,
    variant: String,
    mode: Mode,
    format: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Theme {
    pub metadata: Metadata,
    pub palette: ColorPalette,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom: Option<BTreeMap<String, serde_json::Value>>,
}

fn hex_to_argb(hex: &str) -> Result<Argb, anyhow::Error> {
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

fn parse_style(style: &str) -> Result<Variant, anyhow::Error> {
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
        _ => bail!(
            "Invalid style '{}'. Must be one of: tonal_spot, vibrant, expressive, content, neutral, monochrome, fidelity, fruit_salad, rainbow",
            style
        ),
    }
}

/// Generate a Material Design color theme from a source color.
pub fn generate_theme(
    source_color: &str,
    variant: &str,
    mode: Mode,
) -> Result<Theme, anyhow::Error> {
    let source_color = hex_to_argb(source_color)?;
    let style = parse_style(variant)?;

    let builder = ThemeBuilder::with_source(source_color).variant(style);
    let theme = builder.build();

    let selected_scheme = match mode {
        Mode::Dark => &theme.schemes.dark,
        Mode::Light => &theme.schemes.light,
    };

    let palette = scheme_to_palette(selected_scheme);

    let metadata = Metadata {
        source_color: format!("#{:02x}{:02x}{:02x}", source_color.red, source_color.green, source_color.blue),
        variant: variant.to_string(),
        mode,
        format: "json".to_string(),
    };

    Ok(Theme {
        metadata,
        palette,
        custom: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_theme_dark() {
        let theme = generate_theme("#6750a4", "tonal_spot", Mode::Dark).unwrap();
        assert_eq!(theme.metadata.source_color, "#6750a4");
        assert_eq!(theme.metadata.variant, "tonal_spot");
        assert_eq!(theme.metadata.mode, Mode::Dark);
        assert!(!theme.palette.primary.is_empty());
    }

    #[test]
    fn test_generate_theme_light() {
        let theme = generate_theme("#6750a4", "tonal_spot", Mode::Light).unwrap();
        assert_eq!(theme.metadata.mode, Mode::Light);
        assert!(!theme.palette.background.is_empty());
        assert!(!theme.palette.surface.is_empty());
    }

    #[test]
    fn test_generate_theme_invalid_variant() {
        let result = generate_theme("#6750a4", "not_a_variant", Mode::Dark);
        assert!(result.is_err());
    }
}
