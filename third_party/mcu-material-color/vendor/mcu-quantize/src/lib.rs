// <FILE>crates/mcu-quantize/src/lib.rs</FILE> - <DESC>Image color quantization</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Color quantization algorithms for image analysis</WCTX>
// <CLOG>Implement full quantization module with Wu, WsMeans, and Celebi algorithms</CLOG>

//! # MCU Quantize
//!
//! Image color quantization algorithms for extracting dominant colors from images.
//!
//! This crate provides several quantization algorithms:
//!
//! - [`QuantizerMap`]: Simple color counting - creates a histogram of colors
//! - [`QuantizerWu`]: Wu's color quantization - divides RGB cube by variance
//! - [`QuantizerWsmeans`]: Weighted squared-means K-Means clustering
//! - [`QuantizerCelebi`]: **Recommended** - combines Wu + WsMeans for best results
//!
//! ## Quick Start
//!
//! For most use cases, use [`QuantizerCelebi`]:
//!
//! ```
//! use mcu_quantize::QuantizerCelebi;
//!
//! // Image pixels as ARGB u32 values
//! let pixels = vec![0xFFFF0000, 0xFFFF0000, 0xFF00FF00, 0xFF0000FF];
//!
//! // Quantize to at most 128 colors
//! let result = QuantizerCelebi::quantize(&pixels, 128);
//!
//! // Result is a HashMap<ARGB color, pixel count>
//! for (color, count) in &result {
//!     println!("Color {:08X} appears {} times", color, count);
//! }
//! ```
//!
//! ## Algorithm Details
//!
//! ### QuantizerCelebi
//!
//! The recommended quantizer. Uses Wu's algorithm to find initial cluster
//! centroids, then refines them using weighted K-Means. This produces
//! high-quality results with good performance.
//!
//! Based on M. Emre Celebi's 2011 paper "Improving the Performance of
//! K-Means for Color Quantization" (<https://arxiv.org/abs/1101.0395>).
//!
//! ### QuantizerWu
//!
//! Xiaolin Wu's color quantization algorithm from Graphic Gems II (1991).
//! Recursively subdivides the RGB color cube based on variance. Fast and
//! produces good initial cluster seeds.
//!
//! ### QuantizerWsmeans
//!
//! Weighted squared-means K-Means variant with optimizations including:
//! - Pixel deduplication for efficiency
//! - Triangle inequality to reduce distance comparisons
//!
//! ### QuantizerMap
//!
//! Simple color counting. Creates a histogram mapping each unique color
//! to its occurrence count. Useful as a preprocessing step or for simple
//! analysis.

mod lab_point_provider;
mod point_provider;
mod quantizer_celebi;
mod quantizer_map;
mod quantizer_wsmeans;
mod quantizer_wu;

pub use lab_point_provider::LabPointProvider;
pub use point_provider::PointProvider;
pub use quantizer_celebi::QuantizerCelebi;
pub use quantizer_map::QuantizerMap;
pub use quantizer_wsmeans::QuantizerWsmeans;
pub use quantizer_wu::QuantizerWu;

// <FILE>crates/mcu-quantize/src/lib.rs</FILE> - <DESC>Image color quantization</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
