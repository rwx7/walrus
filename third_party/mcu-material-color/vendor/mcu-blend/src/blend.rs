// <FILE>crates/mcu-blend/src/blend.rs</FILE> - <DESC>Color blending functions in HCT and CAM16-UCS</DESC>
// <VERS>VERSION: 1.1.1</VERS>
// <WCTX>Fix harmonize rotation cap formula to match TypeScript reference</WCTX>
// <CLOG>Fix rotation formula: (diff * 0.5).min(15.0) instead of diff.min(15.0) * 0.5</CLOG>

use mcu_hct::{Cam16, Hct};
use mcu_utils::color::lstar_from_argb;
use mcu_utils::math::{difference_degrees, rotation_direction, sanitize_degrees_double};

/// Color blending operations for combining colors in perceptually uniform spaces.
///
/// This struct provides static methods for blending colors using HCT and CAM16
/// color spaces. These blending operations are designed to produce visually
/// pleasing results that respect human color perception.
pub struct Blend;

impl Blend {
    /// Blend the design color's HCT hue towards the key color's HCT hue,
    /// in a way that leaves the original color recognizable and recognizably
    /// shifted towards the key color.
    ///
    /// # Arguments
    ///
    /// * `design_color` - ARGB representation of an arbitrary color
    /// * `source_color` - ARGB representation of the main theme color
    ///
    /// # Returns
    ///
    /// The design color with a hue shifted towards the system's color,
    /// a slightly warmer/cooler variant of the design color's hue.
    ///
    /// # Example
    ///
    /// ```
    /// use mcu_blend::Blend;
    ///
    /// let red = 0xFFFF0000u32;
    /// let blue = 0xFF0000FFu32;
    /// let harmonized = Blend::harmonize(red, blue);
    /// // The red is shifted slightly towards blue
    /// ```
    pub fn harmonize(design_color: u32, source_color: u32) -> u32 {
        let from_hct = Hct::from_int(design_color);
        let to_hct = Hct::from_int(source_color);

        let difference = difference_degrees(from_hct.hue(), to_hct.hue());
        let rotation = (difference * 0.5).min(15.0);
        let direction = rotation_direction(from_hct.hue(), to_hct.hue());
        let output_hue = sanitize_degrees_double(from_hct.hue() + rotation * direction);

        Hct::from(output_hue, from_hct.chroma(), from_hct.tone()).to_int()
    }

    /// Blends hue from one color into another. The chroma and tone of
    /// the original color are maintained.
    ///
    /// # Arguments
    ///
    /// * `from` - ARGB representation of color
    /// * `to` - ARGB representation of color
    /// * `amount` - How much blending to perform; 0.0 >= and <= 1.0
    ///
    /// # Returns
    ///
    /// `from`, with a hue blended towards `to`. Chroma and tone are constant.
    ///
    /// # Example
    ///
    /// ```
    /// use mcu_blend::Blend;
    ///
    /// let red = 0xFFFF0000u32;
    /// let blue = 0xFF0000FFu32;
    /// let blended = Blend::hct_hue(red, blue, 0.5);
    /// // The hue is halfway between red and blue, but chroma/tone from red
    /// ```
    pub fn hct_hue(from: u32, to: u32, amount: f64) -> u32 {
        let ucs = Self::cam16_ucs(from, to, amount);
        let ucs_cam = Cam16::from_int(ucs);
        let from_cam = Cam16::from_int(from);

        let blended = Hct::from(ucs_cam.hue, from_cam.chroma, lstar_from_argb(from));
        blended.to_int()
    }

    /// Blend in CAM16-UCS space.
    ///
    /// CAM16-UCS is a perceptually uniform color space, making it ideal for
    /// blending colors in a way that looks natural to human vision.
    ///
    /// # Arguments
    ///
    /// * `from` - ARGB representation of color
    /// * `to` - ARGB representation of color
    /// * `amount` - How much blending to perform; 0.0 >= and <= 1.0
    ///
    /// # Returns
    ///
    /// `from`, blended towards `to`. Hue, chroma, and tone will change.
    ///
    /// # Example
    ///
    /// ```
    /// use mcu_blend::Blend;
    ///
    /// let red = 0xFFFF0000u32;
    /// let blue = 0xFF0000FFu32;
    /// let blended = Blend::cam16_ucs(red, blue, 0.5);
    /// // A color halfway between red and blue in CAM16-UCS space
    /// ```
    pub fn cam16_ucs(from: u32, to: u32, amount: f64) -> u32 {
        let from_cam = Cam16::from_int(from);
        let to_cam = Cam16::from_int(to);

        let from_j = from_cam.jstar;
        let from_a = from_cam.astar;
        let from_b = from_cam.bstar;

        let to_j = to_cam.jstar;
        let to_a = to_cam.astar;
        let to_b = to_cam.bstar;

        let jstar = from_j + (to_j - from_j) * amount;
        let astar = from_a + (to_a - from_a) * amount;
        let bstar = from_b + (to_b - from_b) * amount;

        Cam16::from_ucs(jstar, astar, bstar).to_int()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcu_hct::Hct;

    const RED: u32 = 0xFFFF0000;
    const BLUE: u32 = 0xFF0000FF;
    const GREEN: u32 = 0xFF00FF00;
    const YELLOW: u32 = 0xFFFFFF00;

    // ==================== harmonize tests ====================

    #[test]
    fn test_harmonize_red_to_blue() {
        // Red hue should shift towards blue
        let result = Blend::harmonize(RED, BLUE);
        let original_hct = Hct::from_int(RED);
        let result_hct = Hct::from_int(result);

        // Hue should have shifted
        assert_ne!(result_hct.hue(), original_hct.hue());

        // Tone should be approximately preserved
        // Note: Chroma may change because maximum chroma varies with hue
        assert!((result_hct.tone() - original_hct.tone()).abs() < 1.0);
    }

    #[test]
    fn test_harmonize_preserves_tone() {
        let result = Blend::harmonize(RED, GREEN);
        let original_hct = Hct::from_int(RED);
        let result_hct = Hct::from_int(result);

        // Tone should be approximately the same
        assert!((result_hct.tone() - original_hct.tone()).abs() < 1.0);
    }

    #[test]
    fn test_harmonize_max_shift_15_degrees() {
        // Even with very different hues, shift should be limited
        let result = Blend::harmonize(RED, BLUE);
        let original_hct = Hct::from_int(RED);
        let result_hct = Hct::from_int(result);

        // Calculate hue difference considering circular nature
        let hue_diff = difference_degrees(original_hct.hue(), result_hct.hue());

        // Maximum shift is (diff * 0.5).min(15.0), so max rotation is 15 degrees
        // Allow small tolerance for floating point precision in HCT round-trip
        assert!(
            hue_diff <= 15.5,
            "Hue shifted too much: {} degrees",
            hue_diff
        );
    }

    #[test]
    fn test_harmonize_same_color() {
        // Harmonizing a color with itself should return the same color
        let result = Blend::harmonize(RED, RED);
        assert_eq!(result, RED);
    }

    #[test]
    fn test_harmonize_similar_hues() {
        // Colors with similar hues should have minimal shift
        let orange = 0xFFFF8000u32;
        let result = Blend::harmonize(RED, orange);
        let original_hct = Hct::from_int(RED);
        let result_hct = Hct::from_int(result);

        let hue_diff = difference_degrees(original_hct.hue(), result_hct.hue());
        // Maximum shift is capped at half the difference (up to 15 degrees max)
        // For similar colors, shift should still be bounded
        assert!(
            hue_diff <= 15.1,
            "Hue shifted too much for similar colors: {} degrees",
            hue_diff
        );
    }

    // ==================== hct_hue tests ====================

    #[test]
    fn test_hct_hue_preserves_chroma() {
        let result = Blend::hct_hue(RED, BLUE, 0.5);
        let original_cam = Cam16::from_int(RED);
        let result_hct = Hct::from_int(result);

        // Chroma should be approximately preserved from the original.
        // Note: The actual chroma may be lower if the maximum achievable chroma
        // at the new hue is less than requested. This is by design in HCT.
        // We verify that the chroma is within a reasonable range.
        assert!(
            result_hct.chroma() > 0.0 && result_hct.chroma() <= original_cam.chroma + 1.0,
            "Chroma not in expected range: original={}, result={}",
            original_cam.chroma,
            result_hct.chroma()
        );
    }

    #[test]
    fn test_hct_hue_preserves_tone() {
        let result = Blend::hct_hue(RED, BLUE, 0.5);
        let original_tone = lstar_from_argb(RED);
        let result_hct = Hct::from_int(result);

        // Tone should be exactly preserved
        assert!(
            (result_hct.tone() - original_tone).abs() < 1.0,
            "Tone not preserved: original={}, result={}",
            original_tone,
            result_hct.tone()
        );
    }

    #[test]
    fn test_hct_hue_amount_zero() {
        // Amount 0 should return the original color
        let result = Blend::hct_hue(RED, BLUE, 0.0);
        assert_eq!(result, RED);
    }

    #[test]
    fn test_hct_hue_amount_one() {
        // Amount 1 should have hue close to target
        let result = Blend::hct_hue(RED, BLUE, 1.0);
        let target_hct = Hct::from_int(BLUE);
        let result_hct = Hct::from_int(result);

        let hue_diff = difference_degrees(result_hct.hue(), target_hct.hue());
        assert!(
            hue_diff < 5.0,
            "Hue should be close to target: diff={}",
            hue_diff
        );
    }

    #[test]
    fn test_hct_hue_interpolates() {
        // Amount 0.5 should give intermediate hue
        let result_25 = Blend::hct_hue(RED, BLUE, 0.25);
        let result_50 = Blend::hct_hue(RED, BLUE, 0.50);
        let result_75 = Blend::hct_hue(RED, BLUE, 0.75);

        let original_hct = Hct::from_int(RED);
        let _target_hct = Hct::from_int(BLUE);

        let hct_25 = Hct::from_int(result_25);
        let hct_50 = Hct::from_int(result_50);
        let hct_75 = Hct::from_int(result_75);

        // Each should be further from original than the previous
        let diff_orig_25 = difference_degrees(original_hct.hue(), hct_25.hue());
        let diff_orig_50 = difference_degrees(original_hct.hue(), hct_50.hue());
        let diff_orig_75 = difference_degrees(original_hct.hue(), hct_75.hue());

        assert!(
            diff_orig_25 < diff_orig_50,
            "25% should be closer to original than 50%: {} vs {}",
            diff_orig_25,
            diff_orig_50
        );
        assert!(
            diff_orig_50 < diff_orig_75,
            "50% should be closer to original than 75%: {} vs {}",
            diff_orig_50,
            diff_orig_75
        );
    }

    // ==================== cam16_ucs tests ====================

    #[test]
    fn test_cam16_ucs_amount_zero() {
        // Amount 0 should return the original color
        let result = Blend::cam16_ucs(RED, BLUE, 0.0);
        assert_eq!(result, RED);
    }

    #[test]
    fn test_cam16_ucs_amount_one() {
        // Amount 1 should return the target color
        let result = Blend::cam16_ucs(RED, BLUE, 1.0);
        assert_eq!(result, BLUE);
    }

    #[test]
    fn test_cam16_ucs_intermediate() {
        // Intermediate amount should produce intermediate color
        let result = Blend::cam16_ucs(RED, BLUE, 0.5);

        // Result should be different from both inputs
        assert_ne!(result, RED);
        assert_ne!(result, BLUE);
    }

    #[test]
    fn test_cam16_ucs_symmetry() {
        // Blending A to B at 0.3 should be similar to blending B to A at 0.7
        let result_a_to_b = Blend::cam16_ucs(RED, BLUE, 0.3);
        let result_b_to_a = Blend::cam16_ucs(BLUE, RED, 0.7);

        // They might not be exactly equal due to rounding, but should be close
        let cam_ab = Cam16::from_int(result_a_to_b);
        let cam_ba = Cam16::from_int(result_b_to_a);

        assert!(
            (cam_ab.jstar - cam_ba.jstar).abs() < 1.0,
            "jstar not symmetric: {} vs {}",
            cam_ab.jstar,
            cam_ba.jstar
        );
    }

    #[test]
    fn test_cam16_ucs_same_color() {
        // Blending a color with itself should return the same color
        let result = Blend::cam16_ucs(RED, RED, 0.5);
        assert_eq!(result, RED);
    }

    #[test]
    fn test_cam16_ucs_linear_interpolation() {
        // The UCS coordinates should interpolate linearly
        let from_cam = Cam16::from_int(RED);
        let to_cam = Cam16::from_int(BLUE);

        let result = Blend::cam16_ucs(RED, BLUE, 0.5);
        let result_cam = Cam16::from_int(result);

        let expected_jstar = (from_cam.jstar + to_cam.jstar) / 2.0;
        let expected_astar = (from_cam.astar + to_cam.astar) / 2.0;
        let expected_bstar = (from_cam.bstar + to_cam.bstar) / 2.0;

        assert!(
            (result_cam.jstar - expected_jstar).abs() < 1.0,
            "jstar not linear: expected={}, got={}",
            expected_jstar,
            result_cam.jstar
        );
        assert!(
            (result_cam.astar - expected_astar).abs() < 1.0,
            "astar not linear: expected={}, got={}",
            expected_astar,
            result_cam.astar
        );
        assert!(
            (result_cam.bstar - expected_bstar).abs() < 1.0,
            "bstar not linear: expected={}, got={}",
            expected_bstar,
            result_cam.bstar
        );
    }

    // ==================== Integration tests ====================

    #[test]
    fn test_harmonize_with_various_colors() {
        let colors = [RED, GREEN, BLUE, YELLOW, 0xFF800080u32, 0xFF008080u32];

        for &design in &colors {
            for &source in &colors {
                // Should not panic
                let result = Blend::harmonize(design, source);

                // Result should be a valid ARGB color with full alpha
                assert_eq!(result >> 24, 0xFF, "Alpha should be preserved");
            }
        }
    }

    #[test]
    fn test_hct_hue_with_various_amounts() {
        let amounts = [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0];

        for &amount in &amounts {
            // Should not panic
            let result = Blend::hct_hue(RED, BLUE, amount);

            // Result should be a valid ARGB color with full alpha
            assert_eq!(result >> 24, 0xFF, "Alpha should be preserved");
        }
    }

    #[test]
    fn test_cam16_ucs_with_various_amounts() {
        let amounts = [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0];

        for &amount in &amounts {
            // Should not panic
            let result = Blend::cam16_ucs(GREEN, YELLOW, amount);

            // Result should be a valid ARGB color with full alpha
            assert_eq!(result >> 24, 0xFF, "Alpha should be preserved");
        }
    }
}

// <FILE>crates/mcu-blend/src/blend.rs</FILE> - <DESC>Color blending functions in HCT and CAM16-UCS</DESC>
// <VERS>END OF VERSION: 1.1.1</VERS>
