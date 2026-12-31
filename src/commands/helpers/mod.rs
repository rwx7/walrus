mod data;
pub use data::*;

// Shared parser kept for airo/air consumers; currently exercised only via tests
#[cfg(feature = "wallpaper")]
#[allow(dead_code)]
mod region;
#[cfg(feature = "wallpaper")]
#[allow(unused_imports)]
pub use region::*;

// region/pixel analysis: only built with the wallpaper feature (pulls image + imagequant)
#[cfg(feature = "wallpaper")]
mod analyze;
#[cfg(feature = "wallpaper")]
pub use analyze::*;

#[cfg(feature = "wallpaper")]
mod areas;
#[cfg(feature = "wallpaper")]
pub use areas::*;

#[cfg(feature = "wallpaper")]
mod glcm;

#[cfg(feature = "wallpaper")]
mod contrast;
#[cfg(feature = "wallpaper")]
pub use contrast::*;

#[cfg(feature = "wallpaper")]
mod preview;
#[cfg(feature = "wallpaper")]
pub use preview::*;
