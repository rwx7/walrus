use csscolorparser::Color as CssColor;
use image::Rgba;
use palette::Srgba;
use std::str::FromStr;

// Rgba<u8> is 255-based, while Srgba is 0.0-1.0 based, so we need to convert between them.

/// Convert a CSS color string to an Rgba<u8> color.
/// Supports hex, rgb(), rgba(), hsl(), hsla(), and named colors.
/// Returns None if the string is not a valid color.
pub fn str_to_rgba(s: &str) -> Option<Rgba<u8>> {
    let css = CssColor::from_str(s).ok()?;
    Some(Rgba([
        (css.r * 255.0) as u8,
        (css.g * 255.0) as u8,
        (css.b * 255.0) as u8,
        (css.a * 255.0) as u8,
    ]))
}

// BUG: csscolorparser's fields are already 0.0-1.0 (see str_to_rgba, which multiplies
// them by 255), so dividing them by 255 again makes every channel and the alpha ~255x
// too small — airo's bevel alphas (commands/airo.rs:541) are effectively near zero.
// Not fixed here: this branch is a structural cleanup, and fixing it changes the
// wallpaper output airo produces.
/// Convert a CSS color string to an Srgba color.
/// Supports hex, rgb(), rgba(), hsl(), hsla(), and named colors.
/// Returns None if the string is not a valid color.
#[allow(dead_code)]
pub fn str_to_srgba(s: &str) -> Option<Srgba> {
    let css = CssColor::from_str(s).ok()?;
    Some(Srgba::new(
        css.r / 255.0,
        css.g / 255.0,
        css.b / 255.0,
        css.a / 255.0,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn str_to_rgba_parses_hex_and_named_colors() {
        assert_eq!(str_to_rgba("#112233").unwrap().0, [0x11, 0x22, 0x33, 255]);
        assert_eq!(str_to_rgba("navy").unwrap().0, [0, 0, 128, 255]);
        assert!(str_to_rgba("notacolor").is_none());
    }
}
