// base commands: always built
pub mod helpers;
pub mod merge;
pub mod print;
pub mod render;

// wallpaper feature: wallpaper compositing, pixel analysis, theme generators
#[cfg(feature = "wallpaper")]
pub mod airify;
#[cfg(feature = "wallpaper")]
pub mod gen_material;
#[cfg(feature = "wallpaper")]
pub mod quantize;
