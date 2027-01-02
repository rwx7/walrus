use serde_json::Value;
use std::sync::OnceLock;

static CONFIG: OnceLock<Value> = OnceLock::new();

/// Get the embedded walrus configuration as raw JSON.
/// This function parses the embedded JSONC configuration file on first access
/// and caches it for subsequent calls.
/// For structured access, use crate::config which provides typed deserialization.
pub fn walrus_config() -> &'static Value {
    CONFIG.get_or_init(|| {
        let jsonc_content = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/assets/walrus.jsonc"
        ));

        json5::from_str(jsonc_content).expect("Failed to parse embedded walrus configuration")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_walrus_config_parsing() {
        let config_value = walrus_config();

        // Test that it's valid JSON with expected structure
        assert!(
            config_value.get("airo").is_some(),
            "airo section should exist"
        );

        // Test that we can deserialize it to a typed config
        let config: crate::config::WalrusConfig = serde_json::from_value(config_value.clone())
            .expect("Failed to deserialize walrus config");

        assert_eq!(config.airo.blur.heavy_radius, 6u32);
        assert_eq!(config.airo.tint_rgba, "#90a4ae10");
        assert_eq!(config.airo.bands.len(), 20);

        assert_eq!(config.air.output, "wallpaper.png");
        assert_eq!(config.air.default_preset, "low");
        assert_eq!(
            config.air.presets["low"],
            vec!["--blur-mode force", "--blur-radius 0", "--feather-width 0"]
        );
        assert_eq!(
            config.air.presets["medium"],
            vec!["--blur-mode force", "--blur-radius 8", "--feather-width 8"]
        );
        assert_eq!(
            config.air.presets["high"],
            vec![
                "--blur-mode force",
                "--blur-radius 16",
                "--feather-width 16"
            ]
        );
        assert!(config.air.blur_mode.is_none());
        assert!(config.air.blur_radius.is_none());
        assert!(config.air.entropy_threshold.is_none());
        assert!(config.air.feather_width.is_none());
        assert_eq!(config.air.text_contrast, 7.0);
        assert_eq!(
            config.air.text_hue_source,
            crate::config::TextHueSource::Base
        );
    }
}
