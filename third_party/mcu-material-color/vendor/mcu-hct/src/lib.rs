// <FILE>crates/mcu-hct/src/lib.rs</FILE> - <DESC>HCT color space implementation</DESC>
// <VERS>VERSION: 1.0.0</VERS>
// <WCTX>Core HCT color space for Material Color Utilities</WCTX>
// <CLOG>Initial module structure</CLOG>

//! # MCU HCT
//!
//! HCT (Hue, Chroma, Tone) color space implementation based on CAM16.
//!
//! HCT combines:
//! - Hue and Chroma from CAM16 color appearance model
//! - Tone (L*) from L*a*b* for perceptual luminance
//!
//! This provides a perceptually uniform color space that accurately
//! predicts how colors appear under different viewing conditions.

mod cam16;
mod hct;
mod hct_solver;
mod viewing_conditions;

pub use cam16::Cam16;
pub use hct::Hct;
pub use hct_solver::HctSolver;
pub use viewing_conditions::ViewingConditions;

// <FILE>crates/mcu-hct/src/lib.rs</FILE> - <DESC>HCT color space implementation</DESC>
// <VERS>END OF VERSION: 1.0.0</VERS>
