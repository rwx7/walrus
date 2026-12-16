// <FILE>crates/mcu-scheme/src/scheme_fruit_salad.rs</FILE> - <DESC>Fruit salad color scheme</DESC>
// <VERS>VERSION: 2.0.0</VERS>
// <WCTX>Full implementation of fruit salad scheme wrapper</WCTX>
// <CLOG>Implement SchemeFruitSalad wrapping DynamicScheme with Variant::FruitSalad</CLOG>

use mcu_dynamiccolor::{DynamicScheme, DynamicSchemeOptions, Platform, SpecVersion, Variant};
use mcu_hct::Hct;
use std::ops::Deref;

/// A fruit salad color scheme with playful hue variations.
///
/// Creates a scheme with warm hues and high saturation, inspired by fruit colors.
/// Ideal for fun, appetizing designs.
///
/// # Example
///
/// ```
/// use mcu_scheme::SchemeFruitSalad;
/// use mcu_hct::Hct;
///
/// let source = Hct::from_int(0xFF0000FF); // Blue
/// let scheme = SchemeFruitSalad::new(source, false, 0.0);
/// assert!(!scheme.is_dark);
/// ```
pub struct SchemeFruitSalad {
    scheme: DynamicScheme,
}

impl SchemeFruitSalad {
    /// Create a new fruit salad scheme.
    ///
    /// # Arguments
    ///
    /// * `source_color_hct` - The source color in HCT color space
    /// * `is_dark` - Whether to generate a dark mode scheme
    /// * `contrast_level` - Contrast level from -1.0 (minimum) to 1.0 (maximum), 0.0 is standard
    pub fn new(source_color_hct: Hct, is_dark: bool, contrast_level: f64) -> Self {
        let scheme = DynamicScheme::new(DynamicSchemeOptions::new(
            source_color_hct,
            Variant::FruitSalad,
            contrast_level,
            is_dark,
        ));
        Self { scheme }
    }

    /// Create a new fruit salad scheme with full options.
    ///
    /// # Arguments
    ///
    /// * `source_color_hct` - The source color in HCT color space
    /// * `is_dark` - Whether to generate a dark mode scheme
    /// * `contrast_level` - Contrast level from -1.0 (minimum) to 1.0 (maximum), 0.0 is standard
    /// * `platform` - Target platform (Phone or Watch)
    /// * `spec_version` - Design spec version (2021 or 2025)
    pub fn with_options(
        source_color_hct: Hct,
        is_dark: bool,
        contrast_level: f64,
        platform: Platform,
        spec_version: SpecVersion,
    ) -> Self {
        let mut options = DynamicSchemeOptions::new(
            source_color_hct,
            Variant::FruitSalad,
            contrast_level,
            is_dark,
        );
        options.platform = Some(platform);
        options.spec_version = Some(spec_version);
        Self {
            scheme: DynamicScheme::new(options),
        }
    }
}

impl Deref for SchemeFruitSalad {
    type Target = DynamicScheme;

    fn deref(&self) -> &Self::Target {
        &self.scheme
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_light_mode() {
        let source = Hct::from_int(0xFF0000FF);
        let scheme = SchemeFruitSalad::new(source, false, 0.0);

        assert_eq!(scheme.variant, Variant::FruitSalad);
        assert!(!scheme.is_dark);
        assert_eq!(scheme.contrast_level, 0.0);
    }

    #[test]
    fn test_new_dark_mode() {
        let source = Hct::from_int(0xFF0000FF);
        let scheme = SchemeFruitSalad::new(source, true, 0.0);

        assert_eq!(scheme.variant, Variant::FruitSalad);
        assert!(scheme.is_dark);
    }

    #[test]
    fn test_contrast_levels() {
        let source = Hct::from_int(0xFF0000FF);

        let low = SchemeFruitSalad::new(source, false, -1.0);
        assert_eq!(low.contrast_level, -1.0);

        let high = SchemeFruitSalad::new(source, false, 1.0);
        assert_eq!(high.contrast_level, 1.0);
    }

    #[test]
    fn test_with_options() {
        let source = Hct::from_int(0xFF0000FF);
        let scheme = SchemeFruitSalad::with_options(
            source,
            true,
            0.5,
            Platform::Watch,
            SpecVersion::Spec2025,
        );

        assert_eq!(scheme.variant, Variant::FruitSalad);
        assert!(scheme.is_dark);
        assert_eq!(scheme.contrast_level, 0.5);
        assert_eq!(scheme.platform, Platform::Watch);
        // FruitSalad variant falls back to Spec2021 as it doesn't support 2025
        assert_eq!(scheme.spec_version, SpecVersion::Spec2021);
    }

    #[test]
    fn test_deref_access() {
        let source = Hct::from_int(0xFF0000FF);
        let scheme = SchemeFruitSalad::new(source, false, 0.0);

        // Access DynamicScheme fields through Deref
        let _primary = &scheme.primary_palette;
        let _secondary = &scheme.secondary_palette;
        let _argb = scheme.source_color_argb;
    }
}

// <FILE>crates/mcu-scheme/src/scheme_fruit_salad.rs</FILE> - <DESC>Fruit salad color scheme</DESC>
// <VERS>END OF VERSION: 2.0.0</VERS>
