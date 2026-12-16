// base: color math used by the c_ template filters and print
pub mod hct;

// wallpaper feature: kitty theme model (gen-kitty)
#[cfg(feature = "wallpaper")]
pub mod kitty;
