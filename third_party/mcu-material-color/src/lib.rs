// <FILE>src/lib.rs</FILE> - <DESC>Facade crate re-exporting all MCU modules</DESC>
// <VERS>VERSION: 1.2.0</VERS>
// <WCTX>Clean up dead code after ColorSpecDelegateImpl2021 implementation</WCTX>
// <CLOG>Remove PlaceholderColorSpec re-export (dead code)</CLOG>

//! # Material Color Utilities
//!
//! Rust port of Google's Material Color Utilities library for generating
//! dynamic color schemes based on Material Design 3.
//!
//! ## Quick Start
//!
//! ```rust
//! use mcu_material_color::prelude::*;
//!
//! // Create a scheme from a seed color
//! let seed_color = 0xFF6750A4; // Purple
//! let hct = Hct::from_int(seed_color);
//! let scheme = SchemeTonalSpot::new(hct, false, 0.0);
//!
//! // Access the underlying DynamicScheme through Deref
//! assert!(!scheme.is_dark);
//! let _primary = &scheme.primary_palette;
//! ```
//!
//! ## Modules
//!
//! - [`hct`] - HCT color space (Hue, Chroma, Tone) based on CAM16
//! - [`palettes`] - Tonal and core color palette generation
//! - [`scheme`] - Pre-built color scheme variants
//! - [`dynamiccolor`] - Dynamic color system with runtime resolution
//! - [`blend`] - Color blending in HCT and CAM16-UCS spaces
//! - [`contrast`] - WCAG accessibility contrast calculations
//! - [`quantize`] - Image color quantization algorithms
//! - [`score`] - Color ranking for theme suitability
//! - [`dislike`] - Fixing unfavorable colors
//! - [`temperature`] - Color temperature calculations
//!
//! ## Prelude
//!
//! For most use cases, import the [`prelude`] module:
//!
//! ```rust
//! use mcu_material_color::prelude::*;
//! ```
//!
//! This provides commonly used types without polluting your namespace.

// Re-export all internal crates as modules
pub use mcu_blend as blend;
pub use mcu_contrast as contrast;
pub use mcu_dislike as dislike;
pub use mcu_dynamiccolor as dynamiccolor;
pub use mcu_hct as hct;
pub use mcu_palettes as palettes;
pub use mcu_quantize as quantize;
pub use mcu_scheme as scheme;
pub use mcu_score as score;
pub use mcu_temperature as temperature;
pub use mcu_utils as utils;

// ============================================================================
// Convenience re-exports for commonly used types
// ============================================================================

// HCT color space types
pub use hct::{Cam16, Hct, ViewingConditions};

// Palette types
pub use palettes::{CorePalette, CorePaletteColors, TonalPalette};

// Dynamic color system types
pub use dynamiccolor::{
    ColorSpecDelegate, ColorSpecDelegateImpl2021, ColorSpecDelegateImpl2025, ContrastCurve,
    DeltaConstraint, DynamicColor, DynamicScheme, DynamicSchemeOptions, MaterialDynamicColors,
    Platform, SpecVersion, ToneDeltaPair, TonePolarity, Variant,
};

// Scheme variants
pub use scheme::{
    SchemeContent, SchemeExpressive, SchemeFidelity, SchemeFruitSalad, SchemeMonochrome,
    SchemeNeutral, SchemeRainbow, SchemeTonalSpot, SchemeVibrant,
};

// Blending
pub use blend::Blend;

// Contrast
pub use contrast::Contrast;

// Quantization
pub use quantize::{QuantizerCelebi, QuantizerMap, QuantizerWsmeans, QuantizerWu};

// Scoring
pub use score::{Score, ScoreOptions};

// ============================================================================
// Prelude module for common imports
// ============================================================================

/// Prelude module providing commonly used types.
///
/// Import with:
/// ```rust
/// use mcu_material_color::prelude::*;
/// ```
///
/// This includes:
/// - HCT color representation
/// - All scheme variants
/// - Dynamic color system core types
/// - Palette types
/// - Blending, contrast, quantization, and scoring utilities
pub mod prelude {
    // HCT - the fundamental color type
    pub use crate::Cam16;
    pub use crate::Hct;
    pub use crate::ViewingConditions;

    // Palettes
    pub use crate::CorePalette;
    pub use crate::TonalPalette;

    // Dynamic color core types
    pub use crate::ContrastCurve;
    pub use crate::DynamicColor;
    pub use crate::DynamicScheme;
    pub use crate::DynamicSchemeOptions;
    pub use crate::MaterialDynamicColors;
    pub use crate::Platform;
    pub use crate::SpecVersion;
    pub use crate::Variant;

    // All scheme variants
    pub use crate::SchemeContent;
    pub use crate::SchemeExpressive;
    pub use crate::SchemeFidelity;
    pub use crate::SchemeFruitSalad;
    pub use crate::SchemeMonochrome;
    pub use crate::SchemeNeutral;
    pub use crate::SchemeRainbow;
    pub use crate::SchemeTonalSpot;
    pub use crate::SchemeVibrant;

    // Utility types
    pub use crate::Blend;
    pub use crate::Contrast;
    pub use crate::QuantizerCelebi;
    pub use crate::Score;
    pub use crate::ScoreOptions;
}

// <FILE>src/lib.rs</FILE> - <DESC>Facade crate re-exporting all MCU modules</DESC>
// <VERS>END OF VERSION: 1.2.0</VERS>
