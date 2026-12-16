// <FILE>crates/mcu-dislike/tests/test_dislike_analyzer.rs</FILE> - <DESC>Tests for DislikeAnalyzer color analysis</DESC>
// <VERS>VERSION: 1.0.0</VERS>
// <WCTX>TDD for mcu-dislike crate implementation</WCTX>
// <CLOG>Initial comprehensive test suite for dislike color analysis</CLOG>

use approx::assert_relative_eq;
use mcu_dislike::DislikeAnalyzer;
use mcu_hct::Hct;

/// Tests for is_disliked function
mod is_disliked_tests {
    use super::*;

    #[test]
    fn test_disliked_color_dark_yellow_green() {
        // Hue 100 (yellow-green), high chroma, dark tone - should be disliked
        let hct = Hct::from(100.0, 50.0, 40.0);
        assert!(
            DislikeAnalyzer::is_disliked(&hct),
            "Dark yellow-green with high chroma should be disliked"
        );
    }

    #[test]
    fn test_disliked_color_boundary_hue_90() {
        // Hue exactly at lower boundary (90)
        let hct = Hct::from(90.0, 50.0, 40.0);
        assert!(
            DislikeAnalyzer::is_disliked(&hct),
            "Hue 90 with high chroma and dark tone should be disliked"
        );
    }

    #[test]
    fn test_disliked_color_boundary_hue_111() {
        // Hue exactly at upper boundary (111)
        let hct = Hct::from(111.0, 50.0, 40.0);
        assert!(
            DislikeAnalyzer::is_disliked(&hct),
            "Hue 111 with high chroma and dark tone should be disliked"
        );
    }

    #[test]
    fn test_not_disliked_hue_below_range() {
        // Hue 89 (below disliked range)
        let hct = Hct::from(89.0, 50.0, 40.0);
        assert!(
            !DislikeAnalyzer::is_disliked(&hct),
            "Hue 89 should not be disliked (below range)"
        );
    }

    #[test]
    fn test_not_disliked_hue_above_range() {
        // Hue 112 (above disliked range)
        let hct = Hct::from(112.0, 50.0, 40.0);
        assert!(
            !DislikeAnalyzer::is_disliked(&hct),
            "Hue 112 should not be disliked (above range)"
        );
    }

    #[test]
    fn test_not_disliked_low_chroma() {
        // Low chroma (neutral) colors are not disliked even in bad hue range
        let hct = Hct::from(100.0, 16.0, 40.0);
        assert!(
            !DislikeAnalyzer::is_disliked(&hct),
            "Low chroma (16) should not be disliked"
        );
    }

    #[test]
    fn test_not_disliked_high_tone() {
        // Light colors are not disliked even in bad hue range
        let hct = Hct::from(100.0, 50.0, 65.0);
        assert!(
            !DislikeAnalyzer::is_disliked(&hct),
            "High tone (65) should not be disliked"
        );
    }

    #[test]
    fn test_not_disliked_very_light() {
        // Very light colors are definitely not disliked
        let hct = Hct::from(100.0, 50.0, 90.0);
        assert!(
            !DislikeAnalyzer::is_disliked(&hct),
            "Very light tone (90) should not be disliked"
        );
    }

    #[test]
    fn test_not_disliked_neutral_gray() {
        // Neutral gray - no chroma, no hue issues
        let hct = Hct::from(0.0, 0.0, 50.0);
        assert!(
            !DislikeAnalyzer::is_disliked(&hct),
            "Neutral gray should not be disliked"
        );
    }

    #[test]
    fn test_not_disliked_pure_red() {
        // Pure red - wrong hue range
        let hct = Hct::from(0.0, 100.0, 50.0);
        assert!(
            !DislikeAnalyzer::is_disliked(&hct),
            "Pure red should not be disliked"
        );
    }

    #[test]
    fn test_not_disliked_pure_blue() {
        // Pure blue - wrong hue range
        let hct = Hct::from(270.0, 100.0, 30.0);
        assert!(
            !DislikeAnalyzer::is_disliked(&hct),
            "Pure blue should not be disliked"
        );
    }

    #[test]
    fn test_chroma_boundary_17() {
        // Chroma exactly at 17 (rounds to > 16)
        let hct = Hct::from(100.0, 17.0, 40.0);
        assert!(
            DislikeAnalyzer::is_disliked(&hct),
            "Chroma 17 with disliked hue and tone should be disliked"
        );
    }

    #[test]
    fn test_tone_boundary_64() {
        // Tone exactly at 64 (rounds to < 65)
        let hct = Hct::from(100.0, 50.0, 64.0);
        assert!(
            DislikeAnalyzer::is_disliked(&hct),
            "Tone 64 with disliked hue and chroma should be disliked"
        );
    }
}

/// Tests for fix_if_disliked function
mod fix_if_disliked_tests {
    use super::*;

    #[test]
    fn test_fix_disliked_color() {
        // Disliked color should be fixed to tone 70
        let hct = Hct::from(100.0, 50.0, 40.0);
        let fixed = DislikeAnalyzer::fix_if_disliked(&hct);

        // Fixed color should have tone 70
        assert_relative_eq!(fixed.tone(), 70.0, epsilon = 1.0);
        // Hue should be preserved
        assert_relative_eq!(fixed.hue(), hct.hue(), epsilon = 1.0);
        // Chroma should be close (may adjust slightly due to tone change)
        assert!(
            (fixed.chroma() - hct.chroma()).abs() < 10.0,
            "Chroma should be approximately preserved"
        );
    }

    #[test]
    fn test_fix_preserves_hue() {
        let hct = Hct::from(95.0, 40.0, 30.0);
        let fixed = DislikeAnalyzer::fix_if_disliked(&hct);

        assert_relative_eq!(fixed.hue(), hct.hue(), epsilon = 2.0);
    }

    #[test]
    fn test_fix_returns_tone_70() {
        let hct = Hct::from(105.0, 30.0, 50.0);
        let fixed = DislikeAnalyzer::fix_if_disliked(&hct);

        assert_relative_eq!(fixed.tone(), 70.0, epsilon = 1.0);
    }

    #[test]
    fn test_no_fix_needed_for_liked_color() {
        // Color that is not disliked should be returned unchanged
        let hct = Hct::from(200.0, 50.0, 50.0); // Blue-ish, not in disliked range
        let fixed = DislikeAnalyzer::fix_if_disliked(&hct);

        assert_eq!(
            fixed.to_int(),
            hct.to_int(),
            "Non-disliked color should be unchanged"
        );
    }

    #[test]
    fn test_no_fix_for_light_yellow_green() {
        // Light yellow-green (tone >= 65) should not be fixed
        let hct = Hct::from(100.0, 50.0, 70.0);
        let fixed = DislikeAnalyzer::fix_if_disliked(&hct);

        assert_eq!(
            fixed.to_int(),
            hct.to_int(),
            "Light yellow-green should not be fixed"
        );
    }

    #[test]
    fn test_no_fix_for_low_chroma() {
        // Low chroma should not be fixed
        let hct = Hct::from(100.0, 10.0, 40.0);
        let fixed = DislikeAnalyzer::fix_if_disliked(&hct);

        assert_eq!(
            fixed.to_int(),
            hct.to_int(),
            "Low chroma color should not be fixed"
        );
    }

    #[test]
    fn test_fix_multiple_disliked_colors() {
        // Test several disliked colors
        let test_cases = [
            (90.0, 30.0, 20.0),
            (95.0, 25.0, 35.0),
            (100.0, 40.0, 50.0),
            (105.0, 35.0, 45.0),
            (110.0, 50.0, 30.0),
        ];

        for (hue, chroma, tone) in test_cases {
            let hct = Hct::from(hue, chroma, tone);
            if DislikeAnalyzer::is_disliked(&hct) {
                let fixed = DislikeAnalyzer::fix_if_disliked(&hct);
                assert!(
                    (fixed.tone() - 70.0).abs() < 1.0,
                    "Fixed color at hue {}, chroma {}, tone {} should have tone 70, got {}",
                    hue,
                    chroma,
                    tone,
                    fixed.tone()
                );
            }
        }
    }

    #[test]
    fn test_fixed_color_is_no_longer_disliked() {
        // After fixing, the color should no longer be disliked
        let hct = Hct::from(100.0, 50.0, 40.0);
        assert!(
            DislikeAnalyzer::is_disliked(&hct),
            "Original should be disliked"
        );

        let fixed = DislikeAnalyzer::fix_if_disliked(&hct);
        assert!(
            !DislikeAnalyzer::is_disliked(&fixed),
            "Fixed color should no longer be disliked"
        );
    }
}

/// Integration tests
mod integration_tests {
    use super::*;

    #[test]
    fn test_round_trip_fix() {
        // Fix a disliked color, verify it's valid
        let original = Hct::from(100.0, 50.0, 40.0);
        let fixed = DislikeAnalyzer::fix_if_disliked(&original);

        // The fixed color should be a valid HCT
        assert!(fixed.tone() >= 0.0 && fixed.tone() <= 100.0);
        assert!(fixed.chroma() >= 0.0);
        assert!(fixed.hue() >= 0.0 && fixed.hue() < 360.0);
    }

    #[test]
    fn test_idempotent_fix() {
        // Fixing an already-fixed color should return the same result
        let original = Hct::from(100.0, 50.0, 40.0);
        let fixed_once = DislikeAnalyzer::fix_if_disliked(&original);
        let fixed_twice = DislikeAnalyzer::fix_if_disliked(&fixed_once);

        assert_eq!(
            fixed_once.to_int(),
            fixed_twice.to_int(),
            "Fixing should be idempotent"
        );
    }

    #[test]
    fn test_white_not_disliked() {
        let white = Hct::from(0.0, 0.0, 100.0);
        assert!(!DislikeAnalyzer::is_disliked(&white));
        assert_eq!(
            DislikeAnalyzer::fix_if_disliked(&white).to_int(),
            white.to_int()
        );
    }

    #[test]
    fn test_black_not_disliked() {
        let black = Hct::from(0.0, 0.0, 0.0);
        assert!(!DislikeAnalyzer::is_disliked(&black));
        assert_eq!(
            DislikeAnalyzer::fix_if_disliked(&black).to_int(),
            black.to_int()
        );
    }
}

// <FILE>crates/mcu-dislike/tests/test_dislike_analyzer.rs</FILE> - <DESC>Tests for DislikeAnalyzer color analysis</DESC>
// <VERS>END OF VERSION: 1.0.0</VERS>
