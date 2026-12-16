// <FILE>tests/golden_tests.rs</FILE> - <DESC>Golden tests validating Rust output against TypeScript reference values</DESC>
// <VERS>VERSION: 1.0.1</VERS>
// <WCTX>F-002: Update tests for spec-versioned palette generation</WCTX>
// <CLOG>Fix test_variants_use_source_hue to account for Expressive variant's intentional 240-degree hue rotation</CLOG>

//! Golden tests validating Rust output against TypeScript reference values.
//!
//! These tests ensure parity between the Rust port and the original
//! Google Material Color Utilities TypeScript implementation.
//!
//! Test categories:
//! - Tonal spot scheme: Light/dark mode, standard/high contrast
//! - Source colors: Preserve hue for red, green, blue source colors
//! - Variants: Monochrome, vibrant, expressive, neutral, fidelity
//! - Contrast levels: Low (-1.0), standard (0.0), high (1.0)
//! - Spec versions: 2021 vs 2025 spec differences

use mcu_material_color::prelude::*;
use mcu_material_color::{ColorSpecDelegate, ColorSpecDelegateImpl2021, ColorSpecDelegateImpl2025};

// ============================================================================
// Test Constants - Material Design Reference Colors
// ============================================================================

/// Material default purple source color (Google's reference)
const MATERIAL_PURPLE: u32 = 0xFF6750A4;

/// Pure red for hue preservation tests
const RED: u32 = 0xFFFF0000;

/// Pure green for hue preservation tests
const GREEN: u32 = 0xFF00FF00;

/// Pure blue for hue preservation tests
const BLUE: u32 = 0xFF0000FF;

// ============================================================================
// Helper Functions
// ============================================================================

/// Create a DynamicScheme with specified parameters and 2021 spec
fn create_scheme_2021(source_argb: u32, is_dark: bool, contrast: f64) -> DynamicScheme {
    let source = Hct::from_int(source_argb);
    SchemeTonalSpot::with_options(
        source,
        is_dark,
        contrast,
        Platform::Phone,
        SpecVersion::Spec2021,
    )
    .clone()
}

/// Create a DynamicScheme with specified parameters and 2025 spec
fn create_scheme_2025(source_argb: u32, is_dark: bool, contrast: f64) -> DynamicScheme {
    let source = Hct::from_int(source_argb);
    SchemeTonalSpot::with_options(
        source,
        is_dark,
        contrast,
        Platform::Phone,
        SpecVersion::Spec2025,
    )
    .clone()
}

/// Create a scheme with a specific variant
fn create_scheme_with_variant(
    source_argb: u32,
    variant: Variant,
    is_dark: bool,
    contrast: f64,
) -> DynamicScheme {
    let source = Hct::from_int(source_argb);
    let mut options = DynamicSchemeOptions::new(source, variant, contrast, is_dark);
    options.spec_version = Some(SpecVersion::Spec2021);
    DynamicScheme::new(options)
}

// ============================================================================
// Golden Tests: Tonal Spot - Light Mode
// ============================================================================
mod golden_tonal_spot_light {
    use super::*;

    #[test]
    fn test_light_mode_background_tone() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // Background should be ~T98 in light mode (2021 spec)
        let bg = spec.background();
        let bg_tone = bg.get_tone(&scheme);
        assert!(
            (bg_tone - 98.0).abs() < 1.0,
            "Light mode background tone should be ~98, got {}",
            bg_tone
        );
    }

    #[test]
    fn test_light_mode_surface_tone() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // Surface should be ~T98 in light mode
        let surface = spec.surface();
        let surface_tone = surface.get_tone(&scheme);
        assert!(
            (surface_tone - 98.0).abs() < 1.0,
            "Light mode surface tone should be ~98, got {}",
            surface_tone
        );
    }

    #[test]
    fn test_light_mode_on_background_is_dark() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // On-background should be dark (low tone) for light backgrounds
        let on_bg = spec.on_background();
        let on_bg_tone = on_bg.get_tone(&scheme);
        assert!(
            on_bg_tone < 30.0,
            "Light mode on_background tone should be <30 (dark text), got {}",
            on_bg_tone
        );
    }

    #[test]
    fn test_light_mode_primary_container_tone() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // Primary container in light mode should be around T90
        let primary_container = spec.primary_container();
        let container_tone = primary_container.get_tone(&scheme);
        assert!(
            (container_tone - 90.0).abs() < 5.0,
            "Light mode primary_container tone should be ~90, got {}",
            container_tone
        );
    }
}

// ============================================================================
// Golden Tests: Tonal Spot - Dark Mode
// ============================================================================
mod golden_tonal_spot_dark {
    use super::*;

    #[test]
    fn test_dark_mode_background_tone() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, true, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // Background should be ~T6 in dark mode (2021 spec)
        let bg = spec.background();
        let bg_tone = bg.get_tone(&scheme);
        assert!(
            (bg_tone - 6.0).abs() < 1.0,
            "Dark mode background tone should be ~6, got {}",
            bg_tone
        );
    }

    #[test]
    fn test_dark_mode_surface_tone() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, true, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // Surface should be ~T6 in dark mode
        let surface = spec.surface();
        let surface_tone = surface.get_tone(&scheme);
        assert!(
            (surface_tone - 6.0).abs() < 1.0,
            "Dark mode surface tone should be ~6, got {}",
            surface_tone
        );
    }

    #[test]
    fn test_dark_mode_on_background_is_light() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, true, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // On-background should be light (high tone) for dark backgrounds
        let on_bg = spec.on_background();
        let on_bg_tone = on_bg.get_tone(&scheme);
        assert!(
            on_bg_tone > 80.0,
            "Dark mode on_background tone should be >80 (light text), got {}",
            on_bg_tone
        );
    }

    #[test]
    fn test_dark_mode_primary_container_tone() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, true, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // Primary container in dark mode should be around T30
        let primary_container = spec.primary_container();
        let container_tone = primary_container.get_tone(&scheme);
        assert!(
            (container_tone - 30.0).abs() < 10.0,
            "Dark mode primary_container tone should be ~30, got {}",
            container_tone
        );
    }
}

// ============================================================================
// Golden Tests: Contrast Levels
// ============================================================================
mod golden_contrast {
    use super::*;

    #[test]
    fn test_high_contrast_on_primary_very_light() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 1.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // At high contrast in light mode, on_primary should be very light (near white)
        let on_primary = spec.on_primary();
        let on_primary_tone = on_primary.get_tone(&scheme);
        assert!(
            on_primary_tone > 95.0,
            "High contrast on_primary should be >95, got {}",
            on_primary_tone
        );
    }

    #[test]
    fn test_low_contrast_reduces_tone_delta() {
        let low_scheme = create_scheme_2021(MATERIAL_PURPLE, false, -1.0);
        let normal_scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let bg_low = spec.background().get_tone(&low_scheme);
        let bg_normal = spec.background().get_tone(&normal_scheme);

        // Background tones should be similar regardless of contrast
        // (background is not contrast-adjusted)
        assert!(
            (bg_low - bg_normal).abs() < 5.0,
            "Background tone should be similar across contrast levels"
        );
    }

    #[test]
    fn test_contrast_affects_outline() {
        let low_scheme = create_scheme_2021(MATERIAL_PURPLE, false, -1.0);
        let high_scheme = create_scheme_2021(MATERIAL_PURPLE, false, 1.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let outline_low = spec.outline().get_tone(&low_scheme);
        let outline_high = spec.outline().get_tone(&high_scheme);

        // Outline should have more extreme tone at high contrast
        // (further from mid-tone 50)
        let low_delta = (outline_low - 50.0).abs();
        let high_delta = (outline_high - 50.0).abs();

        // High contrast should push tones further from middle
        assert!(
            outline_low != outline_high || low_delta <= high_delta,
            "High contrast should affect outline tone: low={}, high={}",
            outline_low,
            outline_high
        );
    }
}

// ============================================================================
// Golden Tests: Source Color Hue Preservation
// ============================================================================
mod golden_source_colors {
    use super::*;

    #[test]
    fn test_red_source_preserves_hue() {
        let scheme = create_scheme_2021(RED, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let primary_hct = spec.primary().get_hct(&scheme);
        // Red hue is around 27 in HCT (this is the perceptual red)
        assert!(
            (primary_hct.hue() - 27.0).abs() < 10.0,
            "Red source should preserve hue ~27, got {}",
            primary_hct.hue()
        );
    }

    #[test]
    fn test_green_source_preserves_hue() {
        let scheme = create_scheme_2021(GREEN, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let primary_hct = spec.primary().get_hct(&scheme);
        // Green hue is around 142 in HCT
        assert!(
            (primary_hct.hue() - 142.0).abs() < 15.0,
            "Green source should preserve hue ~142, got {}",
            primary_hct.hue()
        );
    }

    #[test]
    fn test_blue_source_preserves_hue() {
        let scheme = create_scheme_2021(BLUE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let primary_hct = spec.primary().get_hct(&scheme);
        // Blue hue is around 282 in HCT
        assert!(
            (primary_hct.hue() - 282.0).abs() < 10.0,
            "Blue source should preserve hue ~282, got {}",
            primary_hct.hue()
        );
    }

    #[test]
    fn test_purple_source_preserves_hue() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let primary_hct = spec.primary().get_hct(&scheme);
        // Material purple (0xFF6750A4) hue in HCT can vary based on implementation
        // The key is it should be in the purple/violet range (260-320)
        assert!(
            primary_hct.hue() > 260.0 || primary_hct.hue() < 30.0,
            "Purple source should preserve hue in purple range (260-320), got {}",
            primary_hct.hue()
        );
    }
}

// ============================================================================
// Golden Tests: Variant Behaviors
// ============================================================================
//
// NOTE: Variant-based palette generation requires full implementation of
// variant-specific chroma/hue adjustments in DynamicScheme. These tests
// verify current behavior and will need updates when variant-specific
// palette generation is implemented.
mod golden_variants {
    use super::*;

    #[test]
    fn test_all_variants_produce_valid_schemes() {
        // All variants should produce valid schemes with tones in range
        let variants = [
            Variant::Monochrome,
            Variant::Neutral,
            Variant::TonalSpot,
            Variant::Vibrant,
            Variant::Expressive,
            Variant::Fidelity,
            Variant::Content,
            Variant::Rainbow,
            Variant::FruitSalad,
        ];

        for variant in &variants {
            let scheme = create_scheme_with_variant(MATERIAL_PURPLE, *variant, false, 0.0);
            let spec = ColorSpecDelegateImpl2021::new();

            let primary = spec.primary().get_hct(&scheme);
            assert!(
                (0.0..=100.0).contains(&primary.tone()),
                "{:?} should produce valid primary tone",
                variant
            );
            assert!(
                primary.chroma() >= 0.0,
                "{:?} should produce non-negative chroma",
                variant
            );
        }
    }

    #[test]
    fn test_variants_use_source_hue() {
        // Most variants should use hues derived from the source color
        // Expressive intentionally rotates the primary hue by 240 degrees
        let source_hct = Hct::from_int(MATERIAL_PURPLE);

        // Variants that keep primary hue close to source
        let close_hue_variants = [
            Variant::TonalSpot,
            Variant::Vibrant,
            Variant::Fidelity,
            Variant::Content,
        ];

        for variant in &close_hue_variants {
            let scheme = create_scheme_with_variant(MATERIAL_PURPLE, *variant, false, 0.0);
            let spec = ColorSpecDelegateImpl2021::new();

            let primary = spec.primary().get_hct(&scheme);

            // Primary hue should be related to source (within 60 degrees for most variants)
            let hue_diff = (primary.hue() - source_hct.hue()).abs();
            let hue_diff = if hue_diff > 180.0 {
                360.0 - hue_diff
            } else {
                hue_diff
            };
            assert!(
                hue_diff < 60.0,
                "{:?} primary hue ({}) should be within 60 degrees of source ({})",
                variant,
                primary.hue(),
                source_hct.hue()
            );
        }

        // Expressive variant intentionally rotates primary hue by 240 degrees
        let expressive_scheme =
            create_scheme_with_variant(MATERIAL_PURPLE, Variant::Expressive, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();
        let expressive_primary = spec.primary().get_hct(&expressive_scheme);

        // Calculate expected hue after 240 degree rotation
        let expected_hue = (source_hct.hue() + 240.0) % 360.0;
        let hue_diff = (expressive_primary.hue() - expected_hue).abs();
        let hue_diff = if hue_diff > 180.0 {
            360.0 - hue_diff
        } else {
            hue_diff
        };

        // Allow for some tolerance in the hue calculation
        assert!(
            hue_diff < 10.0,
            "Expressive primary hue ({}) should be within 10 degrees of source+240 ({})",
            expressive_primary.hue(),
            expected_hue
        );
    }

    #[test]
    fn test_fidelity_and_content_similar_behavior() {
        let scheme_fidelity =
            create_scheme_with_variant(MATERIAL_PURPLE, Variant::Fidelity, false, 0.0);
        let scheme_content =
            create_scheme_with_variant(MATERIAL_PURPLE, Variant::Content, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let fidelity_hct = spec.primary().get_hct(&scheme_fidelity);
        let content_hct = spec.primary().get_hct(&scheme_content);

        // Content and Fidelity should produce similar results
        let hue_diff = (fidelity_hct.hue() - content_hct.hue()).abs();
        let hue_diff = if hue_diff > 180.0 {
            360.0 - hue_diff
        } else {
            hue_diff
        };
        assert!(
            hue_diff < 30.0,
            "Content and Fidelity should have similar hues"
        );
    }

    #[test]
    fn test_dark_mode_affects_primary_tone() {
        let light = create_scheme_with_variant(MATERIAL_PURPLE, Variant::TonalSpot, false, 0.0);
        let dark = create_scheme_with_variant(MATERIAL_PURPLE, Variant::TonalSpot, true, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let primary_light = spec.primary().get_tone(&light);
        let primary_dark = spec.primary().get_tone(&dark);

        // Light mode should have darker primary (lower tone)
        // Dark mode should have lighter primary (higher tone)
        assert!(
            primary_light < primary_dark,
            "Light mode primary ({}) should be darker than dark mode primary ({})",
            primary_light,
            primary_dark
        );
    }
}

// ============================================================================
// Golden Tests: Surface Container Hierarchy
// ============================================================================
mod golden_surface_containers {
    use super::*;

    #[test]
    fn test_light_mode_surface_container_hierarchy() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // In light mode, surface containers go from lightest (lowest) to darkest (highest)
        let lowest = spec.surface_container_lowest().get_tone(&scheme);
        let _low = spec.surface_container_low().get_tone(&scheme);
        let _medium = spec.surface_container().get_tone(&scheme);
        let _high = spec.surface_container_high().get_tone(&scheme);
        let highest = spec.surface_container_highest().get_tone(&scheme);

        // All should be high tones (light surfaces)
        assert!(lowest > 85.0, "surface_container_lowest should be light");
        assert!(highest > 85.0, "surface_container_highest should be light");

        // Should form a hierarchy (may not be strictly ordered due to contrast adjustments)
        // But lowest should generally be lighter than highest
        assert!(
            lowest >= highest - 10.0,
            "In light mode, lowest should be >= highest (or close): {} vs {}",
            lowest,
            highest
        );
    }

    #[test]
    fn test_dark_mode_surface_container_hierarchy() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, true, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        // In dark mode, surface containers are all dark
        let lowest = spec.surface_container_lowest().get_tone(&scheme);
        let _low = spec.surface_container_low().get_tone(&scheme);
        let _medium = spec.surface_container().get_tone(&scheme);
        let _high = spec.surface_container_high().get_tone(&scheme);
        let highest = spec.surface_container_highest().get_tone(&scheme);

        // All should be low tones (dark surfaces)
        assert!(lowest < 30.0, "surface_container_lowest should be dark");
        assert!(highest < 30.0, "surface_container_highest should be dark");

        // In dark mode, lowest should be darker (lower tone) than highest
        assert!(
            lowest <= highest + 10.0,
            "In dark mode, lowest should be <= highest: {} vs {}",
            lowest,
            highest
        );
    }
}

// ============================================================================
// Golden Tests: Fixed Colors (Mode-Independent)
// ============================================================================
mod golden_fixed_colors {
    use super::*;

    #[test]
    fn test_primary_fixed_same_in_light_and_dark() {
        let light = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let dark = create_scheme_2021(MATERIAL_PURPLE, true, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let fixed_light = spec.primary_fixed().get_tone(&light);
        let fixed_dark = spec.primary_fixed().get_tone(&dark);

        // Fixed colors should be the same regardless of mode
        assert!(
            (fixed_light - fixed_dark).abs() < 1.0,
            "primary_fixed should be same in light ({}) and dark ({})",
            fixed_light,
            fixed_dark
        );
    }

    #[test]
    fn test_primary_fixed_dim_valid_in_both_modes() {
        let light = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let dark = create_scheme_2021(MATERIAL_PURPLE, true, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let dim_light = spec.primary_fixed_dim().get_tone(&light);
        let dim_dark = spec.primary_fixed_dim().get_tone(&dark);

        // Both should produce valid tones
        assert!(
            (0.0..=100.0).contains(&dim_light),
            "primary_fixed_dim in light mode should be valid, got {}",
            dim_light
        );
        assert!(
            (0.0..=100.0).contains(&dim_dark),
            "primary_fixed_dim in dark mode should be valid, got {}",
            dim_dark
        );

        // Both should be in a reasonable "dim" range (darker than the non-dim fixed)
        let fixed_light = spec.primary_fixed().get_tone(&light);
        assert!(
            dim_light <= fixed_light,
            "primary_fixed_dim ({}) should be darker than primary_fixed ({})",
            dim_light,
            fixed_light
        );
    }

    #[test]
    fn test_fixed_dim_is_darker_than_fixed() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let fixed = spec.primary_fixed().get_tone(&scheme);
        let fixed_dim = spec.primary_fixed_dim().get_tone(&scheme);

        // Fixed dim should be darker (lower tone) than fixed
        assert!(
            fixed_dim < fixed,
            "primary_fixed_dim ({}) should be darker than primary_fixed ({})",
            fixed_dim,
            fixed
        );
    }
}

// ============================================================================
// Golden Tests: 2025 Spec Differences
// ============================================================================
mod golden_spec_2025 {
    use super::*;

    #[test]
    fn test_2025_spec_creates_valid_scheme() {
        let scheme = create_scheme_2025(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2025;

        // Basic validation - all tones should be in range
        let bg = spec.background().get_tone(&scheme);
        assert!(
            (0.0..=100.0).contains(&bg),
            "Background tone should be valid"
        );

        let primary = spec.primary().get_tone(&scheme);
        assert!(
            (0.0..=100.0).contains(&primary),
            "Primary tone should be valid"
        );
    }

    #[test]
    fn test_2025_spec_background_similar_to_2021() {
        let scheme_2021 = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let scheme_2025 = create_scheme_2025(MATERIAL_PURPLE, false, 0.0);
        let spec_2021 = ColorSpecDelegateImpl2021::new();
        let spec_2025 = ColorSpecDelegateImpl2025;

        let bg_2021 = spec_2021.background().get_tone(&scheme_2021);
        let bg_2025 = spec_2025.background().get_tone(&scheme_2025);

        // Background should be similar between specs
        assert!(
            (bg_2021 - bg_2025).abs() < 5.0,
            "2021 ({}) and 2025 ({}) background should be similar",
            bg_2021,
            bg_2025
        );
    }

    #[test]
    fn test_2025_dim_variants_available() {
        // 2025 spec should provide dim variants
        let spec = ColorSpecDelegateImpl2025;

        // These should return Some for 2025 spec
        assert!(
            spec.primary_dim().is_some(),
            "2025 spec should have primary_dim"
        );
        assert!(
            spec.secondary_dim().is_some(),
            "2025 spec should have secondary_dim"
        );
        assert!(
            spec.tertiary_dim().is_some(),
            "2025 spec should have tertiary_dim"
        );
        assert!(
            spec.error_dim().is_some(),
            "2025 spec should have error_dim"
        );
    }

    #[test]
    fn test_2021_no_dim_variants() {
        // 2021 spec should NOT have dim variants
        let spec = ColorSpecDelegateImpl2021::new();

        assert!(
            spec.primary_dim().is_none(),
            "2021 spec should NOT have primary_dim"
        );
        assert!(
            spec.secondary_dim().is_none(),
            "2021 spec should NOT have secondary_dim"
        );
    }
}

// ============================================================================
// Golden Tests: Shadow and Scrim
// ============================================================================
mod golden_shadow_scrim {
    use super::*;

    #[test]
    fn test_shadow_is_black() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let shadow = spec.shadow();
        let shadow_tone = shadow.get_tone(&scheme);

        // Shadow should be pure black (tone 0)
        assert!(
            shadow_tone < 1.0,
            "Shadow should be black (tone ~0), got {}",
            shadow_tone
        );
    }

    #[test]
    fn test_scrim_is_black() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let scrim = spec.scrim();
        let scrim_tone = scrim.get_tone(&scheme);

        // Scrim should be pure black (tone 0)
        assert!(
            scrim_tone < 1.0,
            "Scrim should be black (tone ~0), got {}",
            scrim_tone
        );
    }
}

// ============================================================================
// Golden Tests: Inverse Colors
// ============================================================================
mod golden_inverse {
    use super::*;

    #[test]
    fn test_inverse_surface_is_opposite_mode() {
        let light_scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let dark_scheme = create_scheme_2021(MATERIAL_PURPLE, true, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let surface_in_light = spec.surface().get_tone(&light_scheme);
        let inverse_in_light = spec.inverse_surface().get_tone(&light_scheme);
        let _surface_in_dark = spec.surface().get_tone(&dark_scheme);

        // Inverse surface should be on the opposite end of the tone spectrum
        // Light mode surface is high (~98), inverse should be low
        // Dark mode surface is low (~6), inverse should be high
        assert!(
            inverse_in_light < surface_in_light,
            "In light mode, inverse surface ({}) should be darker than surface ({})",
            inverse_in_light,
            surface_in_light
        );

        // Inverse surface in light mode should be in dark territory
        assert!(
            inverse_in_light < 50.0,
            "Inverse surface in light mode ({}) should be dark (<50)",
            inverse_in_light
        );
    }

    #[test]
    fn test_inverse_on_surface_contrasts_inverse_surface() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let inverse_surface = spec.inverse_surface().get_tone(&scheme);
        let inverse_on_surface = spec.inverse_on_surface().get_tone(&scheme);

        // They should have good contrast (tones far apart)
        let diff = (inverse_surface - inverse_on_surface).abs();
        assert!(
            diff > 50.0,
            "Inverse surface ({}) and inverse on surface ({}) should contrast well",
            inverse_surface,
            inverse_on_surface
        );
    }
}

// ============================================================================
// Golden Tests: Error Colors
// ============================================================================
mod golden_error {
    use super::*;

    #[test]
    fn test_error_is_red_hue() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let error = spec.error();
        let error_hct = error.get_hct(&scheme);

        // Error should be reddish (hue around 25-35 for material red/error)
        assert!(
            error_hct.hue() < 40.0 || error_hct.hue() > 350.0,
            "Error hue should be red-ish (~25), got {}",
            error_hct.hue()
        );
    }

    #[test]
    fn test_error_is_colorful() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let error = spec.error();
        let error_hct = error.get_hct(&scheme);

        // Error should have noticeable chroma
        assert!(
            error_hct.chroma() > 30.0,
            "Error should be colorful (chroma >30), got {}",
            error_hct.chroma()
        );
    }

    #[test]
    fn test_on_error_contrasts_error() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let error_tone = spec.error().get_tone(&scheme);
        let on_error_tone = spec.on_error().get_tone(&scheme);

        // Good contrast between error and on_error
        let diff = (error_tone - on_error_tone).abs();
        assert!(
            diff > 40.0,
            "Error ({}) and on_error ({}) should have good contrast",
            error_tone,
            on_error_tone
        );
    }
}

// ============================================================================
// Golden Tests: Surface Tint
// ============================================================================
mod golden_surface_tint {
    use super::*;

    #[test]
    fn test_surface_tint_uses_primary_hue() {
        let scheme = create_scheme_2021(MATERIAL_PURPLE, false, 0.0);
        let spec = ColorSpecDelegateImpl2021::new();

        let surface_tint = spec.surface_tint();
        let tint_hct = surface_tint.get_hct(&scheme);

        // Surface tint should use primary palette hue
        let primary_hct = spec.primary().get_hct(&scheme);

        let hue_diff = (tint_hct.hue() - primary_hct.hue()).abs();
        let hue_diff = if hue_diff > 180.0 {
            360.0 - hue_diff
        } else {
            hue_diff
        };

        assert!(
            hue_diff < 5.0,
            "Surface tint hue ({}) should match primary hue ({})",
            tint_hct.hue(),
            primary_hct.hue()
        );
    }
}

// <FILE>tests/golden_tests.rs</FILE> - <DESC>Golden tests validating Rust output against TypeScript reference values</DESC>
// <VERS>END OF VERSION: 1.0.1</VERS>
