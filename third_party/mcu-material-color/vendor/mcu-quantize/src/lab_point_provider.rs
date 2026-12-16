// <FILE>crates/mcu-quantize/src/lab_point_provider.rs</FILE> - <DESC>LAB color space point provider for quantization</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Implement LAB point provider for K-Means color quantization</WCTX>
// <CLOG>Implement PointProvider trait for Lab color space conversions</CLOG>

//! Lab color space point provider for quantization.
//!
//! Provides conversions needed for K-Means quantization using the Lab
//! (L*a*b*) color space, which is perceptually uniform.

use mcu_utils::{argb_from_lab, lab_from_argb};

use crate::PointProvider;

/// Provides points in Lab (L*a*b*) color space for quantization.
///
/// Lab color space is perceptually uniform, meaning that a change of
/// the same amount in a color value produces a change of about the same
/// visual importance. This makes it ideal for color quantization.
#[derive(Debug, Clone, Copy, Default)]
pub struct LabPointProvider;

impl LabPointProvider {
    /// Creates a new LabPointProvider.
    #[inline]
    pub fn new() -> Self {
        Self
    }
}

impl PointProvider for LabPointProvider {
    /// Convert a color represented in ARGB to a 3-element array of L*a*b*
    /// coordinates of the color.
    fn from_int(&self, argb: u32) -> [f64; 3] {
        lab_from_argb(argb)
    }

    /// Convert a 3-element array of L*a*b* coordinates to ARGB.
    fn to_int(&self, point: [f64; 3]) -> u32 {
        argb_from_lab(point[0], point[1], point[2])
    }

    /// Calculate the squared distance between two Lab colors.
    ///
    /// This uses the standard CIE 1976 delta E formula without the square
    /// root, as the relative ordering is the same with or without it.
    /// Avoiding the square root is a minor optimization that helps since
    /// this method is called at least once for each pixel in an image.
    fn distance(&self, from: [f64; 3], to: [f64; 3]) -> f64 {
        let dl = from[0] - to[0];
        let da = from[1] - to[1];
        let db = from[2] - to[2];
        dl * dl + da * da + db * db
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: u32 = 0xFFFF0000;
    const GREEN: u32 = 0xFF00FF00;
    const BLUE: u32 = 0xFF0000FF;
    const WHITE: u32 = 0xFFFFFFFF;
    const BLACK: u32 = 0xFF000000;

    #[test]
    fn test_from_int_white() {
        let provider = LabPointProvider::new();
        let lab = provider.from_int(WHITE);
        assert!((lab[0] - 100.0).abs() < 0.1);
        assert!(lab[1].abs() < 0.1);
        assert!(lab[2].abs() < 0.1);
    }

    #[test]
    fn test_from_int_black() {
        let provider = LabPointProvider::new();
        let lab = provider.from_int(BLACK);
        assert!(lab[0].abs() < 0.1);
        assert!(lab[1].abs() < 0.1);
        assert!(lab[2].abs() < 0.1);
    }

    #[test]
    fn test_to_int_white() {
        let provider = LabPointProvider::new();
        let argb = provider.to_int([100.0, 0.0, 0.0]);
        assert_eq!(argb, WHITE);
    }

    #[test]
    fn test_to_int_black() {
        let provider = LabPointProvider::new();
        let argb = provider.to_int([0.0, 0.0, 0.0]);
        assert_eq!(argb, BLACK);
    }

    #[test]
    fn test_roundtrip_red() {
        let provider = LabPointProvider::new();
        let lab = provider.from_int(RED);
        let back = provider.to_int(lab);
        assert_eq!(back, RED);
    }

    #[test]
    fn test_roundtrip_green() {
        let provider = LabPointProvider::new();
        let lab = provider.from_int(GREEN);
        let back = provider.to_int(lab);
        assert_eq!(back, GREEN);
    }

    #[test]
    fn test_roundtrip_blue() {
        let provider = LabPointProvider::new();
        let lab = provider.from_int(BLUE);
        let back = provider.to_int(lab);
        assert_eq!(back, BLUE);
    }

    #[test]
    fn test_distance_same_color() {
        let provider = LabPointProvider::new();
        let lab = provider.from_int(RED);
        let dist = provider.distance(lab, lab);
        assert!(dist.abs() < 1e-10);
    }

    #[test]
    fn test_distance_different_colors() {
        let provider = LabPointProvider::new();
        let lab_white = provider.from_int(WHITE);
        let lab_black = provider.from_int(BLACK);
        let dist = provider.distance(lab_white, lab_black);
        // White to black should have significant distance (100^2 = 10000)
        assert!(dist > 9000.0);
    }

    #[test]
    fn test_distance_symmetric() {
        let provider = LabPointProvider::new();
        let lab_red = provider.from_int(RED);
        let lab_blue = provider.from_int(BLUE);
        let dist1 = provider.distance(lab_red, lab_blue);
        let dist2 = provider.distance(lab_blue, lab_red);
        assert!((dist1 - dist2).abs() < 1e-10);
    }
}

// <FILE>crates/mcu-quantize/src/lab_point_provider.rs</FILE> - <DESC>LAB color space point provider for quantization</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
