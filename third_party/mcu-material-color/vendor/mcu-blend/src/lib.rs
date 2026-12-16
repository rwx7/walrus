// <FILE>crates/mcu-blend/src/lib.rs</FILE> - <DESC>Color blending functions</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Color blending for Material Color Utilities</WCTX>
// <CLOG>Export blend module with Blend struct and convenience functions</CLOG>

//! # MCU Blend
//!
//! Color blending functions in HCT and CAM16-UCS color spaces.
//!
//! This crate provides three main blending operations:
//!
//! - [`Blend::harmonize`] - Shift a color's hue towards another color (max 7.5 degrees)
//! - [`Blend::hct_hue`] - Blend hue while preserving chroma and tone
//! - [`Blend::cam16_ucs`] - Full blend in perceptually uniform CAM16-UCS space
//!
//! ## Example
//!
//! ```rust
//! use mcu_blend::Blend;
//!
//! let red = 0xFFFF0000u32;
//! let blue = 0xFF0000FFu32;
//!
//! // Harmonize red towards blue (subtle hue shift)
//! let harmonized = Blend::harmonize(red, blue);
//!
//! // Blend hue only, keeping red's chroma and tone
//! let hue_blended = Blend::hct_hue(red, blue, 0.5);
//!
//! // Full blend in CAM16-UCS space
//! let ucs_blended = Blend::cam16_ucs(red, blue, 0.5);
//! ```
//!
//! ## Use Cases
//!
//! - **harmonize**: Make accent colors feel more cohesive with your theme color
//! - **hct_hue**: Create color variations while maintaining consistent lightness
//! - **cam16_ucs**: Create smooth color gradients that look natural

mod blend;

pub use blend::Blend;

/// Convenience function: Harmonize a design color towards a source color.
///
/// This is equivalent to calling [`Blend::harmonize`].
#[inline]
pub fn harmonize(design_color: u32, source_color: u32) -> u32 {
    Blend::harmonize(design_color, source_color)
}

/// Convenience function: Blend hue while preserving chroma and tone.
///
/// This is equivalent to calling [`Blend::hct_hue`].
#[inline]
pub fn hct_hue(from: u32, to: u32, amount: f64) -> u32 {
    Blend::hct_hue(from, to, amount)
}

/// Convenience function: Blend in CAM16-UCS space.
///
/// This is equivalent to calling [`Blend::cam16_ucs`].
#[inline]
pub fn cam16_ucs(from: u32, to: u32, amount: f64) -> u32 {
    Blend::cam16_ucs(from, to, amount)
}

// <FILE>crates/mcu-blend/src/lib.rs</FILE> - <DESC>Color blending functions</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
