// base: geometry, paths, easing, shell expansion, SVG path generation
pub mod dim;
pub mod file_path;
pub mod math;
pub mod os;
pub mod svg;

// wallpaper feature: pixel ops (image, libblur, resvg) and RGBA parsing
#[cfg(feature = "wallpaper")]
pub mod color;
#[cfg(feature = "wallpaper")]
pub mod image;
