// <FILE>crates/mcu-quantize/src/quantizer_celebi.rs</FILE> - <DESC>Celebi color quantization algorithm</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Implement Celebi quantizer combining Wu and WsMeans for high-quality results</WCTX>
// <CLOG>Full implementation of combined Wu + WsMeans quantization</CLOG>

//! Celebi color quantization algorithm.
//!
//! An image quantizer that improves on the quality of a standard K-Means
//! algorithm by setting the K-Means initial state to the output of a Wu
//! quantizer, instead of random centroids. Improves on speed by several
//! optimizations, as implemented in Wsmeans, or Weighted Square Means, K-Means
//! with those optimizations.
//!
//! This algorithm was designed by M. Emre Celebi, and was found in their 2011
//! paper, Improving the Performance of K-Means for Color Quantization.
//! <https://arxiv.org/abs/1101.0395>

use std::collections::HashMap;

use crate::{QuantizerWsmeans, QuantizerWu};

/// Celebi's color quantization algorithm implementation.
///
/// Combines Wu quantization for initial cluster seeds with WsMeans K-Means
/// for refined color clustering. This produces high-quality quantization
/// results suitable for extracting dominant colors from images.
pub struct QuantizerCelebi;

impl QuantizerCelebi {
    /// Quantizes the given pixels into a color palette.
    ///
    /// # Arguments
    /// * `pixels` - Colors in ARGB format
    /// * `max_colors` - The number of colors to divide the image into. A lower
    ///   number of colors may be returned.
    ///
    /// # Returns
    /// A HashMap with keys of colors in ARGB format, and values of the number
    /// of pixels in the original image that correspond to the color in the
    /// quantized image.
    ///
    /// # Example
    /// ```
    /// use mcu_quantize::QuantizerCelebi;
    ///
    /// let pixels = vec![0xFFFF0000, 0xFFFF0000, 0xFF00FF00]; // 2 red, 1 green
    /// let result = QuantizerCelebi::quantize(&pixels, 128);
    ///
    /// assert_eq!(result.len(), 2);
    /// assert_eq!(result.get(&0xFFFF0000), Some(&2));
    /// assert_eq!(result.get(&0xFF00FF00), Some(&1));
    /// ```
    pub fn quantize(pixels: &[u32], max_colors: usize) -> HashMap<u32, u32> {
        let mut wu = QuantizerWu::new();
        let wu_result = wu.quantize(pixels, max_colors);
        QuantizerWsmeans::quantize(pixels, &wu_result, max_colors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: u32 = 0xFFFF0000;
    const GREEN: u32 = 0xFF00FF00;
    const BLUE: u32 = 0xFF0000FF;

    #[test]
    fn test_quantize_1r() {
        let answer = QuantizerCelebi::quantize(&[RED], 128);
        assert_eq!(answer.len(), 1);
        assert_eq!(answer.get(&RED), Some(&1));
    }

    #[test]
    fn test_quantize_1g() {
        let answer = QuantizerCelebi::quantize(&[GREEN], 128);
        assert_eq!(answer.len(), 1);
        assert_eq!(answer.get(&GREEN), Some(&1));
    }

    #[test]
    fn test_quantize_1b() {
        let answer = QuantizerCelebi::quantize(&[BLUE], 128);
        assert_eq!(answer.len(), 1);
        assert_eq!(answer.get(&BLUE), Some(&1));
    }

    #[test]
    fn test_quantize_5b() {
        let answer = QuantizerCelebi::quantize(&[BLUE, BLUE, BLUE, BLUE, BLUE], 128);
        assert_eq!(answer.len(), 1);
        assert_eq!(answer.get(&BLUE), Some(&5));
    }

    #[test]
    fn test_quantize_2r_3g() {
        let answer = QuantizerCelebi::quantize(&[RED, RED, GREEN, GREEN, GREEN], 128);
        assert_eq!(answer.len(), 2);
        assert_eq!(answer.get(&RED), Some(&2));
        assert_eq!(answer.get(&GREEN), Some(&3));
    }

    #[test]
    fn test_quantize_1r_1g_1b() {
        let answer = QuantizerCelebi::quantize(&[RED, GREEN, BLUE], 128);
        assert_eq!(answer.len(), 3);
        assert_eq!(answer.get(&RED), Some(&1));
        assert_eq!(answer.get(&GREEN), Some(&1));
        assert_eq!(answer.get(&BLUE), Some(&1));
    }

    #[test]
    fn test_quantize_empty() {
        let answer = QuantizerCelebi::quantize(&[], 128);
        assert!(answer.is_empty());
    }

    #[test]
    fn test_quantize_respects_max_colors() {
        // With many different colors, should respect max_colors limit
        let pixels: Vec<u32> = (0..1000)
            .map(|i| 0xFF000000 | ((i % 256) << 16) | (((i / 256) % 256) << 8) | (i % 128))
            .collect();
        let answer = QuantizerCelebi::quantize(&pixels, 16);
        assert!(answer.len() <= 16);
    }

    #[test]
    fn test_quantize_large_input() {
        // Test with a larger image (simulated)
        let mut pixels = Vec::with_capacity(10000);
        pixels.extend(std::iter::repeat_n(RED, 5000));
        pixels.extend(std::iter::repeat_n(GREEN, 3000));
        pixels.extend(std::iter::repeat_n(BLUE, 2000));

        let answer = QuantizerCelebi::quantize(&pixels, 128);
        assert_eq!(answer.len(), 3);

        // Check that counts are preserved
        let total: u32 = answer.values().sum();
        assert_eq!(total, 10000);
    }
}

// <FILE>crates/mcu-quantize/src/quantizer_celebi.rs</FILE> - <DESC>Celebi color quantization algorithm</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
