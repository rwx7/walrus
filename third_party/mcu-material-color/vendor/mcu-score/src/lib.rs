// <FILE>crates/mcu-score/src/lib.rs</FILE> - <DESC>Color scoring for theme suitability</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Ranking colors for theme generation</WCTX>
// <CLOG>Export Score and ScoreOptions from fully implemented module</CLOG>

//! # MCU Score
//!
//! Color scoring algorithm for ranking colors by theme suitability.
//!
//! Given a large set of colors (typically from image quantization), this module
//! ranks colors based on suitability for use in a UI theme. It considers:
//!
//! - **Chroma** (colorfulness) - prefers vibrant colors over muted ones
//! - **Population** (frequency in source image) - prefers common colors
//! - **Hue diversity** - ensures selected colors are visually distinct
//!
//! # Example
//!
//! ```
//! use std::collections::HashMap;
//! use mcu_score::{Score, ScoreOptions};
//!
//! // Create a color population map (ARGB -> count)
//! let mut colors = HashMap::new();
//! colors.insert(0xFFFF0000, 100); // Red
//! colors.insert(0xFF00FF00, 50);  // Green
//! colors.insert(0xFF0000FF, 75);  // Blue
//!
//! // Get top 4 colors (default)
//! let ranked = Score::score(&colors);
//!
//! // Or customize options
//! let options = ScoreOptions::default()
//!     .with_desired(2)
//!     .with_filter(true);
//! let ranked = Score::score_options(&colors, options);
//! ```

mod score;

pub use score::{Score, ScoreOptions};

// <FILE>crates/mcu-score/src/lib.rs</FILE> - <DESC>Color scoring for theme suitability</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
