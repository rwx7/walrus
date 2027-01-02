// base-only build: items used solely by wallpaper-gated commands

#![cfg_attr(not(feature = "wallpaper"), allow(dead_code))]
use crate::core::dim;
use anyhow::{Result, anyhow};
use config::{self as config_crate, Config as ConfigBuilder, Environment, File};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

/// Alignment options for band positioning along the bar axis
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
#[allow(dead_code)]
pub enum Alignment {
    Start,
    Middle,
    End,
}

/// Band configuration for airo command (user-facing, flexible input)
#[derive(Clone, Debug, Deserialize, Serialize)]
#[allow(dead_code)]
pub struct UserBand {
    /// Unit position along the bar axis - can be percentage string or pixel count
    /// If None, alignment must be Some
    #[serde(default)]
    pub u: Option<String>,

    /// Alignment mode: "start", "middle", or "end" along the bar axis
    /// If None, u must be Some
    #[serde(default)]
    pub align: Option<String>,

    /// Height of rectangular band body - can be percentage string or pixel count
    pub width: String,

    /// Opacity of the band
    pub opacity: f32,
}

/// Band configuration for airo command (resolved, concrete values)
#[derive(Clone, Debug, Deserialize, Serialize)]
#[allow(dead_code)]
pub struct Band {
    /// Unit position along the bar axis (always pixels after resolution, if specified)
    pub u: Option<i32>,

    /// Alignment mode enum (validated during resolution, if specified)
    pub align: Option<Alignment>,

    /// Height of rectangular band body (always pixels after resolution)
    pub width: u32,

    /// Opacity of the band
    pub opacity: f32,
}

#[allow(dead_code)]
impl Band {
    /// Determine if bar is vertical based on rect dimensions
    pub fn is_vertical(bar_rect: &dim::Rect) -> bool {
        bar_rect.height > bar_rect.width
    }

    /// Calculate end cap width based on diagonal angle and band width
    /// cap_width = band.width / tan(diagonal_angle)
    fn calc_cap_width(band_width: u32, diagonal_angle: f32) -> f32 {
        let radians = diagonal_angle.to_radians();
        let tan_theta = radians.tan();
        band_width as f32 / tan_theta
    }

    /// Compute the actual x (or y for vertical) position for this band
    /// based on alignment or explicit u value
    pub fn compute_position(&self, bar_rect: &dim::Rect, diagonal_angle: f32) -> Result<i32> {
        // Check that at least one of u or align is specified
        if self.u.is_none() && self.align.is_none() {
            return Err(anyhow!(
                "Band must specify either 'u' (position) or 'align' (alignment)"
            ));
        }

        // If u is specified, use it directly
        if let Some(position) = self.u {
            return Ok(position);
        }

        // Otherwise, compute from alignment
        let cap_width = Self::calc_cap_width(self.width, diagonal_angle);
        let is_vertical = Self::is_vertical(bar_rect);

        let position = match self.align {
            Some(Alignment::Start) => {
                // Band flush to start edge, with cap extending beyond
                -(cap_width as i32)
            }
            Some(Alignment::Middle) => {
                // Band centered on axis
                let bar_size = if is_vertical {
                    bar_rect.height as i32
                } else {
                    bar_rect.width as i32
                };
                (bar_size - self.width as i32) / 2
            }
            Some(Alignment::End) => {
                // Band flush to end edge, with cap extending beyond
                let bar_size = if is_vertical {
                    bar_rect.height as i32
                } else {
                    bar_rect.width as i32
                };
                bar_size - self.width as i32 - cap_width as i32
            }
            None => unreachable!(), // Already checked above
        };

        Ok(position)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Blur {
    pub heavy_radius: u32,
    pub heavy_shrink_factor: u32,
    pub light_radius: u32,
    pub light_shrink_factor: u32,
    pub bleed_multiplier: f32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[allow(dead_code)]
pub struct Corner {
    pub top_left: u32,
    pub top_right: u32,
    pub bottom_left: u32,
    pub bottom_right: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Gloss {
    pub alpha: [f32; 2],
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Noise {
    pub intensity: f32,
    pub probability: f32,
    pub seed: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
/// These are thin diagonal lines with random opacity and width, drawn on top of the bands.
pub struct Outline {
    /// Main color for outline borders (hex color code)
    pub highlight_rgba: String,
    /// Secondary color for outline shadows (hex color code)
    pub shadow_rgba: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
/// These are thin diagonal lines with random opacity and width, drawn on top of the bands.
pub struct Striations {
    /// Whether to enable random striations across the bar for added texture.
    pub enabled: bool,
    // Alpha range for striations (e.g. [0.1, 0.5] means each striation will have a random opacity between 0.1 and 0.5)
    pub alpha: [f32; 2],
    /// Width range in pixels for striations (e.g. [1, 3] means each striation will have a random width between 1 and 3 pixels)
    pub width: [f32; 2],
    /// Frequency is the number of striations per 100 pixels, spread across the bar. Higher frequency means more striations.
    pub frequency: f32,
}

/// Custom deserializers for configuration fields
mod size_serde {
    use serde::{self, Deserialize, Deserializer, Serialize, Serializer};

    /// Validate that size string has the format "WIDTHxHEIGHT" (e.g., "1366x768")
    fn validate_size_format(s: &str) -> Result<(), String> {
        if s.is_empty() {
            return Err("Size cannot be empty".to_string());
        }
        let parts: Vec<&str> = s.split('x').collect();
        if parts.len() != 2 {
            return Err(format!(
                "Invalid size format '{}' (expected 'WIDTHxHEIGHT', e.g. '1366x768')",
                s
            ));
        }
        if parts[0].parse::<u32>().is_err() || parts[1].parse::<u32>().is_err() {
            return Err(format!(
                "Invalid size '{}': width and height must be positive integers",
                s
            ));
        }
        Ok(())
    }

    pub fn serialize<S>(value: &Option<String>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        value.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = Option::<String>::deserialize(deserializer)?;
        if let Some(ref size_str) = s {
            validate_size_format(size_str).map_err(serde::de::Error::custom)?;
        }
        Ok(s)
    }
}

mod bar_serde {
    use serde::{self, Deserialize, Deserializer, Serialize, Serializer};

    /// Validate that bar string has the format "X,Y,W,H" with optional % units
    /// (e.g., "0,0,100%,24" or "10,20,800,600")
    fn validate_bar_format(s: &str) -> Result<(), String> {
        if s.is_empty() {
            return Err("Bar cannot be empty".to_string());
        }
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() != 4 {
            return Err(format!(
                "Invalid bar format '{}' (expected 'X,Y,WIDTH,HEIGHT' with optional %, e.g., '0,0,100%,24')",
                s
            ));
        }
        for (i, part) in parts.iter().enumerate() {
            let part_trimmed = part.trim();
            let without_percent = part_trimmed.trim_end_matches('%');
            if without_percent.parse::<u32>().is_err() {
                let field = ["X", "Y", "WIDTH", "HEIGHT"][i];
                return Err(format!(
                    "Invalid bar {}: '{}' is not a valid number",
                    field, part_trimmed
                ));
            }
        }
        Ok(())
    }

    pub fn serialize<S>(value: &Option<String>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        value.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = Option::<String>::deserialize(deserializer)?;
        if let Some(ref bar_str) = s {
            validate_bar_format(bar_str).map_err(serde::de::Error::custom)?;
        }
        Ok(s)
    }
}

/// Airo command configuration (user-facing, flexible input)
#[derive(Clone, Debug, Deserialize, Serialize)]
#[allow(dead_code)]
pub struct UserAiroConfig {
    pub bands: Vec<UserBand>,
    pub noise: Noise,
    pub blur: Blur,
    #[serde(default, with = "size_serde")]
    pub size: Option<String>,
    #[serde(default, with = "bar_serde")]
    pub bar: Option<String>,

    pub band_show_min: u32,
    pub bar_corner_radius: u32,
    pub base_opacity: f32,
    pub blur_saturation_boost: f32,
    pub diagonal_angle: f32,
    pub diagonal_shine_factor: f32,
    pub gloss: Gloss,
    pub gamma: f32,
    pub tint_rgba: String,
    pub outline: Outline,
    pub striations: Striations,

    #[serde(default)]
    pub is_debug: bool,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode_overrides: Option<HashMap<String, Value>>,
}

/// Airo command configuration (resolved, concrete values)
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct ResolvedAiroConfig {
    pub bands: Vec<Band>,
    pub noise: Noise,
    pub blur: Blur,
    pub size: Option<dim::Resolution>,
    pub bar: Option<dim::Rect>,

    pub band_show_min: u32,
    pub bar_corner_radius: u32,
    pub base_opacity: f32,
    pub blur_saturation_boost: f32,
    pub diagonal_angle: f32,
    pub diagonal_shine_factor: f32,
    pub gloss: Gloss,
    pub gamma: f32,
    pub tint_rgba: String,
    pub outline: Outline,
    pub striations: Striations,

    pub is_debug: bool,
}

impl UserAiroConfig {
    #[allow(dead_code)]
    pub(crate) fn apply_overrides(&mut self, overrides: &Value) {
        let base_value = serde_json::to_value(&*self).expect("Failed to serialize UserAiroConfig");
        let mut merged = base_value;
        deep_merge(&mut merged, overrides);
        *self =
            serde_json::from_value(merged).expect("Failed to deserialize merged UserAiroConfig");
    }

    /// Parse a size string (eg. "2560x1440") and set `self.size`.
    /// Validates format: must be "WIDTHxHEIGHT" with positive integers.
    #[allow(dead_code)]
    pub fn parse_size(&mut self, s: &str) -> Result<()> {
        let s = s.trim();
        if s.is_empty() {
            return Err(anyhow!("Empty size string"));
        }
        let parts: Vec<&str> = s.split('x').collect();
        if parts.len() != 2 {
            return Err(anyhow!(
                "Invalid size format '{}' (expected 'WIDTHxHEIGHT', e.g. '1366x768')",
                s
            ));
        }
        parts[0]
            .parse::<u32>()
            .and(parts[1].parse::<u32>())
            .map_err(|_| {
                anyhow!(
                    "Invalid size '{}': width and height must be positive integers",
                    s
                )
            })?;
        self.size = Some(s.to_string());
        Ok(())
    }

    /// Parse a bar rect string (eg. "0,0,100%,32") and set `self.bar`.
    /// Validates format: must be "X,Y,WIDTH,HEIGHT" with optional % units.
    #[allow(dead_code)]
    pub fn parse_bar(&mut self, s: &str) -> Result<()> {
        let s = s.trim();
        if s.is_empty() {
            return Err(anyhow!("Empty bar string"));
        }
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() != 4 {
            return Err(anyhow!(
                "Invalid bar format '{}' (expected 'X,Y,WIDTH,HEIGHT' with optional %, e.g., '0,0,100%,24')",
                s
            ));
        }
        for (i, part) in parts.iter().enumerate() {
            let part_trimmed = part.trim();
            let without_percent = part_trimmed.trim_end_matches('%');
            if without_percent.parse::<u32>().is_err() {
                let field = ["X", "Y", "WIDTH", "HEIGHT"][i];
                return Err(anyhow!(
                    "Invalid bar {}: '{}' is not a valid number",
                    field,
                    part_trimmed
                ));
            }
        }
        self.bar = Some(s.to_string());
        Ok(())
    }
}

#[allow(dead_code)]
impl UserAiroConfig {
    /// Helper function to parse a dimension string which can be:
    /// - A percentage: "50%"
    /// - An absolute pixel count: "100"
    fn parse_dimension(s: &str, total: u32) -> Result<u32> {
        let s = s.trim();
        if let Some(percent_str) = s.strip_suffix('%') {
            let percent: f32 = percent_str
                .parse()
                .map_err(|_| anyhow!("Invalid percentage value: {}", s))?;
            if percent < 0.0 || percent > 100.0 {
                return Err(anyhow!("Percentage must be 0-100, got: {}", percent));
            }
            Ok((total as f32 * percent / 100.0).round() as u32)
        } else {
            s.parse::<u32>()
                .map_err(|_| anyhow!("Invalid dimension value: {}", s))
        }
    }

    /// Helper function to parse an alignment string ("start", "middle", "end")
    fn parse_alignment_str(s: &str) -> Result<Alignment> {
        match s.to_lowercase().as_str() {
            "start" => Ok(Alignment::Start),
            "middle" => Ok(Alignment::Middle),
            "end" => Ok(Alignment::End),
            _ => Err(anyhow!(
                "Invalid alignment: '{}' (expected 'start', 'middle', or 'end')",
                s
            )),
        }
    }

    /// Resolve user configuration to concrete configuration
    /// This converts flexible string inputs (percentages, alignment names) to concrete pixel values
    pub fn resolve(&self) -> Result<ResolvedAiroConfig> {
        // Parse size from string
        let size = if let Some(ref size_str) = self.size {
            size_str
                .parse::<dim::Resolution>()
                .map_err(|_| anyhow!("Invalid size format: '{}'", size_str))?
        } else {
            return Err(anyhow!("Size must be specified (e.g. '1366x768')"));
        };

        // Parse bar from string using the resolved size
        let bar = if let Some(ref bar_str) = self.bar {
            dim::Rect::from_percentage_str(bar_str, size.width, size.height).ok_or_else(|| {
                anyhow!(
                    "Invalid bar format: '{}' (expected 'x,y,width,height' with optional %)",
                    bar_str
                )
            })?
        } else {
            return Err(anyhow!("Bar must be specified (e.g. '0,0,100%,24')"));
        };

        // Resolve all bands using the parsed bar rect
        let mut resolved_bands = Vec::with_capacity(self.bands.len());
        for (idx, user_band) in self.bands.iter().enumerate() {
            // Parse width (always required)
            let width = Self::parse_dimension(&user_band.width, bar.width)?;

            // Determine u and align
            let (u, align) = match (&user_band.u, &user_band.align) {
                (Some(u_str), None) => {
                    // Parse u as dimension
                    let u_val = Self::parse_dimension(u_str, bar.width)?;
                    (Some(u_val as i32), None)
                }
                (None, Some(align_str)) => {
                    // Parse alignment
                    let alignment = Self::parse_alignment_str(align_str)?;
                    (None, Some(alignment))
                }
                (Some(_), Some(_)) => {
                    return Err(anyhow!(
                        "Band[{}]: Cannot specify both 'u' (position) and 'align' (alignment)",
                        idx
                    ));
                }
                (None, None) => {
                    return Err(anyhow!(
                        "Band[{}]: Must specify either 'u' (position) or 'align' (alignment)",
                        idx
                    ));
                }
            };

            resolved_bands.push(Band {
                u,
                align,
                width,
                opacity: user_band.opacity,
            });
        }

        // Create resolved config with concrete types
        Ok(ResolvedAiroConfig {
            bands: resolved_bands,
            noise: self.noise.clone(),
            blur: self.blur.clone(),
            size: Some(size),
            bar: Some(bar),
            band_show_min: self.band_show_min,
            bar_corner_radius: self.bar_corner_radius,
            base_opacity: self.base_opacity,
            blur_saturation_boost: self.blur_saturation_boost,
            diagonal_angle: self.diagonal_angle,
            diagonal_shine_factor: self.diagonal_shine_factor,
            gloss: self.gloss.clone(),
            gamma: self.gamma,
            tint_rgba: self.tint_rgba.clone(),
            outline: self.outline.clone(),
            striations: self.striations.clone(),
            is_debug: self.is_debug,
        })
    }
}

/// Top-level Walrus configuration
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct WalrusConfig {
    pub airo: UserAiroConfig,
    #[serde(default)]
    pub air: UserAirConfig,
    /// Paths trusted for x_parse filter access (render command)
    #[serde(default)]
    pub trusted_paths: Vec<String>,
}

/// Re-export WalrusConfig as Config for backward compatibility
pub type Config = WalrusConfig;

/// Load configuration with support for CLI override and user config files.
///
/// Priority order (highest to lowest):
/// 1. CLI config path (if provided, with `--config`)
/// 2. WALRUS_CONFIG environment variable (if set)
/// 3. User config file (~/.config/walrus/config.jsonc)
/// 4. Embedded default configuration
pub fn load_config(cli_config_path: Option<&str>) -> anyhow::Result<Config> {
    // Start with embedded defaults
    let embedded_value = crate::assets::walrus_config::walrus_config();
    let embedded_json = serde_json::to_string(&embedded_value)?;

    macro_rules! cfg_debug {
        ($($arg:tt)*) => {
            if std::env::var("WALRUS_DEBUG").is_ok() {
                eprintln!($($arg)*);
            }
        };
    }

    cfg_debug!(
        "[config] load_config: cli_config_path={:?}",
        cli_config_path
    );
    cfg_debug!(
        "[config] WALRUS_AIRO_BASE_OPACITY={:?}",
        std::env::var("WALRUS_AIRO_BASE_OPACITY").ok()
    );

    let mut builder = ConfigBuilder::builder().add_source(File::from_str(
        &embedded_json,
        config_crate::FileFormat::Json,
    ));

    // Add user config file (~/.config/walrus/config.jsonc) if it exists
    if let Ok(home) = std::env::var("HOME") {
        let user_config_path = PathBuf::from(home)
            .join(".config")
            .join("walrus")
            .join("config.jsonc");
        if user_config_path.exists() {
            cfg_debug!("[config] Found user config: {}", user_config_path.display());

            // Prefer parsing JSONC via the `json5` crate (supports comments
            // and trailing commas). Convert to strict JSON and add as a
            // JSON source so the `config` crate will merge it.
            match std::fs::read_to_string(&user_config_path) {
                Ok(raw) => match json5::from_str::<serde_json::Value>(&raw) {
                    Ok(value) => {
                        if let Ok(json_str) = serde_json::to_string(&value) {
                            builder = builder.add_source(File::from_str(
                                &json_str,
                                config_crate::FileFormat::Json,
                            ));
                        } else {
                            cfg_debug!(
                                "[config] Failed to serialize parsed user config, falling back to path"
                            );
                            builder =
                                builder.add_source(File::from(user_config_path).required(false));
                        }
                    }
                    Err(e) => {
                        cfg_debug!(
                            "[config] Failed to parse user config as json5: {}. Falling back to path load",
                            e
                        );
                        builder = builder.add_source(File::from(user_config_path).required(false));
                    }
                },
                Err(e) => {
                    cfg_debug!("[config] Failed to read user config: {}", e);
                    builder = builder.add_source(File::from(user_config_path).required(false));
                }
            }
        } else {
            cfg_debug!("[config] No user config at: {}", user_config_path.display());
        }
    }

    // Add environment variables with WALRUS_ prefix
    builder = builder.add_source(Environment::with_prefix("WALRUS").separator("_"));

    // Add CLI config file if provided
    if let Some(cli_path) = cli_config_path {
        builder = builder.add_source(File::with_name(cli_path));
    }

    // Build and deserialize
    let settings = builder.build()?;
    let mut config: WalrusConfig = settings.try_deserialize()?;

    // Print key debug values so users can verify overrides applied
    cfg_debug!(
        "[config] Loaded airo.base_opacity = {}",
        config.airo.base_opacity
    );
    match serde_json::to_string_pretty(&config.airo) {
        Ok(s) => cfg_debug!("[config] Loaded airo config:\n{}", s),
        Err(e) => cfg_debug!("[config] Failed to serialize airo config for debug: {}", e),
    }

    // Expand environment variables in trusted_paths
    config.trusted_paths = config
        .trusted_paths
        .into_iter()
        .map(|path: String| {
            match shellexpand::env(&path) {
                Ok(expanded) => expanded.to_string(),
                Err(_) => path, // If expansion fails, keep original path
            }
        })
        .collect();

    Ok(config)
}

/// Recursively merge source JSON value into destination.
/// For objects, this does a deep merge of all fields.
/// For arrays and primitives, source completely replaces destination.
#[allow(dead_code)]
fn deep_merge(dest: &mut serde_json::Value, source: &serde_json::Value) {
    use serde_json::Value;

    match (dest, source) {
        // If both are objects, recursively merge all keys
        (Value::Object(dest_map), Value::Object(source_map)) => {
            for (key, source_val) in source_map.iter() {
                dest_map
                    .entry(key.clone())
                    .and_modify(|dest_val| deep_merge(dest_val, source_val))
                    .or_insert_with(|| source_val.clone());
            }
        }
        // For anything else, source replaces destination
        (dest_ref, source_ref) => {
            *dest_ref = source_ref.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;

    #[test]
    fn config_load_nonexistent_returns_error() {
        let result = load_config(Some("/nonexistent/path/to/config.jsonc"));
        assert!(result.is_err());
    }

    #[test]
    fn config_with_path_override() {
        // Create a custom config file that overrides airo.blur.heavy_radius and tint
        let mut file = tempfile::Builder::new().suffix(".json").tempfile().unwrap();
        let user_config_json = json!({
            "airo": {
                "blur": { "heavy_radius": 32 },
                "tint_rgba": "#ff0000"
            },
            "trusted_paths": ["./custom"]
        })
        .to_string();
        write!(file, "{}", user_config_json).unwrap();

        let config = load_config(Some(file.path().to_str().unwrap())).unwrap();

        assert_eq!(config.airo.blur.heavy_radius, 32);
        assert_eq!(config.airo.tint_rgba, "#ff0000");
        assert_eq!(config.trusted_paths, vec!["./custom"]);
    }

    #[test]
    fn test_apply_overrides() {
        // Start from the embedded AiroConfig value and apply overrides
        let airo_value = crate::assets::walrus_config::walrus_config()
            .get("airo")
            .cloned()
            .expect("embedded airo section missing");

        let mut base: UserAiroConfig = serde_json::from_value(airo_value).expect("parse airo");

        let overrides = json!({
            "tint_rgba": "#000000",
            "blur": { "heavy_radius": 20 },
            "bar_corner_radius": 10
        });

        base.apply_overrides(&overrides);

        assert_eq!(base.tint_rgba, "#000000");
        assert_eq!(base.blur.heavy_radius, 20);
        assert_eq!(base.bar_corner_radius, 10);
    }
}

// === air command configuration ===

fn default_air_output() -> String {
    "wallpaper.png".to_string()
}

fn default_air_noise() -> Noise {
    Noise {
        intensity: 0.0,
        probability: 1.0,
        seed: 0,
    }
}

fn default_air_text_contrast() -> f32 {
    7.0
}

#[derive(clap::ValueEnum, Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BlurMode {
    /// Automatic blur steps; discard blur if the contrast target is not met
    #[default]
    #[value(name = "auto")]
    Auto,
    /// Automatic steps first; if none meets the target, apply --blur-radius and keep it
    #[value(name = "fallback")]
    Fallback,
    /// Skip automatic steps; always apply and keep --blur-radius
    #[value(name = "force")]
    Force,
    /// Automatic steps first; if none meets the target, keep the best failed candidate
    #[value(name = "best_effort", alias = "best-effort")]
    BestEffort,
}

impl BlurMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Fallback => "fallback",
            Self::Force => "force",
            Self::BestEffort => "best_effort",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TextHueSource {
    #[default]
    Base,
    Primary,
    Secondary,
    Tertiary,
}

impl TextHueSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Tertiary => "tertiary",
        }
    }
}

fn default_air_default_preset() -> String {
    "low".to_string()
}

/// A named preset: a list of `airify` CLI option strings (for example
/// `"--text-contrast 12.0"`), parsed like command-line options.
pub type AirPreset = Vec<String>;

fn default_air_presets() -> BTreeMap<String, AirPreset> {
    BTreeMap::from([
        (
            "low".to_string(),
            vec![
                "--blur-mode force".to_string(),
                "--blur-radius 0".to_string(),
                "--feather-width 0".to_string(),
            ],
        ),
        (
            "medium".to_string(),
            vec![
                "--blur-mode force".to_string(),
                "--blur-radius 8".to_string(),
                "--feather-width 8".to_string(),
            ],
        ),
        (
            "high".to_string(),
            vec![
                "--blur-mode force".to_string(),
                "--blur-radius 16".to_string(),
                "--feather-width 16".to_string(),
            ],
        ),
    ])
}

fn deserialize_air_presets<'de, D>(
    deserializer: D,
) -> std::result::Result<BTreeMap<String, AirPreset>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum PresetValue {
        Options(Vec<String>),
        Legacy {
            #[serde(default)]
            blur_radius: Option<u32>,
            #[serde(default)]
            feather_width: Option<u32>,
        },
    }

    let raw = BTreeMap::<String, PresetValue>::deserialize(deserializer)?;
    Ok(raw
        .into_iter()
        .map(|(name, value)| {
            let tokens = match value {
                PresetValue::Options(tokens) => tokens,
                PresetValue::Legacy {
                    blur_radius,
                    feather_width,
                } => {
                    let mut tokens = Vec::new();
                    if let Some(radius) = blur_radius {
                        tokens.push("--blur-mode force".to_string());
                        tokens.push(format!("--blur-radius {radius}"));
                    }
                    if let Some(width) = feather_width {
                        tokens.push(format!("--feather-width {width}"));
                    }
                    tokens
                }
            };
            (name, tokens)
        })
        .collect())
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct UserAirConfig {
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default = "default_air_output")]
    pub output: String,
    #[serde(default)]
    pub areas: Vec<String>,
    #[serde(default)]
    pub blur_mode: Option<BlurMode>,
    #[serde(default)]
    pub blur_radius: Option<u32>,
    #[serde(default = "default_air_noise")]
    pub noise: Noise,
    #[serde(default)]
    pub entropy_threshold: Option<f32>,
    #[serde(default)]
    pub feather_width: Option<u32>,
    #[serde(default = "default_air_text_contrast")]
    pub text_contrast: f32,
    #[serde(default)]
    pub text_hue_source: TextHueSource,
    #[serde(default = "default_air_default_preset")]
    pub default_preset: String,
    #[serde(
        default = "default_air_presets",
        deserialize_with = "deserialize_air_presets"
    )]
    pub presets: BTreeMap<String, AirPreset>,
}

impl Default for UserAirConfig {
    fn default() -> Self {
        Self {
            size: None,
            output: default_air_output(),
            areas: Vec::new(),
            blur_mode: None,
            blur_radius: None,
            noise: default_air_noise(),
            entropy_threshold: None,
            feather_width: None,
            text_contrast: default_air_text_contrast(),
            text_hue_source: TextHueSource::default(),
            default_preset: default_air_default_preset(),
            presets: default_air_presets(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ResolvedAirConfig {
    pub size: dim::Resolution,
    pub output: String,
    pub areas: Vec<String>,
    pub blur_mode: Option<BlurMode>,
    pub blur_radius: Option<u32>,
    pub noise: Noise,
    pub feather_width: Option<u32>,
    pub text_contrast: f32,
    pub text_hue_source: TextHueSource,
    pub presets: BTreeMap<String, AirPreset>,
}

impl ResolvedAirConfig {
    #[allow(dead_code)]
    pub fn preset_by_name<'a>(&'a self, name: &str) -> Result<(&'a str, &'a AirPreset)> {
        self.presets
            .get_key_value(name)
            .map(|(name, preset)| (name.as_str(), preset))
            .ok_or_else(|| anyhow!("Unknown air preset '{}'", name))
    }
}

impl UserAirConfig {
    pub fn resolve(&self) -> Result<ResolvedAirConfig> {
        let size_str = self
            .size
            .as_deref()
            .ok_or_else(|| anyhow!("Air size must be specified (e.g. '1920x1080')"))?;
        let size: dim::Resolution = size_str
            .parse()
            .map_err(|_| anyhow!("Invalid size format: '{}'", size_str))?;
        if !self.presets.contains_key(&self.default_preset) {
            return Err(anyhow!(
                "Air default preset '{}' is not defined",
                self.default_preset
            ));
        }
        if !(1.0..=21.0).contains(&self.text_contrast) {
            return Err(anyhow!(
                "Air text_contrast must be between 1.0 and 21.0 (got {})",
                self.text_contrast
            ));
        }
        Ok(ResolvedAirConfig {
            size,
            output: self.output.clone(),
            areas: self.areas.clone(),
            blur_mode: self.blur_mode,
            blur_radius: self.blur_radius,
            noise: self.noise.clone(),
            feather_width: self.feather_width,
            text_contrast: self.text_contrast,
            text_hue_source: self.text_hue_source,
            presets: self.presets.clone(),
        })
    }
}

#[cfg(test)]
mod air_tests {
    #[test]
    fn air_config_parses_and_resolves() {
        let json = serde_json::json!({
            "airo": {
                "bands": [],
                "noise": {"intensity": 0.0, "probability": 1.0, "seed": 0},
                "blur": {"heavy_radius": 8, "heavy_shrink_factor": 4, "light_radius": 4, "light_shrink_factor": 4, "bleed_multiplier": 1.5},
                "band_show_min": 1,
                "bar_corner_radius": 0,
                "base_opacity": 0.15,
                "blur_saturation_boost": 1.8,
                "diagonal_angle": 45.0,
                "diagonal_shine_factor": 1.0,
                "gloss": {"alpha": [0.22, 0.02]},
                "gamma": 1.0,
                "tint_rgba": "#90a4ae10",
                "outline": {"highlight_rgba": "#ffffff20", "shadow_rgba": "#00000020"},
                "striations": {"enabled": false, "alpha": [0.0, 0.0], "width": [1.0, 2.0], "frequency": 1.0}
            },
            "air": {
                "size": "1920x1080",
                "output": "wallpaper.png",
                "areas": ["name=left,x=0,y=0,w=38%,h=100%"],
                "blur_mode": "fallback",
                "blur_radius": 12,
                "noise": {"intensity": 0.0, "probability": 1.0, "seed": 0},
                "entropy_threshold": 40.0,
                "feather_width": 12
            }
        });
        let cfg: crate::config::WalrusConfig = serde_json::from_value(json).unwrap();
        let resolved = cfg.air.resolve().unwrap();
        assert_eq!(resolved.output, "wallpaper.png");
        assert_eq!(resolved.areas, vec!["name=left,x=0,y=0,w=38%,h=100%"]);
        assert_eq!(resolved.blur_mode, Some(crate::config::BlurMode::Fallback));
        assert_eq!(resolved.blur_radius, Some(12));
        assert_eq!(resolved.noise.intensity, 0.0);
        // Legacy field is retained on UserAirConfig for metasize compatibility.
        assert_eq!(cfg.air.entropy_threshold, Some(40.0));
        assert_eq!(resolved.feather_width, Some(12));
        assert_eq!(resolved.size.width, 1920);
        assert_eq!(resolved.text_contrast, 7.0);
        assert_eq!(resolved.text_hue_source, crate::config::TextHueSource::Base);
    }

    #[test]
    fn air_text_config_overrides_and_validates() {
        let user: crate::config::UserAirConfig = serde_json::from_value(serde_json::json!({
            "size": "8x8",
            "text_contrast": 4.5,
            "text_hue_source": "primary"
        }))
        .unwrap();
        let resolved = user.resolve().unwrap();
        assert_eq!(resolved.text_contrast, 4.5);
        assert_eq!(
            resolved.text_hue_source,
            crate::config::TextHueSource::Primary
        );

        let mut too_low = user.clone();
        too_low.text_contrast = 0.5;
        assert!(too_low.resolve().is_err());
        let mut too_high = user;
        too_high.text_contrast = 22.0;
        assert!(too_high.resolve().is_err());

        assert!(
            serde_json::from_value::<crate::config::UserAirConfig>(serde_json::json!({
                "size": "8x8",
                "text_hue_source": "accent"
            }))
            .is_err()
        );
    }

    #[test]
    fn air_preset_defaults_are_manual_overrides() {
        let mut value = crate::assets::walrus_config::walrus_config().clone();
        value["air"]["size"] = serde_json::json!("8x8");
        let cfg: crate::config::WalrusConfig = serde_json::from_value(value).unwrap();
        let resolved = cfg.air.resolve().unwrap();

        assert_eq!(
            resolved.presets["low"],
            vec!["--blur-mode force", "--blur-radius 0", "--feather-width 0"]
        );
        assert_eq!(
            resolved.presets["medium"],
            vec!["--blur-mode force", "--blur-radius 8", "--feather-width 8"]
        );
        assert_eq!(
            resolved.presets["high"],
            vec![
                "--blur-mode force",
                "--blur-radius 16",
                "--feather-width 16"
            ]
        );
        assert_eq!(resolved.preset_by_name("high").unwrap().0, "high");
        assert!(resolved.preset_by_name("missing").is_err());
    }

    #[test]
    fn air_legacy_preset_entropy_threshold_is_ignored() {
        let mut value = crate::assets::walrus_config::walrus_config().clone();
        value["air"]["size"] = serde_json::json!("8x8");
        value["air"]["presets"]["legacy"] = serde_json::json!({
            "blur_radius": 4,
            "feather_width": 4,
            "entropy_threshold": 40.0
        });
        let cfg: crate::config::WalrusConfig = serde_json::from_value(value).unwrap();

        let resolved = cfg.air.resolve().unwrap();
        assert_eq!(
            resolved.presets["legacy"],
            vec!["--blur-mode force", "--blur-radius 4", "--feather-width 4"]
        );
    }

    #[test]
    fn air_user_presets_merge() {
        let file = tempfile::Builder::new().suffix(".json").tempfile().unwrap();
        let override_json = serde_json::json!({
            "air": {
                "size": "8x8",
                "presets": {
                    "medium": ["--blur-radius 7", "--feather-width 12"],
                    "custom": ["--blur-radius 3", "--text-contrast 12.0"]
                }
            }
        });
        std::fs::write(file.path(), override_json.to_string()).unwrap();
        let config = crate::config::load_config(Some(file.path().to_str().unwrap())).unwrap();
        let resolved = config.air.resolve().unwrap();

        assert_eq!(
            resolved.presets["medium"],
            vec!["--blur-radius 7", "--feather-width 12"]
        );
        assert_eq!(
            resolved.presets["custom"],
            vec!["--blur-radius 3", "--text-contrast 12.0"]
        );
        assert!(resolved.presets.contains_key("low"));
    }
}
