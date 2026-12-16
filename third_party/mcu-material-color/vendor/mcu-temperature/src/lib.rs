// <FILE>crates/mcu-temperature/src/lib.rs</FILE> - <DESC>Color temperature calculations</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Temperature-based color relationships</WCTX>
// <CLOG>Export full TemperatureCache implementation</CLOG>

//! # MCU Temperature
//!
//! Color temperature calculations for finding related colors.
//!
//! This crate provides the [`TemperatureCache`] type for color temperature analysis,
//! which enables finding:
//!
//! - Complementary colors (opposite temperature)
//! - Analogous colors (equidistant in temperature)
//! - Warmest and coldest colors for a given chroma/tone
//! - Relative temperature values
//!
//! # Example
//!
//! ```
//! use mcu_hct::Hct;
//! use mcu_temperature::TemperatureCache;
//!
//! // Create a temperature cache for an orange color
//! let orange = Hct::from(30.0, 80.0, 60.0);
//! let mut cache = TemperatureCache::new(orange);
//!
//! // Find the complementary color (opposite in temperature)
//! let complement = cache.complement();
//!
//! // Find 5 analogous colors on a 12-division wheel
//! let analogous = cache.analogous(5, 12);
//!
//! // Get warmest and coldest colors
//! let warmest = cache.warmest();
//! let coldest = cache.coldest();
//! ```

mod temperature_cache;

pub use temperature_cache::TemperatureCache;

// <FILE>crates/mcu-temperature/src/lib.rs</FILE> - <DESC>Color temperature calculations</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
