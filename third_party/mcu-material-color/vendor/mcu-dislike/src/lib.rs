// <FILE>crates/mcu-dislike/src/lib.rs</FILE> - <DESC>Dislike analyzer for problematic colors</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Detection and correction of universally disliked colors</WCTX>
// <CLOG>Complete implementation with DislikeAnalyzer methods</CLOG>

//! # MCU Dislike
//!
//! Detection and correction of universally disliked colors.
//!
//! Color science studies indicate that certain dark yellow-green colors are
//! consistently rated as unpleasant, correlated with biological waste and
//! rotting food (Palmer and Schloss, 2010).
//!
//! This module provides:
//! - [`DislikeAnalyzer::is_disliked`] - Check if a color falls in the disliked range
//! - [`DislikeAnalyzer::fix_if_disliked`] - Lighten disliked colors to make them acceptable
//!
//! # Example
//!
//! ```
//! use mcu_hct::Hct;
//! use mcu_dislike::DislikeAnalyzer;
//!
//! let color = Hct::from(100.0, 50.0, 40.0); // Dark yellow-green
//! if DislikeAnalyzer::is_disliked(&color) {
//!     let fixed = DislikeAnalyzer::fix_if_disliked(&color);
//!     // fixed has tone 70, making it acceptable
//! }
//! ```

mod dislike_analyzer;

pub use dislike_analyzer::DislikeAnalyzer;

// <FILE>crates/mcu-dislike/src/lib.rs</FILE> - <DESC>Dislike analyzer for problematic colors</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
