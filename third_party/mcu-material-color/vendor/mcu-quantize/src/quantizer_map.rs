// <FILE>crates/mcu-quantize/src/quantizer_map.rs</FILE> - <DESC>Map-based color quantizer</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Implement map-based color quantizer for counting pixel colors</WCTX>
// <CLOG>Implement quantize function to count opaque pixel colors</CLOG>

//! Map-based color quantizer.
//!
//! Quantizes an image into a map, with keys of ARGB colors, and values of
//! the number of times that color appears in the image. This is the simplest
//! form of quantization - it just counts colors.

use std::collections::HashMap;

use mcu_utils::alpha_from_argb;

/// Quantizes an image into a map of ARGB colors to their occurrence counts.
///
/// This is a simple color counting quantizer that creates a histogram of
/// colors in an image. Transparent pixels (alpha < 255) are ignored.
pub struct QuantizerMap;

impl QuantizerMap {
    /// Quantizes the given pixels into a color histogram.
    ///
    /// # Arguments
    /// * `pixels` - Colors in ARGB format
    ///
    /// # Returns
    /// A HashMap with keys of ARGB colors, and values of the number of times
    /// the color appears in the image. Transparent pixels are excluded.
    pub fn quantize(pixels: &[u32]) -> HashMap<u32, u32> {
        let mut count_by_color = HashMap::new();

        for &pixel in pixels {
            let alpha = alpha_from_argb(pixel);
            if alpha < 255 {
                continue;
            }
            *count_by_color.entry(pixel).or_insert(0) += 1;
        }

        count_by_color
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: u32 = 0xFFFF0000;
    const GREEN: u32 = 0xFF00FF00;
    const BLUE: u32 = 0xFF0000FF;
    const TRANSPARENT: u32 = 0x00FF0000;
    const SEMI_TRANSPARENT: u32 = 0x80FF0000;

    #[test]
    fn test_quantize_empty() {
        let result = QuantizerMap::quantize(&[]);
        assert!(result.is_empty());
    }

    #[test]
    fn test_quantize_single_color() {
        let result = QuantizerMap::quantize(&[RED]);
        assert_eq!(result.len(), 1);
        assert_eq!(result.get(&RED), Some(&1));
    }

    #[test]
    fn test_quantize_multiple_same_color() {
        let result = QuantizerMap::quantize(&[RED, RED, RED, RED, RED]);
        assert_eq!(result.len(), 1);
        assert_eq!(result.get(&RED), Some(&5));
    }

    #[test]
    fn test_quantize_multiple_colors() {
        let result = QuantizerMap::quantize(&[RED, RED, GREEN, GREEN, GREEN, BLUE]);
        assert_eq!(result.len(), 3);
        assert_eq!(result.get(&RED), Some(&2));
        assert_eq!(result.get(&GREEN), Some(&3));
        assert_eq!(result.get(&BLUE), Some(&1));
    }

    #[test]
    fn test_quantize_ignores_transparent() {
        let result = QuantizerMap::quantize(&[TRANSPARENT]);
        assert!(result.is_empty());
    }

    #[test]
    fn test_quantize_ignores_semi_transparent() {
        let result = QuantizerMap::quantize(&[SEMI_TRANSPARENT]);
        assert!(result.is_empty());
    }

    #[test]
    fn test_quantize_mixed_transparency() {
        let result = QuantizerMap::quantize(&[RED, TRANSPARENT, GREEN, SEMI_TRANSPARENT, BLUE]);
        assert_eq!(result.len(), 3);
        assert_eq!(result.get(&RED), Some(&1));
        assert_eq!(result.get(&GREEN), Some(&1));
        assert_eq!(result.get(&BLUE), Some(&1));
    }
}

// <FILE>crates/mcu-quantize/src/quantizer_map.rs</FILE> - <DESC>Map-based color quantizer</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
