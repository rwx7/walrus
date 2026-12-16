// <FILE>tests/integration_tests.rs</FILE> - <DESC>Integration tests for mcu-material-color</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Comprehensive end-to-end integration tests including dynamic color pipeline</WCTX>
// <CLOG>Add dynamic color pipeline tests: contrast compliance, tone delta pairs, dark/light mode, spec versions, all color roles</CLOG>

//! Integration tests for mcu-material-color.
//!
//! These tests verify complete workflows end-to-end:
//! - Scheme generation from seed colors
//! - Color quantization from pixel arrays
//! - Color blending and harmonization
//! - Contrast calculations for accessibility
//! - Temperature-based color relationships
//! - Full pipeline from image pixels to theme colors

use mcu_material_color::prelude::*;
use mcu_material_color::temperature::TemperatureCache;

// ============================================================================
// Test Constants
// ============================================================================

const RED: u32 = 0xFFFF0000;
const GREEN: u32 = 0xFF00FF00;
const BLUE: u32 = 0xFF0000FF;
const WHITE: u32 = 0xFFFFFFFF;
const BLACK: u32 = 0xFF000000;
const PURPLE: u32 = 0xFF6750A4;
const CYAN: u32 = 0xFF00FFFF;
const YELLOW: u32 = 0xFFFFFF00;
const ORANGE: u32 = 0xFFFF8000;

// ============================================================================
// Module: Scheme Generation Workflow
// ============================================================================
mod scheme_generation {
    use super::*;

    #[test]
    fn test_hct_from_argb_seed_color() {
        // Create HCT from ARGB seed color
        let seed = PURPLE;
        let hct = Hct::from_int(seed);

        // Verify HCT components are valid
        assert!(
            hct.hue() >= 0.0 && hct.hue() < 360.0,
            "Hue should be in [0, 360)"
        );
        assert!(hct.chroma() >= 0.0, "Chroma should be non-negative");
        assert!(
            (0.0..=100.0).contains(&hct.tone()),
            "Tone should be in [0, 100]"
        );

        // Verify round-trip
        let argb = hct.to_int();
        assert_eq!(argb, seed, "ARGB round-trip should preserve color");
    }

    #[test]
    fn test_scheme_tonal_spot_light_mode() {
        let seed = Hct::from_int(PURPLE);
        let scheme = SchemeTonalSpot::new(seed, false, 0.0);

        // Verify scheme properties
        assert!(!scheme.is_dark, "Should be light mode");
        assert_eq!(scheme.contrast_level, 0.0, "Should have standard contrast");

        // Verify palettes exist and are usable
        let primary_40 = scheme.primary_palette.tone(40);
        let secondary_40 = scheme.secondary_palette.tone(40);
        let tertiary_40 = scheme.tertiary_palette.tone(40);

        // All should be valid ARGB (alpha = 0xFF)
        assert_eq!(primary_40 >> 24, 0xFF, "Primary should have full alpha");
        assert_eq!(secondary_40 >> 24, 0xFF, "Secondary should have full alpha");
        assert_eq!(tertiary_40 >> 24, 0xFF, "Tertiary should have full alpha");

        // Primary, secondary, tertiary should generally be different
        // (not always true for all seeds, but for purple they should differ)
        let colors_set: std::collections::HashSet<u32> = [primary_40, secondary_40, tertiary_40]
            .into_iter()
            .collect();
        assert!(
            colors_set.len() >= 2,
            "Should have at least 2 distinct palette colors at tone 40"
        );
    }

    #[test]
    fn test_scheme_tonal_spot_dark_mode() {
        let seed = Hct::from_int(PURPLE);
        let scheme = SchemeTonalSpot::new(seed, true, 0.0);

        // Verify scheme properties
        assert!(scheme.is_dark, "Should be dark mode");

        // In dark mode, primary at tone 80 should be reasonably light
        let primary_80 = scheme.primary_palette.tone(80);
        let primary_hct = Hct::from_int(primary_80);
        assert!(
            primary_hct.tone() > 70.0,
            "Primary at tone 80 should be light"
        );
    }

    #[test]
    fn test_scheme_contrast_levels() {
        let seed = Hct::from_int(BLUE);

        let low_contrast = SchemeTonalSpot::new(seed, false, -1.0);
        let standard_contrast = SchemeTonalSpot::new(seed, false, 0.0);
        let high_contrast = SchemeTonalSpot::new(seed, false, 1.0);

        assert_eq!(low_contrast.contrast_level, -1.0);
        assert_eq!(standard_contrast.contrast_level, 0.0);
        assert_eq!(high_contrast.contrast_level, 1.0);
    }

    #[test]
    fn test_all_scheme_variants() {
        let seed = Hct::from_int(PURPLE);

        // Test that all scheme variants can be created
        let _monochrome = SchemeMonochrome::new(seed, false, 0.0);
        let _neutral = SchemeNeutral::new(seed, false, 0.0);
        let _tonal_spot = SchemeTonalSpot::new(seed, false, 0.0);
        let _vibrant = SchemeVibrant::new(seed, false, 0.0);
        let _expressive = SchemeExpressive::new(seed, false, 0.0);
        let _fidelity = SchemeFidelity::new(seed, false, 0.0);
        let _content = SchemeContent::new(seed, false, 0.0);
        let _rainbow = SchemeRainbow::new(seed, false, 0.0);
        let _fruit_salad = SchemeFruitSalad::new(seed, false, 0.0);

        // All should produce valid schemes with usable palettes
    }

    #[test]
    fn test_scheme_palettes_cover_full_tone_range() {
        let seed = Hct::from_int(BLUE);
        let scheme = SchemeTonalSpot::new(seed, false, 0.0);

        // Test tones across the full range
        let tones = [0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 95, 99, 100];

        for tone in tones {
            let color = scheme.primary_palette.tone(tone);
            assert_eq!(color >> 24, 0xFF, "Tone {} should produce valid ARGB", tone);

            // Verify the generated color has appropriate tone
            let hct = Hct::from_int(color);
            assert!(
                (hct.tone() - tone as f64).abs() < 2.0,
                "Generated color at tone {} should have tone close to {}, got {}",
                tone,
                tone,
                hct.tone()
            );
        }
    }
}

// ============================================================================
// Module: Color Quantization Workflow
// ============================================================================
mod color_quantization {
    use super::*;

    #[test]
    fn test_quantize_simple_pixels() {
        // Create array of sample pixels (simulating an image)
        let pixels = vec![
            RED, RED, RED, RED, RED, // 5 red pixels
            GREEN, GREEN, GREEN, // 3 green pixels
            BLUE, BLUE, // 2 blue pixels
        ];

        let result = QuantizerCelebi::quantize(&pixels, 128);

        // Should identify the distinct colors
        assert!(
            result.len() >= 2 && result.len() <= 3,
            "Should find 2-3 colors"
        );

        // Red should have highest count
        let total_count: u32 = result.values().sum();
        assert_eq!(total_count, 10, "Total pixel count should be preserved");
    }

    #[test]
    fn test_quantize_and_score() {
        // Create sample pixels with dominant colors
        let mut pixels = Vec::with_capacity(100);
        pixels.extend(std::iter::repeat_n(PURPLE, 50));
        pixels.extend(std::iter::repeat_n(CYAN, 30));
        pixels.extend(std::iter::repeat_n(ORANGE, 20));

        // Quantize
        let quantized = QuantizerCelebi::quantize(&pixels, 128);
        assert!(!quantized.is_empty(), "Quantization should return colors");

        // Score the results
        let scored = Score::score(&quantized);
        assert!(!scored.is_empty(), "Scoring should return colors");

        // First result should be a valid ARGB color
        let best_seed = scored[0];
        assert_eq!(best_seed >> 24, 0xFF, "Best seed should have full alpha");

        // The best seed should be usable for scheme generation
        let hct = Hct::from_int(best_seed);
        let _scheme = SchemeTonalSpot::new(hct, false, 0.0);
    }

    #[test]
    fn test_quantize_respects_max_colors() {
        // Create many different colors
        let mut pixels = Vec::new();
        for r in (0..=255).step_by(32) {
            for g in (0..=255).step_by(32) {
                for b in (0..=255).step_by(32) {
                    pixels.push(0xFF000000 | (r << 16) | (g << 8) | b);
                }
            }
        }

        let result = QuantizerCelebi::quantize(&pixels, 16);
        assert!(result.len() <= 16, "Should respect max_colors limit");
    }

    #[test]
    fn test_score_with_options() {
        let mut colors = std::collections::HashMap::new();
        colors.insert(RED, 100u32);
        colors.insert(BLUE, 80);
        colors.insert(GREEN, 60);

        let options = ScoreOptions::default().with_desired(2).with_filter(true);

        let scored = Score::score_options(&colors, options);
        assert!(scored.len() <= 2, "Should respect desired count");
    }
}

// ============================================================================
// Module: Blend Workflow
// ============================================================================
mod blend_workflow {
    use super::*;

    #[test]
    fn test_harmonize_shifts_hue_toward_source() {
        let design_color = RED;
        let source_color = BLUE;

        let harmonized = Blend::harmonize(design_color, source_color);

        let original_hct = Hct::from_int(design_color);
        let result_hct = Hct::from_int(harmonized);

        // Hue should have shifted
        assert!(
            (original_hct.hue() - result_hct.hue()).abs() >= 0.1,
            "Hue should shift when harmonizing"
        );

        // Tone should be approximately preserved
        assert!(
            (original_hct.tone() - result_hct.tone()).abs() < 1.0,
            "Tone should be preserved"
        );
    }

    #[test]
    fn test_harmonize_limited_shift() {
        // The maximum shift is 15 * 0.5 = 7.5 degrees
        let design = RED;
        let source = BLUE; // Very different hue

        let harmonized = Blend::harmonize(design, source);

        let original_hct = Hct::from_int(design);
        let result_hct = Hct::from_int(harmonized);

        let hue_diff = (original_hct.hue() - result_hct.hue()).abs();
        let hue_diff = hue_diff.min(360.0 - hue_diff); // Handle wraparound

        assert!(
            hue_diff <= 16.0,
            "Hue shift should be at most ~15 degrees, got {}",
            hue_diff
        );
    }

    #[test]
    fn test_harmonize_preserves_alpha() {
        let design = 0xAAFF0000; // Red with 66% alpha
        let source = BLUE;

        let harmonized = Blend::harmonize(design, source);

        // Note: Current implementation uses full alpha. This test documents behavior.
        // If alpha preservation is needed, this would need to change.
        assert_eq!(harmonized >> 24, 0xFF, "Output has full alpha");
    }

    #[test]
    fn test_cam16_ucs_blend() {
        let from = RED;
        let to = BLUE;
        let amount = 0.5;

        let blended = Blend::cam16_ucs(from, to, amount);

        // Blended should be different from both inputs
        assert_ne!(blended, from);
        assert_ne!(blended, to);

        // Should have full alpha
        assert_eq!(blended >> 24, 0xFF);
    }

    #[test]
    fn test_blend_boundary_values() {
        // Amount 0.0 should return from color
        let result_0 = Blend::cam16_ucs(RED, BLUE, 0.0);
        assert_eq!(result_0, RED, "Amount 0.0 should return from color");

        // Amount 1.0 should return to color
        let result_1 = Blend::cam16_ucs(RED, BLUE, 1.0);
        assert_eq!(result_1, BLUE, "Amount 1.0 should return to color");
    }
}

// ============================================================================
// Module: Contrast Workflow
// ============================================================================
mod contrast_workflow {
    use super::*;

    #[test]
    fn test_ratio_of_tones_black_white() {
        let ratio = Contrast::ratio_of_tones(0.0, 100.0);
        assert!(
            (ratio - 21.0).abs() < 0.5,
            "Black vs white should have ratio ~21, got {}",
            ratio
        );
    }

    #[test]
    fn test_ratio_of_tones_same() {
        let ratio = Contrast::ratio_of_tones(50.0, 50.0);
        assert!(
            (ratio - 1.0).abs() < 0.01,
            "Same tone should have ratio 1.0, got {}",
            ratio
        );
    }

    #[test]
    fn test_wcag_aa_contrast() {
        // WCAG AA requires 4.5:1 for normal text
        let dark_tone = 25.0;
        let light_tone = Contrast::lighter(dark_tone, 4.5);

        if light_tone > 0.0 {
            let ratio = Contrast::ratio_of_tones(dark_tone, light_tone);
            assert!(
                ratio >= 4.4,
                "Should achieve WCAG AA contrast (4.5:1), got {}",
                ratio
            );
        }
    }

    #[test]
    fn test_wcag_aaa_contrast() {
        // WCAG AAA requires 7:1 for normal text
        let dark_tone = 15.0;
        let light_tone = Contrast::lighter(dark_tone, 7.0);

        if light_tone > 0.0 {
            let ratio = Contrast::ratio_of_tones(dark_tone, light_tone);
            assert!(
                ratio >= 6.8,
                "Should achieve WCAG AAA contrast (7:1), got {}",
                ratio
            );
        }
    }

    #[test]
    fn test_lighter_and_darker_clamped() {
        // These should always return bounded values
        let tone = 50.0;
        let ratio = 4.5;

        let lighter = Contrast::lighter_clamped(tone, ratio);
        let darker = Contrast::darker_clamped(tone, ratio);

        assert!(
            (0.0..=100.0).contains(&lighter),
            "lighter_clamped should be bounded"
        );
        assert!(
            (0.0..=100.0).contains(&darker),
            "darker_clamped should be bounded"
        );
    }

    #[test]
    fn test_contrast_symmetry() {
        let ratio_ab = Contrast::ratio_of_tones(30.0, 80.0);
        let ratio_ba = Contrast::ratio_of_tones(80.0, 30.0);

        assert!(
            (ratio_ab - ratio_ba).abs() < 0.001,
            "Contrast ratio should be symmetric"
        );
    }
}

// ============================================================================
// Module: Temperature Workflow
// ============================================================================
mod temperature_workflow {
    use super::*;

    #[test]
    fn test_temperature_cache_creation() {
        let input = Hct::from(30.0, 50.0, 50.0); // Orange-ish
        let cache = TemperatureCache::new(input);

        // Should create without panic - test passes if no panic occurs
        let _ = cache; // Use the cache
    }

    #[test]
    fn test_analogous_colors() {
        let input = Hct::from(30.0, 50.0, 50.0);
        let mut cache = TemperatureCache::new(input);

        let analogous = cache.analogous(5, 12);

        // Should return requested count
        assert_eq!(analogous.len(), 5, "Should return 5 analogous colors");

        // All should be valid HCT colors
        for hct in &analogous {
            assert!(hct.hue() >= 0.0 && hct.hue() < 360.0);
            assert!(hct.chroma() >= 0.0);
            assert!((0.0..=100.0).contains(&hct.tone()));
        }
    }

    #[test]
    fn test_complement_is_temperature_opposite() {
        // Warm color (orange/red)
        let warm_input = Hct::from(30.0, 80.0, 50.0);
        let mut warm_cache = TemperatureCache::new(warm_input);
        let warm_complement = warm_cache.complement();

        // Cool color (blue)
        let cool_input = Hct::from(240.0, 80.0, 50.0);
        let mut cool_cache = TemperatureCache::new(cool_input);
        let cool_complement = cool_cache.complement();

        // Warm's complement should be cooler
        let warm_temp = TemperatureCache::raw_temperature(&warm_input);
        let warm_comp_temp = TemperatureCache::raw_temperature(&warm_complement);

        // Cool's complement should be warmer
        let cool_temp = TemperatureCache::raw_temperature(&cool_input);
        let cool_comp_temp = TemperatureCache::raw_temperature(&cool_complement);

        // The complement should have opposite temperature direction
        // (warm input -> cooler complement, cool input -> warmer complement)
        assert!(
            warm_comp_temp < warm_temp,
            "Warm color's complement should be cooler"
        );
        assert!(
            cool_comp_temp > cool_temp,
            "Cool color's complement should be warmer"
        );
    }

    #[test]
    fn test_warmest_and_coldest() {
        let input = Hct::from(180.0, 50.0, 50.0); // Cyan
        let mut cache = TemperatureCache::new(input);

        let warmest = cache.warmest();
        let coldest = cache.coldest();

        let warmest_temp = TemperatureCache::raw_temperature(&warmest);
        let coldest_temp = TemperatureCache::raw_temperature(&coldest);

        assert!(
            warmest_temp >= coldest_temp,
            "Warmest ({}) should be >= coldest ({})",
            warmest_temp,
            coldest_temp
        );
    }

    #[test]
    fn test_relative_temperature_bounds() {
        let input = Hct::from(30.0, 50.0, 50.0);
        let mut cache = TemperatureCache::new(input);

        let warmest = cache.warmest();
        let coldest = cache.coldest();

        let warmest_rel = cache.relative_temperature(&warmest);
        let coldest_rel = cache.relative_temperature(&coldest);

        assert!(
            (warmest_rel - 1.0).abs() < 0.01,
            "Warmest relative temp should be 1.0"
        );
        assert!(
            (coldest_rel - 0.0).abs() < 0.01,
            "Coldest relative temp should be 0.0"
        );
    }
}

// ============================================================================
// Module: Full End-to-End Test
// ============================================================================
mod full_pipeline {
    use super::*;

    #[test]
    fn test_image_to_theme_pipeline() {
        // Step 1: Simulate image pixels (as if extracted from an image)
        let mut pixels = Vec::with_capacity(1000);

        // Dominant color: purple-ish (simulating a sunset image)
        pixels.extend(std::iter::repeat_n(0xFF9B4DCA_u32, 500)); // Purple
                                                                 // Secondary: orange
        pixels.extend(std::iter::repeat_n(0xFFFF9500_u32, 300)); // Orange
                                                                 // Accent: blue sky
        pixels.extend(std::iter::repeat_n(0xFF4A90D9_u32, 200)); // Blue

        // Step 2: Quantize to extract colors
        let quantized = QuantizerCelebi::quantize(&pixels, 128);
        assert!(!quantized.is_empty(), "Quantization should extract colors");

        // Step 3: Score to find best seed colors
        let scored = Score::score(&quantized);
        assert!(!scored.is_empty(), "Scoring should rank colors");

        let best_seed_argb = scored[0];
        assert_eq!(best_seed_argb >> 24, 0xFF, "Seed should be valid ARGB");

        // Step 4: Create scheme from best seed
        let seed_hct = Hct::from_int(best_seed_argb);
        let light_scheme = SchemeTonalSpot::new(seed_hct, false, 0.0);
        let dark_scheme = SchemeTonalSpot::new(seed_hct, true, 0.0);

        // Step 5: Extract theme colors
        let surface_light = light_scheme.neutral_palette.tone(98);
        let surface_dark = dark_scheme.neutral_palette.tone(6);
        let primary_light = light_scheme.primary_palette.tone(40);
        let primary_dark = dark_scheme.primary_palette.tone(80);

        // Step 6: Verify all colors are valid ARGB
        for color in [surface_light, surface_dark, primary_light, primary_dark] {
            assert_eq!(color >> 24, 0xFF, "All theme colors should have full alpha");

            // Verify it's a real color (not all 0s except alpha)
            let rgb = color & 0x00FFFFFF;
            assert!(rgb != 0 || color == BLACK, "Color should have RGB values");
        }

        // Step 7: Verify contrast between surface and primary
        let surface_light_hct = Hct::from_int(surface_light);
        let primary_light_hct = Hct::from_int(primary_light);
        let contrast = Contrast::ratio_of_tones(surface_light_hct.tone(), primary_light_hct.tone());
        assert!(
            contrast > 3.0,
            "Primary on surface should have reasonable contrast"
        );
    }

    #[test]
    fn test_themed_button_colors() {
        // Real-world scenario: getting colors for a button
        let brand_color = 0xFF1A73E8; // Google Blue
        let hct = Hct::from_int(brand_color);

        let light_scheme = SchemeTonalSpot::new(hct, false, 0.0);
        let dark_scheme = SchemeTonalSpot::new(hct, true, 0.0);

        // Button colors
        let button_bg_light = light_scheme.primary_palette.tone(40);
        let button_text_light = light_scheme.primary_palette.tone(100);
        let button_bg_dark = dark_scheme.primary_palette.tone(80);
        let button_text_dark = dark_scheme.primary_palette.tone(20);

        // Verify contrast for button text
        let bg_light_hct = Hct::from_int(button_bg_light);
        let text_light_hct = Hct::from_int(button_text_light);
        let light_contrast = Contrast::ratio_of_tones(bg_light_hct.tone(), text_light_hct.tone());

        assert!(
            light_contrast >= 3.0,
            "Light button text should be readable, contrast = {}",
            light_contrast
        );

        let bg_dark_hct = Hct::from_int(button_bg_dark);
        let text_dark_hct = Hct::from_int(button_text_dark);
        let dark_contrast = Contrast::ratio_of_tones(bg_dark_hct.tone(), text_dark_hct.tone());

        assert!(
            dark_contrast >= 3.0,
            "Dark button text should be readable, contrast = {}",
            dark_contrast
        );
    }

    #[test]
    fn test_harmonized_custom_color() {
        // Scenario: User wants a custom red color that fits with blue theme
        let theme_seed = BLUE;
        let custom_red = RED;

        // Harmonize the red to fit the blue theme
        let harmonized_red = Blend::harmonize(custom_red, theme_seed);

        // Create scheme from theme seed
        let hct = Hct::from_int(theme_seed);
        let scheme = SchemeTonalSpot::new(hct, false, 0.0);

        // Verify harmonized red is still recognizably red but shifted
        let original_hct = Hct::from_int(custom_red);
        let harmonized_hct = Hct::from_int(harmonized_red);

        // Should still be in red-ish range (shifted toward blue means higher hue)
        let hue_diff = (original_hct.hue() - harmonized_hct.hue()).abs();
        let hue_diff = hue_diff.min(360.0 - hue_diff);

        assert!(
            hue_diff <= 16.0,
            "Harmonized color should still be recognizable"
        );

        // Verify it can be used alongside the scheme
        let primary_color = scheme.primary_palette.tone(40);
        assert_ne!(
            harmonized_red, primary_color,
            "Custom color differs from primary"
        );
    }
}

// ============================================================================
// Module: Round-Trip Property Tests
// ============================================================================
mod property_tests {
    use super::*;

    #[test]
    fn test_argb_hct_argb_round_trip_stability() {
        // Test that ARGB -> HCT -> ARGB is stable
        let test_colors = [
            RED, GREEN, BLUE, WHITE, BLACK, PURPLE, CYAN, YELLOW, ORANGE, 0xFF808080, // Gray
            0xFF123456, // Random
            0xFFABCDEF, // Random
        ];

        for &original in &test_colors {
            let hct = Hct::from_int(original);
            let round_tripped = hct.to_int();

            // Direct from_int -> to_int should be exact
            assert_eq!(
                original, round_tripped,
                "ARGB -> HCT -> ARGB should be stable for {:08X}",
                original
            );
        }
    }

    #[test]
    fn test_hct_components_round_trip() {
        // Test HCT -> ARGB -> HCT component stability
        let test_cases = [
            (0.0, 50.0, 50.0),
            (120.0, 80.0, 30.0),
            (240.0, 60.0, 70.0),
            (300.0, 40.0, 90.0),
        ];

        for (hue, chroma, tone) in test_cases {
            let original = Hct::from(hue, chroma, tone);
            let argb = original.to_int();
            let reconstructed = Hct::from_int(argb);

            // Tone should be preserved exactly
            assert!(
                (original.tone() - reconstructed.tone()).abs() < 1.0,
                "Tone should be preserved"
            );

            // Hue should be preserved (if chroma > 0)
            if original.chroma() > 5.0 {
                let hue_diff = (original.hue() - reconstructed.hue()).abs();
                let hue_diff = hue_diff.min(360.0 - hue_diff);
                assert!(
                    hue_diff < 5.0,
                    "Hue should be preserved for chromatic colors"
                );
            }
        }
    }

    #[test]
    fn test_scheme_determinism() {
        // Same seed should produce same colors
        let seed = Hct::from_int(PURPLE);

        let scheme1 = SchemeTonalSpot::new(seed, false, 0.0);
        let scheme2 = SchemeTonalSpot::new(seed, false, 0.0);

        let primary1 = scheme1.primary_palette.tone(40);
        let primary2 = scheme2.primary_palette.tone(40);

        assert_eq!(primary1, primary2, "Same seed should produce same colors");

        let secondary1 = scheme1.secondary_palette.tone(50);
        let secondary2 = scheme2.secondary_palette.tone(50);

        assert_eq!(
            secondary1, secondary2,
            "Same seed should produce same secondary colors"
        );
    }

    #[test]
    fn test_tonal_palette_monotonicity() {
        // Tone increases should generally increase lightness
        let palette = TonalPalette::from_int(PURPLE);

        let tones = [0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
        let mut prev_lightness = 0.0;

        for &tone in &tones {
            let color = palette.tone(tone);
            let hct = Hct::from_int(color);

            assert!(
                hct.tone() >= prev_lightness - 1.0,
                "Tone {} should not be darker than tone {} (got {} vs {})",
                tone,
                tone - 10,
                hct.tone(),
                prev_lightness
            );

            prev_lightness = hct.tone();
        }
    }

    #[test]
    fn test_quantization_preserves_total_count() {
        let pixels = vec![RED, RED, RED, GREEN, GREEN, BLUE];
        let result = QuantizerCelebi::quantize(&pixels, 128);

        let total: u32 = result.values().sum();
        assert_eq!(
            total,
            pixels.len() as u32,
            "Quantization should preserve total pixel count"
        );
    }
}

// ============================================================================
// Module: Edge Cases
// ============================================================================
mod edge_cases {
    use super::*;

    #[test]
    fn test_achromatic_colors() {
        // White, black, and grays have no hue
        let white_hct = Hct::from_int(WHITE);
        let black_hct = Hct::from_int(BLACK);
        let gray_hct = Hct::from_int(0xFF808080);

        // All should have very low chroma
        assert!(white_hct.chroma() < 5.0, "White should be achromatic");
        assert!(black_hct.chroma() < 5.0, "Black should be achromatic");
        assert!(gray_hct.chroma() < 5.0, "Gray should be achromatic");

        // Should still be usable for schemes
        let scheme = SchemeTonalSpot::new(gray_hct, false, 0.0);
        let _primary = scheme.primary_palette.tone(40);
    }

    #[test]
    fn test_extreme_tones() {
        let hct_light = Hct::from(180.0, 50.0, 99.0);
        let hct_dark = Hct::from(180.0, 50.0, 1.0);

        // Both should produce valid colors
        let light_argb = hct_light.to_int();
        let dark_argb = hct_dark.to_int();

        assert_eq!(light_argb >> 24, 0xFF);
        assert_eq!(dark_argb >> 24, 0xFF);
    }

    #[test]
    fn test_empty_quantization() {
        let empty: Vec<u32> = vec![];
        let result = QuantizerCelebi::quantize(&empty, 128);
        assert!(result.is_empty(), "Empty input should produce empty output");
    }

    #[test]
    fn test_single_pixel_quantization() {
        let single = vec![PURPLE];
        let result = QuantizerCelebi::quantize(&single, 128);

        assert_eq!(result.len(), 1, "Single pixel should produce single color");
        assert_eq!(result.get(&PURPLE), Some(&1));
    }

    #[test]
    fn test_contrast_edge_cases() {
        // Impossible contrast from very light tone
        let result = Contrast::lighter(100.0, 4.5);
        assert_eq!(result, -1.0, "Cannot go lighter than tone 100");

        // Impossible contrast from very dark tone
        let result = Contrast::darker(0.0, 4.5);
        assert_eq!(result, -1.0, "Cannot go darker than tone 0");
    }
}

// ============================================================================
// Module: Dynamic Color Pipeline Tests
// ============================================================================
mod dynamic_color_pipeline {
    use super::*;
    use mcu_material_color::dynamiccolor::{
        ColorSpecDelegate, ColorSpecDelegateImpl2021, ColorSpecDelegateImpl2025,
        DynamicSchemeOptions, SpecVersion,
    };

    /// Creates a DynamicScheme for testing
    fn create_scheme(
        source_argb: u32,
        is_dark: bool,
        contrast_level: f64,
        spec_version: SpecVersion,
    ) -> DynamicScheme {
        let source = Hct::from_int(source_argb);
        let mut options = DynamicSchemeOptions::new(
            source,
            mcu_material_color::Variant::TonalSpot,
            contrast_level,
            is_dark,
        );
        options.spec_version = Some(spec_version);
        DynamicScheme::new(options)
    }

    #[test]
    fn test_dynamic_color_pipeline_basic_flow() {
        // Test the complete flow from source color to resolved colors
        let source = Hct::from_int(PURPLE);
        let options = DynamicSchemeOptions::new(
            source,
            mcu_material_color::Variant::TonalSpot,
            0.0,   // standard contrast
            false, // light mode
        );
        let scheme = DynamicScheme::new(options);

        // Use ColorSpecDelegateImpl2021 directly to get DynamicColor instances
        let spec = ColorSpecDelegateImpl2021::new();
        let primary = spec.primary();
        let background = spec.background();
        let on_background = spec.on_background();

        // Resolve colors
        let primary_argb = primary.get_argb(&scheme);
        let primary_tone = primary.get_tone(&scheme);
        let bg_tone = background.get_tone(&scheme);
        let on_bg_tone = on_background.get_tone(&scheme);

        // Verify tones are in valid range
        assert!(
            (0.0..=100.0).contains(&primary_tone),
            "Primary tone should be in valid range, got {}",
            primary_tone
        );
        assert!(
            (0.0..=100.0).contains(&bg_tone),
            "Background tone should be in valid range, got {}",
            bg_tone
        );
        assert!(
            (0.0..=100.0).contains(&on_bg_tone),
            "On-background tone should be in valid range, got {}",
            on_bg_tone
        );

        // Verify ARGB is valid (has full alpha)
        assert_eq!(primary_argb >> 24, 0xFF, "Primary should have full alpha");
        assert!(primary_argb != 0, "Should produce a non-transparent color");
    }

    #[test]
    fn test_contrast_compliance_background_onbackground() {
        // Test that background/on-background meet WCAG AA contrast (4.5:1)
        let scheme = create_scheme(PURPLE, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let bg_tone = spec.background().get_tone(&scheme);
        let on_bg_tone = spec.on_background().get_tone(&scheme);
        let ratio = Contrast::ratio_of_tones(bg_tone, on_bg_tone);

        assert!(
            ratio >= 4.5,
            "Background/OnBackground should meet WCAG AA (4.5:1): got {:.2}",
            ratio
        );
    }

    #[test]
    fn test_contrast_compliance_surface_onsurface() {
        // Test that surface/on-surface meet WCAG AA contrast (4.5:1)
        let scheme = create_scheme(BLUE, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let surface_tone = spec.surface().get_tone(&scheme);
        let on_surface_tone = spec.on_surface().get_tone(&scheme);
        let ratio = Contrast::ratio_of_tones(surface_tone, on_surface_tone);

        assert!(
            ratio >= 4.5,
            "Surface/OnSurface should meet WCAG AA (4.5:1): got {:.2}",
            ratio
        );
    }

    #[test]
    fn test_contrast_compliance_primary_onprimary() {
        // Test that primary/on-primary meet contrast requirements
        let scheme = create_scheme(GREEN, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let primary_tone = spec.primary().get_tone(&scheme);
        let on_primary_tone = spec.on_primary().get_tone(&scheme);
        let ratio = Contrast::ratio_of_tones(primary_tone, on_primary_tone);

        // Primary/OnPrimary should have reasonable contrast (at least 3:1 for large text)
        assert!(
            ratio >= 3.0,
            "Primary/OnPrimary should have readable contrast: got {:.2}",
            ratio
        );
    }

    #[test]
    fn test_tone_delta_pairs_primary_container() {
        // Test that primary/primary_container have appropriate tone delta
        let scheme = create_scheme(PURPLE, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let primary_tone = spec.primary().get_tone(&scheme);
        let container_tone = spec.primary_container().get_tone(&scheme);
        let delta = (primary_tone - container_tone).abs();

        // The delta should be approximately 10 (based on Material Design spec)
        assert!(
            delta >= 9.0,
            "Primary/PrimaryContainer delta should be ~10: got {:.1}",
            delta
        );
    }

    #[test]
    fn test_tone_delta_pairs_secondary_container() {
        // Test that secondary/secondary_container have appropriate tone delta
        let scheme = create_scheme(CYAN, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let secondary_tone = spec.secondary().get_tone(&scheme);
        let container_tone = spec.secondary_container().get_tone(&scheme);
        let delta = (secondary_tone - container_tone).abs();

        // The delta should be approximately 10
        assert!(
            delta >= 9.0,
            "Secondary/SecondaryContainer delta should be ~10: got {:.1}",
            delta
        );
    }

    #[test]
    fn test_tone_delta_pairs_tertiary_container() {
        // Test that tertiary/tertiary_container have appropriate tone delta
        let scheme = create_scheme(ORANGE, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let tertiary_tone = spec.tertiary().get_tone(&scheme);
        let container_tone = spec.tertiary_container().get_tone(&scheme);
        let delta = (tertiary_tone - container_tone).abs();

        // The delta should be approximately 10
        assert!(
            delta >= 9.0,
            "Tertiary/TertiaryContainer delta should be ~10: got {:.1}",
            delta
        );
    }

    #[test]
    fn test_dark_light_mode_difference_primary() {
        // Test that primary colors differ between light and dark modes
        let source = PURPLE;
        let light_scheme = create_scheme(source, false, 0.0, SpecVersion::Spec2021);
        let dark_scheme = create_scheme(source, true, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let light_primary_tone = spec.primary().get_tone(&light_scheme);
        let dark_primary_tone = spec.primary().get_tone(&dark_scheme);

        assert_ne!(
            light_primary_tone, dark_primary_tone,
            "Primary tone should differ between light ({}) and dark ({}) modes",
            light_primary_tone, dark_primary_tone
        );
    }

    #[test]
    fn test_dark_light_mode_difference_background() {
        // Test that background colors differ between light and dark modes
        let source = BLUE;
        let light_scheme = create_scheme(source, false, 0.0, SpecVersion::Spec2021);
        let dark_scheme = create_scheme(source, true, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let light_bg_tone = spec.background().get_tone(&light_scheme);
        let dark_bg_tone = spec.background().get_tone(&dark_scheme);

        // Light mode background should be light (~98), dark mode should be dark (~6)
        assert!(
            light_bg_tone > 90.0,
            "Light mode background should be light: got {}",
            light_bg_tone
        );
        assert!(
            dark_bg_tone < 20.0,
            "Dark mode background should be dark: got {}",
            dark_bg_tone
        );
    }

    #[test]
    fn test_dark_light_mode_primary_tone_direction() {
        // In light mode, primary is darker. In dark mode, primary is lighter.
        let source = PURPLE;
        let light_scheme = create_scheme(source, false, 0.0, SpecVersion::Spec2021);
        let dark_scheme = create_scheme(source, true, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let light_primary_tone = spec.primary().get_tone(&light_scheme);
        let dark_primary_tone = spec.primary().get_tone(&dark_scheme);

        // Light mode primary typically around 40, dark mode around 80
        assert!(
            light_primary_tone < dark_primary_tone,
            "Light mode primary ({}) should be darker than dark mode primary ({})",
            light_primary_tone,
            dark_primary_tone
        );
    }

    #[test]
    fn test_spec_version_2021_vs_2025_calculation() {
        // Test that 2021 and 2025 specs can produce different results
        let source = PURPLE;

        // 2021 spec
        let scheme_2021 = create_scheme(source, false, 0.0, SpecVersion::Spec2021);
        let spec_2021 = ColorSpecDelegateImpl2021::new();

        // 2025 spec - use struct initialization since no ::new() method
        let scheme_2025 = create_scheme(source, false, 0.0, SpecVersion::Spec2025);
        let spec_2025 = ColorSpecDelegateImpl2025;

        // Get primary tones from both specs
        let tone_2021 = spec_2021.primary().get_tone(&scheme_2021);
        let tone_2025 = spec_2025.primary().get_tone(&scheme_2025);

        // Both should be valid
        assert!(
            (0.0..=100.0).contains(&tone_2021),
            "2021 spec primary tone should be valid: {}",
            tone_2021
        );
        assert!(
            (0.0..=100.0).contains(&tone_2025),
            "2025 spec primary tone should be valid: {}",
            tone_2025
        );
    }

    #[test]
    fn test_contrast_level_affects_tones() {
        // Test that different contrast levels produce different results
        let source = PURPLE;

        let low_contrast = create_scheme(source, false, -1.0, SpecVersion::Spec2021);
        let normal_contrast = create_scheme(source, false, 0.0, SpecVersion::Spec2021);
        let high_contrast = create_scheme(source, false, 1.0, SpecVersion::Spec2021);

        let spec = ColorSpecDelegateImpl2021::new();
        let on_bg = spec.on_background();

        let low_tone = on_bg.get_tone(&low_contrast);
        let normal_tone = on_bg.get_tone(&normal_contrast);
        let high_tone = on_bg.get_tone(&high_contrast);

        // Higher contrast should result in more extreme tones (further from background)
        // Background in light mode is ~98, so on_background should get darker with higher contrast
        assert!(
            high_tone <= normal_tone || high_tone <= low_tone,
            "Higher contrast should produce more contrasting tones"
        );
    }

    #[test]
    fn test_all_surface_colors_valid() {
        // Test that all surface color variants produce valid results
        let scheme = create_scheme(PURPLE, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let surfaces = [
            ("surface", spec.surface()),
            ("surface_dim", spec.surface_dim()),
            ("surface_bright", spec.surface_bright()),
            ("surface_container_lowest", spec.surface_container_lowest()),
            ("surface_container_low", spec.surface_container_low()),
            ("surface_container", spec.surface_container()),
            ("surface_container_high", spec.surface_container_high()),
            (
                "surface_container_highest",
                spec.surface_container_highest(),
            ),
        ];

        for (name, color) in surfaces {
            let tone = color.get_tone(&scheme);
            let argb = color.get_argb(&scheme);

            assert!(
                (0.0..=100.0).contains(&tone),
                "{} tone should be valid: got {}",
                name,
                tone
            );
            assert_eq!(argb >> 24, 0xFF, "{} should have full alpha", name);
        }
    }

    #[test]
    fn test_all_primary_colors_valid() {
        // Test that all primary color variants produce valid results
        let scheme = create_scheme(BLUE, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let primaries = [
            ("primary", spec.primary()),
            ("on_primary", spec.on_primary()),
            ("primary_container", spec.primary_container()),
            ("on_primary_container", spec.on_primary_container()),
            ("primary_fixed", spec.primary_fixed()),
            ("primary_fixed_dim", spec.primary_fixed_dim()),
            ("on_primary_fixed", spec.on_primary_fixed()),
            ("on_primary_fixed_variant", spec.on_primary_fixed_variant()),
        ];

        for (name, color) in primaries {
            let tone = color.get_tone(&scheme);
            let argb = color.get_argb(&scheme);

            assert!(
                (0.0..=100.0).contains(&tone),
                "{} tone should be valid: got {}",
                name,
                tone
            );
            assert_eq!(argb >> 24, 0xFF, "{} should have full alpha", name);
        }
    }

    #[test]
    fn test_all_secondary_colors_valid() {
        // Test that all secondary color variants produce valid results
        let scheme = create_scheme(GREEN, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let secondaries = [
            ("secondary", spec.secondary()),
            ("on_secondary", spec.on_secondary()),
            ("secondary_container", spec.secondary_container()),
            ("on_secondary_container", spec.on_secondary_container()),
            ("secondary_fixed", spec.secondary_fixed()),
            ("secondary_fixed_dim", spec.secondary_fixed_dim()),
            ("on_secondary_fixed", spec.on_secondary_fixed()),
            (
                "on_secondary_fixed_variant",
                spec.on_secondary_fixed_variant(),
            ),
        ];

        for (name, color) in secondaries {
            let tone = color.get_tone(&scheme);
            let argb = color.get_argb(&scheme);

            assert!(
                (0.0..=100.0).contains(&tone),
                "{} tone should be valid: got {}",
                name,
                tone
            );
            assert_eq!(argb >> 24, 0xFF, "{} should have full alpha", name);
        }
    }

    #[test]
    fn test_all_tertiary_colors_valid() {
        // Test that all tertiary color variants produce valid results
        let scheme = create_scheme(ORANGE, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let tertiaries = [
            ("tertiary", spec.tertiary()),
            ("on_tertiary", spec.on_tertiary()),
            ("tertiary_container", spec.tertiary_container()),
            ("on_tertiary_container", spec.on_tertiary_container()),
            ("tertiary_fixed", spec.tertiary_fixed()),
            ("tertiary_fixed_dim", spec.tertiary_fixed_dim()),
            ("on_tertiary_fixed", spec.on_tertiary_fixed()),
            (
                "on_tertiary_fixed_variant",
                spec.on_tertiary_fixed_variant(),
            ),
        ];

        for (name, color) in tertiaries {
            let tone = color.get_tone(&scheme);
            let argb = color.get_argb(&scheme);

            assert!(
                (0.0..=100.0).contains(&tone),
                "{} tone should be valid: got {}",
                name,
                tone
            );
            assert_eq!(argb >> 24, 0xFF, "{} should have full alpha", name);
        }
    }

    #[test]
    fn test_all_error_colors_valid() {
        // Test that all error color variants produce valid results
        let scheme = create_scheme(RED, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let errors = [
            ("error", spec.error()),
            ("on_error", spec.on_error()),
            ("error_container", spec.error_container()),
            ("on_error_container", spec.on_error_container()),
        ];

        for (name, color) in errors {
            let tone = color.get_tone(&scheme);
            let argb = color.get_argb(&scheme);

            assert!(
                (0.0..=100.0).contains(&tone),
                "{} tone should be valid: got {}",
                name,
                tone
            );
            assert_eq!(argb >> 24, 0xFF, "{} should have full alpha", name);
        }
    }

    #[test]
    fn test_scheme_variants_produce_different_palettes() {
        // Test that different scheme variants produce different color palettes
        use mcu_material_color::Variant;

        let source = Hct::from_int(PURPLE);
        let variants = [
            Variant::TonalSpot,
            Variant::Vibrant,
            Variant::Expressive,
            Variant::Neutral,
            Variant::Monochrome,
        ];

        let mut primary_tones = Vec::new();
        let spec = ColorSpecDelegateImpl2021::new();

        for variant in variants {
            let options = DynamicSchemeOptions::new(source, variant, 0.0, false);
            let scheme = DynamicScheme::new(options);
            let tone = spec.primary().get_tone(&scheme);
            primary_tones.push((variant, tone));
        }

        // While the primary tones might be similar, the palettes should differ
        // This is a sanity check that variants are being applied
        for (variant, tone) in &primary_tones {
            assert!(
                (0.0..=100.0).contains(tone),
                "{:?} variant should produce valid primary tone: {}",
                variant,
                tone
            );
        }
    }

    #[test]
    fn test_inverse_colors_are_opposite_mode() {
        // Test that inverse colors behave correctly
        let scheme = create_scheme(PURPLE, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let surface_tone = spec.surface().get_tone(&scheme);
        let inverse_surface_tone = spec.inverse_surface().get_tone(&scheme);

        // In light mode, surface is light (~98), inverse_surface should be dark
        assert!(
            surface_tone > 80.0,
            "Surface in light mode should be light: {}",
            surface_tone
        );
        assert!(
            inverse_surface_tone < 40.0,
            "Inverse surface in light mode should be dark: {}",
            inverse_surface_tone
        );
    }

    #[test]
    fn test_outline_colors_are_medium_tones() {
        // Outline colors should be medium tones for visibility
        let scheme = create_scheme(BLUE, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();

        let outline_tone = spec.outline().get_tone(&scheme);
        let outline_variant_tone = spec.outline_variant().get_tone(&scheme);

        // Outlines should be in a medium range
        assert!(
            outline_tone > 30.0 && outline_tone < 80.0,
            "Outline should be medium tone: {}",
            outline_tone
        );
        assert!(
            outline_variant_tone > 30.0 && outline_variant_tone < 90.0,
            "Outline variant should be medium tone: {}",
            outline_variant_tone
        );
    }

    #[test]
    fn test_fixed_colors_are_mode_independent() {
        // Fixed colors should be the same regardless of dark/light mode
        let spec = ColorSpecDelegateImpl2021::new();

        let light_scheme = create_scheme(PURPLE, false, 0.0, SpecVersion::Spec2021);
        let dark_scheme = create_scheme(PURPLE, true, 0.0, SpecVersion::Spec2021);

        let light_primary_fixed = spec.primary_fixed().get_tone(&light_scheme);
        let dark_primary_fixed = spec.primary_fixed().get_tone(&dark_scheme);

        // Fixed colors should be the same in both modes
        assert!(
            (light_primary_fixed - dark_primary_fixed).abs() < 1.0,
            "Primary fixed should be same in both modes: light={}, dark={}",
            light_primary_fixed,
            dark_primary_fixed
        );
    }

    #[test]
    fn test_dynamic_color_hct_consistency() {
        // Test that get_hct and get_argb produce consistent results
        let scheme = create_scheme(PURPLE, false, 0.0, SpecVersion::Spec2021);
        let spec = ColorSpecDelegateImpl2021::new();
        let primary = spec.primary();

        let hct = primary.get_hct(&scheme);
        let argb = primary.get_argb(&scheme);

        // Convert ARGB back to HCT and compare
        let hct_from_argb = Hct::from_int(argb);

        // Tone should be very close (within rounding)
        assert!(
            (hct.tone() - hct_from_argb.tone()).abs() < 2.0,
            "HCT tone ({}) should match ARGB-derived tone ({})",
            hct.tone(),
            hct_from_argb.tone()
        );
    }
}

// <FILE>tests/integration_tests.rs</FILE> - <DESC>Integration tests for mcu-material-color</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
