// <FILE>crates/mcu-palettes/src/lib.rs</FILE> - <DESC>Tonal and core color palettes</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Color palette generation for Material Color Utilities</WCTX>
// <CLOG>Complete TonalPalette and CorePalette implementation</CLOG>

//! # MCU Palettes
//!
//! Color palette generation for Material Design 3.
//!
//! This crate provides two main types for generating color palettes:
//!
//! ## TonalPalette
//!
//! A palette of colors varying only in tone (lightness) while maintaining
//! consistent hue and chroma. This is the building block for color schemes.
//!
//! ```
//! use mcu_palettes::TonalPalette;
//!
//! // Create from a seed color
//! let palette = TonalPalette::from_int(0xFF6200EE);
//!
//! // Get colors at different tones
//! let light = palette.tone(90);  // Light variant
//! let medium = palette.tone(40); // Medium variant
//! let dark = palette.tone(10);   // Dark variant
//! ```
//!
//! ## CorePalette
//!
//! A set of tonal palettes for a complete Material Design color scheme:
//! - Primary (a1)
//! - Secondary (a2)
//! - Tertiary (a3)
//! - Neutral (n1)
//! - Neutral Variant (n2)
//! - Error
//!
//! ```
//! use mcu_palettes::CorePalette;
//!
//! // Create from a seed color
//! let palette = CorePalette::of(0xFF6200EE);
//!
//! // Access individual palettes
//! let primary_40 = palette.a1.tone(40);
//! let secondary_80 = palette.a2.tone(80);
//! let neutral_90 = palette.n1.tone(90);
//! ```

mod core_palette;
mod tonal_palette;

pub use core_palette::{CorePalette, CorePaletteColors};
pub use tonal_palette::TonalPalette;

// <FILE>crates/mcu-palettes/src/lib.rs</FILE> - <DESC>Tonal and core color palettes</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
