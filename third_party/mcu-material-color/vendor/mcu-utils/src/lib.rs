// <FILE>crates/mcu-utils/src/lib.rs</FILE> - <DESC>Math, color, and string utilities module</DESC>
// <VERS>VERSION: 1.0.0</VERS>
// <WCTX>Foundation utilities for Material Color Utilities</WCTX>
// <CLOG>Initial module structure</CLOG>

//! # MCU Utils
//!
//! Foundation utilities for Material Color Utilities including:
//! - Mathematical operations (lerp, clamp, degree sanitization)
//! - Color space conversions (ARGB, XYZ, Lab, L*)
//! - String utilities (hex conversion)

pub mod color;
pub mod math;
pub mod string;

pub use color::*;
pub use math::*;
pub use string::*;

// <FILE>crates/mcu-utils/src/lib.rs</FILE> - <DESC>Math, color, and string utilities module</DESC>
// <VERS>END OF VERSION: 1.0.0</VERS>
