// <FILE>crates/mcu-quantize/src/point_provider.rs</FILE> - <DESC>Trait for color quantization point providers</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Implement point provider trait for color space conversions in quantization</WCTX>
// <CLOG>Add full trait definition with conversion and distance methods</CLOG>

//! Point provider trait for color quantization algorithms.
//!
//! Provides conversions needed for K-Means quantization. Converting input
//! colors to points in a color space, and converting points back to colors.

/// An interface to allow use of different color spaces by quantizers.
///
/// Point providers convert colors to points in a given color space,
/// and back to colors. They also provide a distance function for
/// comparing points.
pub trait PointProvider {
    /// Convert a color represented in ARGB to a point in the color space.
    ///
    /// # Arguments
    /// * `argb` - Color in ARGB format
    ///
    /// # Returns
    /// A 3-element array representing the point in the color space.
    #[allow(clippy::wrong_self_convention)]
    fn from_int(&self, argb: u32) -> [f64; 3];

    /// Convert a point in the color space to ARGB.
    ///
    /// # Arguments
    /// * `point` - A 3-element array representing the point
    ///
    /// # Returns
    /// Color in ARGB format
    fn to_int(&self, point: [f64; 3]) -> u32;

    /// Calculate the distance between two points.
    ///
    /// # Arguments
    /// * `from` - First point
    /// * `to` - Second point
    ///
    /// # Returns
    /// Distance between the points (squared distance is acceptable for comparison)
    fn distance(&self, from: [f64; 3], to: [f64; 3]) -> f64;
}

// <FILE>crates/mcu-quantize/src/point_provider.rs</FILE> - <DESC>Trait for color quantization point providers</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
