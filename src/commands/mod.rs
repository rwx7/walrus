// base commands: always built
pub mod helpers;
pub mod merge;
pub mod print;
pub mod render;

// wallpaper feature: wallpaper compositing, pixel analysis, theme generators
#[cfg(feature = "wallpaper")]
pub mod airo;
#[cfg(feature = "wallpaper")]
pub mod air;
#[cfg(feature = "wallpaper")]
pub mod avg_color;
#[cfg(feature = "wallpaper")]
pub mod gen_apple;
#[cfg(feature = "wallpaper")]
pub mod gen_kitty;
#[cfg(feature = "wallpaper")]
pub mod gen_material;
#[cfg(feature = "wallpaper")]
pub mod metasize;
#[cfg(feature = "wallpaper")]
pub mod quantize;

// dotfiles feature: dotfiles file ordering
#[cfg(feature = "dotfiles")]
pub mod prioritize;
