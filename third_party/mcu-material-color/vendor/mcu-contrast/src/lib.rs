// <FILE>crates/mcu-contrast/src/lib.rs</FILE> - <DESC>Contrast calculations for accessibility</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Accessibility contrast calculations for Material Color Utilities</WCTX>
// <CLOG>Implement contrast module with ratio_of_tones, ratio_of_ys, lighter, darker, lighter_clamped, darker_clamped</CLOG>

//! # MCU Contrast
//!
//! Color contrast calculations for WCAG accessibility compliance.
//!
//! Provides functions to:
//! - Calculate contrast ratios between colors
//! - Find lighter/darker tones that meet contrast requirements
//! - Support accessibility levels (AA, AAA)

mod contrast;

pub use contrast::Contrast;

// <FILE>crates/mcu-contrast/src/lib.rs</FILE> - <DESC>Contrast calculations for accessibility</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
