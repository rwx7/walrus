// base-only build: items used solely by wallpaper-gated commands (airo: from_rgba;
// gen_apple: black, white, mix, darken, lighten and the adjust_tone they call), so a
// default build would report them dead. Verified by dropping this attribute and
// running `cargo build --no-default-features`.

#![cfg_attr(not(feature = "wallpaper"), allow(dead_code))]
use csscolorparser::Color as CssColor;
use std::str::FromStr;

use mcu_material_color::hct::Hct;
use palette::color_difference::Wcag21RelativeContrast;
use palette::{Clamp, FromColor, LinSrgb, Srgb, Srgba};

pub fn parse_color(s: &str) -> Option<Hct> {
    let css = CssColor::from_str(s).ok()?;
    Some(Hct::from_int(
        (((css.a * 255.0).round() as u32) << 24)
            | (((css.r * 255.0).round() as u32) << 16)
            | (((css.g * 255.0).round() as u32) << 8)
            | ((css.b * 255.0).round() as u32),
    ))
}

pub fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Hct {
    Hct::from_int(((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
}

pub fn to_rgba(hct: Hct) -> (u8, u8, u8, u8) {
    let argb = hct.to_int();
    let a = ((argb >> 24) & 0xFF) as u8;
    let r = ((argb >> 16) & 0xFF) as u8;
    let g = ((argb >> 8) & 0xFF) as u8;
    let b = (argb & 0xFF) as u8;
    (r, g, b, a)
}

/// Converts a color to HCT space, sets its tone, and converts back to Oklcha.
/// # Arguments
/// * `hct` - The input HCT color.
/// * `tone` - The desired tone value (0.0 to 100.0).
/// # Returns
/// * `Hct` - The resulting HCT color with the specified tone.
pub fn set_tone(hct: Hct, tone: f64) -> Hct {
    // Set the tone
    let mut hct = hct;
    hct.set_tone(tone);
    hct
}

/// Sets the alpha channel of an HCT color and returns a new HCT color with the updated alpha.
/// # Arguments
/// * `hct` - The input HCT color.
/// * `alpha` - The desired alpha value (0.0 to 1.0).
/// # Returns
/// * `Hct` - The resulting HCT color with the specified alpha.
pub fn set_alpha(hct: Hct, alpha: f32) -> Hct {
    // Convert Hct to ARGB u32, set alpha byte, convert back
    let mut argb = hct.to_int();
    let alpha_byte = (alpha * 255.0).round() as u32;
    argb = (argb & 0x00FFFFFF) | (alpha_byte << 24); // Preserve RGB, set alpha
    Hct::from_int(argb)
}

/// Gets the alpha channel of an HCT color as a float between 0.0 and 1.0.
/// # Arguments
/// * `hct` - The input HCT color.
/// # Returns
/// * `f32` - The alpha value (0.0 to 1.0).
pub fn get_alpha(hct: Hct) -> f32 {
    let argb = hct.to_int();
    let alpha_byte = (argb >> 24) & 0xFF;
    alpha_byte as f32 / 255.0
}

/// Sets alpha the way Go's homebase `colSetAlpha` does: the byte is
/// `uint8(alpha * 255)`, which truncates (0.9 -> 0xE5) unlike `set_alpha`
/// which rounds (0.9 -> 0xE6).
pub fn set_alpha_trunc(hct: Hct, alpha: f64) -> Hct {
    let byte = (alpha * 255.0) as u32; // f64 `as` truncates, like Go's uint8()
    Hct::from_int((hct.to_int() & 0x00FF_FFFF) | (byte << 24))
}

// --- Port of cogentcore hct contrast-tone math (Go homebase colContrastColor) ---
// Source: cogentcore.org/core/colors/cam/hct/contrast.go + cam/cie/lab.go (f32).

fn lab_compress(t: f32) -> f32 {
    let e = (216.0_f64 / 24389.0_f64) as f32;
    if t > e {
        return t.powf(1.0 / 3.0);
    }
    let kappa = (24389.0_f64 / 27.0_f64) as f32;
    (kappa * t + 16.0) / 116.0
}

fn lab_uncompress(ft: f32) -> f32 {
    let e = (216.0_f64 / 24389.0_f64) as f32;
    let ft3 = ft * ft * ft;
    if ft3 > e {
        return ft3;
    }
    let kappa = (24389.0_f64 / 27.0_f64) as f32;
    (116.0 * ft - 16.0) / kappa
}

fn l_to_y(l: f32) -> f32 {
    100.0 * lab_uncompress((l + 16.0) / 116.0)
}

fn y_to_l(y: f32) -> f32 {
    lab_compress(y / 100.0) * 116.0 - 16.0
}

fn contrast_ratio_of_ys(a: f32, b: f32) -> f32 {
    let (lighter, darker) = if a > b { (a, b) } else { (b, a) };
    (lighter + 5.0) / (darker + 5.0)
}

fn tone_contrast_ratio(a: f32, b: f32) -> f32 {
    let a = a.clamp(0.0, 100.0);
    let b = b.clamp(0.0, 100.0);
    contrast_ratio_of_ys(l_to_y(a), l_to_y(b))
}

fn contrast_tone_lighter_try(tone: f32, ratio: f32) -> Option<f32> {
    if !(0.0..=100.0).contains(&tone) {
        return None;
    }
    let dark_y = l_to_y(tone);
    let light_y = ratio * (dark_y + 5.0) - 5.0;
    let real = contrast_ratio_of_ys(light_y, dark_y);
    if real < ratio && (real - ratio).abs() > 0.04 {
        return None;
    }
    let ret = y_to_l(light_y);
    if !(0.0..=100.0).contains(&ret) {
        return None;
    }
    Some(ret)
}

fn contrast_tone_darker_try(tone: f32, ratio: f32) -> Option<f32> {
    if !(0.0..=100.0).contains(&tone) {
        return None;
    }
    let light_y = l_to_y(tone);
    let dark_y = (light_y + 5.0) / ratio - 5.0;
    let real = contrast_ratio_of_ys(light_y, dark_y);
    if real < ratio && (real - ratio).abs() > 0.04 {
        return None;
    }
    let ret = y_to_l(dark_y);
    if !(0.0..=100.0).contains(&ret) {
        return None;
    }
    Some(ret)
}

fn contrast_tone(tone: f32, ratio: f32) -> f32 {
    // tone > 50 tries darker first, otherwise lighter first
    let t = if tone > 50.0 {
        contrast_tone_darker_try(tone, ratio).or_else(|| contrast_tone_lighter_try(tone, ratio))
    } else {
        contrast_tone_lighter_try(tone, ratio).or_else(|| contrast_tone_darker_try(tone, ratio))
    };
    if let Some(t) = t {
        return t;
    }
    // ratio not achievable: pick the direction with the higher achievable contrast
    if tone_contrast_ratio(tone, 0.0) > tone_contrast_ratio(tone, 100.0) {
        0.0
    } else {
        100.0
    }
}

/// Port of cogentcore `hct.ContrastColor` (Go homebase's `colContrastColor`):
/// keeps hue/chroma and moves the tone so the result has at least `ratio`
/// contrast against the input color itself. Unlike `contrast_color_readable`
/// it never changes chroma or hue; the result is always opaque.
pub fn contrast_tone_color(c: Hct, ratio: f64) -> Hct {
    let tone = contrast_tone(c.tone() as f32, ratio as f32);
    let mut r = c;
    r.set_tone(tone as f64);
    Hct::from_int(r.to_int() | 0xFF00_0000)
}

const WCAG_LUMA_THRESHOLD: f32 = 0.179;

/// Determines if an HCT color is dark based on its relative luminance.
/// Uses WCAG relative luminance calculation for perceptual accuracy.
/// # Arguments
/// * `hct` - The input HCT color.
/// # Returns
/// * `bool` - True if the color is dark, false otherwise.
pub fn is_dark(hct: Hct) -> bool {
    // Convert to linear RGB and calculate relative luminance
    let srgba = hct.into_srgba();
    let lin_srgb = LinSrgb::from_color(srgba).clamp();
    let luminance = lin_srgb.relative_luminance();
    luminance.luma < WCAG_LUMA_THRESHOLD
}

/// Computes a new color in HCT color space by adjusting the tone of fg_color to contrast with bg_color, and meets the contrast ratio.
/// Uses bisection method for efficient O(log n) convergence.
///
/// **Note:** This function only adjusts tone while preserving hue and chroma. For more visually
/// pleasing results (e.g., reducing saturation for readability), use `contrast_color_readable()`.
///
/// # Arguments
/// * `bg` - The background HCT color.
/// * `fg` - The foreground HCT color.
/// * `contrast_ratio` - The exact contrast ratio to achieve.
/// # Returns
/// * `Hct` - The adjusted foreground HCT color that has the specified contrast ratio.
pub fn contrast_color(bg: Hct, fg: Hct, contrast_ratio: f32) -> Hct {
    let mut fg = fg;

    // Determine which direction increases contrast by testing extremes
    let contrast_at_0 = {
        let mut test_fg = fg;
        test_fg.set_tone(0.0);
        wcag_contrast(bg, test_fg)
    };

    let contrast_at_100 = {
        let mut test_fg = fg;
        test_fg.set_tone(100.0);
        wcag_contrast(bg, test_fg)
    };

    // Determine search direction: which extreme gives higher contrast?
    let search_darker = contrast_at_0 > contrast_at_100;

    // Bisection method: binary search for the tone that gives target contrast
    let mut low = 0.0;
    let mut high = 100.0;
    let mut best_tone = (low + high) / 2.0;
    let mut best_diff = f32::INFINITY;
    let tolerance = 0.01; // Target precision for tone

    while high - low > tolerance {
        let mid = (low + high) / 2.0;
        fg.set_tone(mid);
        let current_contrast = wcag_contrast(bg, fg);
        let diff = (current_contrast - contrast_ratio).abs();

        // Track the best tone found so far
        if diff < best_diff {
            best_diff = diff;
            best_tone = mid;
        }

        if diff < 0.001 {
            // Close enough, exit early
            fg.set_tone(mid);
            return fg;
        }

        // Adjust search bounds based on direction
        if search_darker {
            // Darker (tone 0) gives higher contrast
            if current_contrast < contrast_ratio {
                high = mid; // Need more contrast, search darker
            } else {
                low = mid; // Need less contrast, search lighter
            }
        } else {
            // Lighter (tone 100) gives higher contrast
            if current_contrast < contrast_ratio {
                low = mid; // Need more contrast, search lighter
            } else {
                high = mid; // Need less contrast, search darker
            }
        }
    }

    // Set to the best tone found
    fg.set_tone(best_tone);
    fg
}

/// Computes a visually pleasing contrasting color by adjusting tone and optionally reducing chroma.
/// This produces more readable text colors than `contrast_color()` alone.
///
/// **Enhanced features:**
/// - Reduces chroma for highly saturated colors (improves readability)
/// - Prefers mid-tones over extreme blacks/whites when possible
/// - For yellow/bright colors, shifts toward warmer tones (browns/oranges)
/// - Falls back to standard contrast if readable version can't meet requirements
///
/// **Example:** Yellow background (#FFFF00) produces brownish text instead of dark yellow.
///
/// # Arguments
/// * `bg` - The background HCT color.
/// * `fg` - The foreground HCT color (hue preference).
/// * `contrast_ratio` - The minimum contrast ratio to achieve.
/// * `max_chroma` - Optional maximum chroma for text (default: 48.0). Lower = less saturated.
/// # Returns
/// * `Hct` - A visually pleasing contrasting color.
#[allow(dead_code)]
pub fn contrast_color_readable(
    bg: Hct,
    fg: Hct,
    contrast_ratio: f32,
    max_chroma: Option<f64>,
) -> Hct {
    let max_chroma = max_chroma.unwrap_or(48.0);

    // Step 1: Reduce chroma if too saturated for readability
    let mut adjusted_fg = fg;
    if adjusted_fg.chroma() > max_chroma {
        adjusted_fg.set_chroma(max_chroma);
    }

    // Step 2: For very bright/saturated backgrounds, apply special adjustments
    let bg_tone = bg.tone();
    let bg_chroma = bg.chroma();

    if bg_chroma > 80.0 && bg_tone > 70.0 {
        // Very bright saturated background (like yellow) - use low chroma text
        let readable_chroma = (max_chroma * 0.5).min(28.0);
        adjusted_fg.set_chroma(readable_chroma);

        // For yellow/lime hues (60-120°), shift toward warm browns (30-60°)
        let fg_hue = adjusted_fg.hue();
        if (60.0..=120.0).contains(&fg_hue) {
            // Shift toward orange/brown range
            let warm_hue = 40.0;
            adjusted_fg.set_hue(warm_hue);
        }
    } else if bg_chroma > 60.0 || !(20.0..=80.0).contains(&bg_tone) {
        // Moderately saturated or very light/dark background
        let readable_chroma = (max_chroma * 0.65).min(36.0);
        adjusted_fg.set_chroma(readable_chroma);
    }

    // Step 3: Try to find tone that meets contrast ratio with adjusted chroma
    let result = contrast_color(bg, adjusted_fg, contrast_ratio);

    // Step 4: Verify we actually achieved the target contrast
    // If not, fall back to standard contrast_color with original parameters
    let achieved_contrast = wcag_contrast(bg, result);
    if achieved_contrast < contrast_ratio - 0.1 {
        // Fallback: use original foreground without chroma/hue adjustments
        contrast_color(bg, fg, contrast_ratio)
    } else {
        result
    }
}

/// Given a background HCT color, picks black or white by lightness, then adjusts that tone
/// until `contrast_ratio` is met, so the result can be an off-black or off-white.
/// # Arguments
/// * `bg` - The background HCT color.
/// * `contrast_ratio` - The minimum contrast ratio to achieve.
/// # Returns
/// * `Hct` - The text color meeting `contrast_ratio` against the background.
pub fn contrast_text(bg: Hct, contrast_ratio: f32) -> Hct {
    let fg = if is_dark(bg) {
        Hct::from_int(0xFFFFFFFF) // White in ARGB
    } else {
        Hct::from_int(0xFF000000) // Black in ARGB
    };

    contrast_color(bg, fg, contrast_ratio)
}

/// Returns black or white based on which has better contrast with the given HCT color.
/// Uses WCAG contrast ratios to determine the most readable text color.
/// # Arguments
/// * `hct` - The HCT color (typically a background color).
/// # Returns
/// * `Hct` - Black (0xFF000000) or white (0xFFFFFFFF) based on contrast.
pub fn hc_text(hct: Hct) -> Hct {
    let black = Hct::from_int(0xFF000000);
    let white = Hct::from_int(0xFFFFFFFF);

    let black_contrast = wcag_contrast(hct, black);
    let white_contrast = wcag_contrast(hct, white);

    if black_contrast >= white_contrast {
        black
    } else {
        white
    }
}

#[allow(dead_code)]
pub fn black() -> Hct {
    Hct::from_int(0xFF000000)
}

#[allow(dead_code)]
pub fn white() -> Hct {
    Hct::from_int(0xFFFFFFFF)
}

/// Mixes two HCT colors by linearly interpolating their components.
///
/// **Note:** Linear interpolation can produce perceptually uneven gradients, especially when
/// mixing saturated colors. For smoother, more perceptually uniform color transitions,
/// consider using `mix_perceptual()` instead.
///
/// # Arguments
/// * `hct1` - The first HCT color.
/// * `hct2` - The second HCT color.
/// * `percent` - The interpolation factor (0.0 = fully hct1, 1.0 = fully hct2).
/// # Returns
/// * `Hct` - The interpolated HCT color.
#[allow(dead_code)]
pub fn mix(hct1: Hct, hct2: Hct, percent: f32) -> Hct {
    let percent = percent.clamp(0.0, 1.0);
    let inv_percent = 1.0 - percent;

    // Interpolate hue (handle wrap-around)
    let hue1 = hct1.hue();
    let hue2 = hct2.hue();
    let mut delta_hue = hue2 - hue1;
    if delta_hue > 180.0 {
        delta_hue -= 360.0;
    } else if delta_hue < -180.0 {
        delta_hue += 360.0;
    }
    let hue = hue1 + delta_hue * percent as f64;
    let hue = if hue < 0.0 {
        hue + 360.0
    } else if hue >= 360.0 {
        hue - 360.0
    } else {
        hue
    };

    // Interpolate chroma and tone
    let chroma = hct1.chroma() * inv_percent as f64 + hct2.chroma() * percent as f64;
    let tone = hct1.tone() * inv_percent as f64 + hct2.tone() * percent as f64;

    // Interpolate alpha
    let alpha1 = get_alpha(hct1);
    let alpha2 = get_alpha(hct2);
    let alpha = alpha1 * inv_percent + alpha2 * percent;

    // Create new Hct with interpolated values
    let mixed = Hct::from(hue, chroma, tone);
    set_alpha(mixed, alpha)
}

/// Mixes two HCT colors with perceptually smoother interpolation.
///
/// This function produces more visually pleasing gradients than linear `mix()` by:
/// - Using bezier-like easing for chroma to avoid muddy mid-tones
/// - Maintaining color vibrancy through the gradient
/// - Producing more uniform perceptual steps
///
/// **Use cases:**
/// - UI gradients and color ramps
/// - Color palette generation
/// - Smooth transitions between theme colors
///
/// # Arguments
/// * `hct1` - The first HCT color.
/// * `hct2` - The second HCT color.
/// * `percent` - The interpolation factor (0.0 = fully hct1, 1.0 = fully hct2).
/// # Returns
/// * `Hct` - The perceptually interpolated HCT color.
#[allow(dead_code)]
pub fn mix_perceptual(hct1: Hct, hct2: Hct, percent: f32) -> Hct {
    let t = percent.clamp(0.0, 1.0) as f64;
    let inv_t = 1.0 - t;

    // Interpolate hue (shortest path)
    let hue1 = hct1.hue();
    let hue2 = hct2.hue();
    let mut delta_hue = hue2 - hue1;
    if delta_hue > 180.0 {
        delta_hue -= 360.0;
    } else if delta_hue < -180.0 {
        delta_hue += 360.0;
    }
    let hue = hue1 + delta_hue * t;
    let hue = if hue < 0.0 {
        hue + 360.0
    } else if hue >= 360.0 {
        hue - 360.0
    } else {
        hue
    };

    // Chroma interpolation with bezier easing to maintain vibrancy
    // This prevents the gradient from becoming too desaturated in the middle
    let chroma1 = hct1.chroma();
    let chroma2 = hct2.chroma();
    let min_chroma = chroma1.min(chroma2);
    let max_chroma = chroma1.max(chroma2);

    // Use a gentle ease-in-out curve to keep chroma up in the middle
    let chroma_t = if (chroma1 - chroma2).abs() > 10.0 {
        // Significant chroma difference: use easing to maintain saturation
        let ease_t = t * t * (3.0 - 2.0 * t); // smoothstep
        let mid_boost = (1.0 - (2.0 * t - 1.0).abs()) * 0.15; // boost middle slightly
        let boosted_min = min_chroma + (max_chroma - min_chroma) * mid_boost;
        chroma1 * (1.0 - ease_t) + chroma2 * ease_t + boosted_min * mid_boost
    } else {
        // Similar chroma: simple linear interpolation
        chroma1 * inv_t + chroma2 * t
    };

    // Tone interpolation (linear is fine for tone)
    let tone = hct1.tone() * inv_t + hct2.tone() * t;

    // Alpha interpolation
    let alpha1 = get_alpha(hct1);
    let alpha2 = get_alpha(hct2);
    let alpha = alpha1 * (1.0 - t as f32) + alpha2 * t as f32;

    let mixed = Hct::from(hue, chroma_t, tone);
    set_alpha(mixed, alpha)
}

/// Formats an HCT color using a pattern string with component placeholders.
/// # Arguments
/// * `hct` - The input HCT color.
/// * `pattern` - A format pattern with placeholders like `${r}`, `${g}`, `${b}`, `${a}`, `${h}`, `${c}`, `${t}`.
///   - `${r}` - Red component (0-255)
///   - `${g}` - Green component (0-255)
///   - `${b}` - Blue component (0-255)
///   - `${a}` - Alpha component (0-255)
///   - `${h}` - Hue component (0.0-360.0)
///   - `${c}` - Chroma component (0.0+)
///   - `${t}` - Tone component (0.0-100.0)
/// # Returns
/// * `String` - The formatted string with placeholders replaced.
/// # Example
/// ```
/// use mcu_material_color::Hct;
/// use walrus::color::hct::format;
/// let hct = Hct::from_int(0xFF4285F4);
/// assert_eq!(format(hct, "rgb(${r}, ${g}, ${b})"), "rgb(66, 133, 244)");
/// ```
pub fn format(hct: Hct, pattern: &str) -> String {
    let argb = hct.to_int();
    let r = ((argb >> 16) & 0xFF) as u8;
    let g = ((argb >> 8) & 0xFF) as u8;
    let b = (argb & 0xFF) as u8;
    let a = ((argb >> 24) & 0xFF) as u8;
    let hue = hct.hue();
    let chroma = hct.chroma();
    let tone = hct.tone();

    pattern
        .replace("${r}", &r.to_string())
        .replace("${g}", &g.to_string())
        .replace("${b}", &b.to_string())
        .replace("${a}", &a.to_string())
        .replace("${h}", &format!("{:.2}", hue))
        .replace("${c}", &format!("{:.2}", chroma))
        .replace("${t}", &format!("{:.2}", tone))
}

// Trait for Hct to convert to Srgba
pub trait IntoSrgba {
    fn into_srgba(self) -> Srgba;
}

impl IntoSrgba for Hct {
    fn into_srgba(self) -> Srgba {
        let argb_u32 = self.to_int();
        let a = ((argb_u32 >> 24) & 0xFF) as f32 / 255.0;
        let r = ((argb_u32 >> 16) & 0xFF) as f32 / 255.0;
        let g = ((argb_u32 >> 8) & 0xFF) as f32 / 255.0;
        let b = (argb_u32 & 0xFF) as f32 / 255.0;
        Srgba::new(r, g, b, a)
    }
}

/// Computes the WCAG relative contrast ratio between two HCT colors.
/// Uses the official WCAG formula: (L1 + 0.05) / (L2 + 0.05)
/// where L1 and L2 are relative luminance values calculated from linear RGB.
/// # Arguments
/// * `hct1` - The first HCT color.
/// * `hct2` - The second HCT color.
/// # Returns
/// * `f64` - The contrast ratio (typically between 1.0 and 21.0).
///   - 1.0 = no contrast (same color)
///   - 4.5 = WCAG AA standard for normal text
///   - 7.0 = WCAG AAA standard for normal text
///   - 21.0 = maximum contrast (black vs white)
pub fn wcag_contrast(hct1: Hct, hct2: Hct) -> f32 {
    let srgba1 = hct1.into_srgba();
    let srgba2 = hct2.into_srgba();

    let rgba1 = Srgb::new(srgba1.red, srgba1.green, srgba1.blue);
    let rgba2 = Srgb::new(srgba2.red, srgba2.green, srgba2.blue);

    rgba1.relative_contrast(rgba2)
}

/// Adjust tone by amount (positive to lighten, negative to darken)
///
/// **Note:** Linear tone adjustments may not be perceptually uniform across the tone range.
/// Darkening a bright color by 10 may look like a bigger change than darkening a dark color by 10.
/// For more perceptually uniform adjustments, consider the relative nature of your color.
///
/// # Arguments
/// * `hct` - The input HCT color.
/// * `amount` - The amount to adjust (-100 to +100).
/// # Returns
/// * `Hct` - The adjusted HCT color.
#[allow(dead_code)]
pub fn adjust_tone(hct: Hct, amount: f32) -> Hct {
    let new_tone = (hct.tone() + amount as f64).clamp(0.0, 100.0);
    set_tone(hct, new_tone)
}

/// Darkens an HCT color by the specified tone amount.
///
/// **Note:** This applies a linear tone adjustment, so a small amount on a very dark
/// color may be barely perceptible.
///
/// # Arguments
/// * `hct` - The input HCT color.
/// * `amount` - The amount to darken (positive value).
/// # Returns
/// * `Hct` - The darkened HCT color.
#[allow(dead_code)]
pub fn darken(hct: Hct, amount: f32) -> Hct {
    adjust_tone(hct, -amount)
}

/// Lightens an HCT color by the specified tone amount.
///
/// **Note:** This applies a linear tone adjustment, so a small amount on a very light
/// color may be barely perceptible.
///
/// # Arguments
/// * `hct` - The input HCT color.
/// * `amount` - The amount to lighten (positive value).
/// # Returns
/// * `Hct` - The lightened HCT color.
#[allow(dead_code)]
pub fn lighten(hct: Hct, amount: f32) -> Hct {
    adjust_tone(hct, amount)
}

/// Squared Euclidean distance in HCT space
pub fn euclidean_dist(a: Hct, b: Hct) -> f64 {
    let dt = a.tone() - b.tone();
    let dc = a.chroma() - b.chroma();
    let dh = {
        let h1 = a.hue();
        let h2 = b.hue();
        let mut delta = h2 - h1;
        if delta > 180.0 {
            delta -= 360.0;
        } else if delta < -180.0 {
            delta += 360.0;
        }
        delta
    };
    dt * dt + dc * dc + dh * dh
}

/// Return the color from `candidates` nearest to `source` using Euclidean distance in HCT space.
pub fn nearest(source: Hct, candidates: &[Hct]) -> Option<Hct> {
    if candidates.is_empty() {
        return None;
    }

    let mut best: Option<Hct> = None;
    let mut best_d: f64 = 0.0;

    for &cand in candidates {
        let d = euclidean_dist(source, cand);

        if best.is_none() || d < best_d {
            best = Some(cand);
            best_d = d;
        }
    }

    best
}

/// How the alpha byte is handled when formatting hex.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AlphaMode {
    /// Omit alpha when the color is opaque (a == 255).
    Auto,
    /// Never emit alpha.
    Drop,
    /// Always emit alpha.
    Force,
}

/// The one hex formatter behind hex_string/hex6/hexa and their raw_* twins.
///
/// # Arguments
/// * `hct` - The input HCT color.
/// * `hash` - Emit a `#` prefix when true.
/// * `mode` - What to do with the alpha byte.
pub fn hex_impl(hct: Hct, hash: bool, mode: AlphaMode) -> String {
    let (r, g, b, a) = to_rgba(hct);
    let with_alpha = match mode {
        AlphaMode::Auto => a != 255,
        AlphaMode::Drop => false,
        AlphaMode::Force => true,
    };
    let prefix = if hash { "#" } else { "" };
    if with_alpha {
        format!("{prefix}{r:02X}{g:02X}{b:02X}{a:02X}")
    } else {
        format!("{prefix}{r:02X}{g:02X}{b:02X}")
    }
}

/// Returns HCT color as a hex string with # prefix, including alpha if not opaque (e.g., "#FF5733" or "#FF5733FF")
/// # Arguments
/// * `hct` - The input HCT color.
/// # Returns
/// * `String` - The hex color string with # prefix (RGB or RGBA).
pub fn hex_string(hct: Hct) -> String {
    hex_impl(hct, true, AlphaMode::Auto)
}

/// Returns HCT color as a hex string without prefix, including alpha if not opaque (e.g., "FF5733" or "FF5733FF")
/// # Arguments
/// * `hct` - The input HCT color.
/// # Returns
/// * `String` - The hex color string without prefix (RGB or RGBA).
pub fn raw_hex_string(hct: Hct) -> String {
    hex_impl(hct, false, AlphaMode::Auto)
}

/// Returns HCT color as a hex string with # prefix (e.g., "#FF5733")
/// # Arguments
/// * `hct` - The input HCT color.
/// # Returns
/// * `String` - The hex color string with # prefix (RGB only, no alpha).
pub fn hex6(hct: Hct) -> String {
    hex_impl(hct, true, AlphaMode::Drop)
}

/// Returns HCT color as a hex string with # prefix including alpha (e.g., "#FF5733FF")
/// # Arguments
/// * `hct` - The input HCT color.
/// # Returns
/// * `String` - The hex color string with # prefix (RGBA including alpha).
pub fn hexa(hct: Hct) -> String {
    hex_impl(hct, true, AlphaMode::Force)
}

/// Returns HCT color as a plain hex string without # prefix (e.g., "FF5733")
/// # Arguments
/// * `hct` - The input HCT color.
/// # Returns
/// * `String` - The plain hex color string (RGB only, no alpha).
pub fn raw_hex6(hct: Hct) -> String {
    hex_impl(hct, false, AlphaMode::Drop)
}

/// Returns HCT color as a plain hex string without # prefix including alpha (e.g., "FF5733FF")
/// # Arguments
/// * `hct` - The input HCT color.
/// # Returns
/// * `String` - The plain hex color string (RGBA including alpha).
pub fn raw_hexa(hct: Hct) -> String {
    hex_impl(hct, false, AlphaMode::Force)
}

/// css-like rgba integer string `rgba(r, g, b, a)` where a is 0.0-1.0
pub fn rgba(hct: Hct) -> String {
    let argb = hct.to_int();
    let r = ((argb >> 16) & 0xFF) as u8;
    let g = ((argb >> 8) & 0xFF) as u8;
    let b = (argb & 0xFF) as u8;
    let a = ((argb >> 24) & 0xFF) as f32 / 255.0;
    format!("rgba({}, {}, {}, {:.2})", r, g, b, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_color() {
        let hct = parse_color("#FF0000").expect("Failed to parse red");
        assert!(hct.hue() > 0.0);
        let hct = parse_color("rgb(0, 255, 0)").expect("Failed to parse green");
        assert!(hct.hue() > 0.0);
    }

    #[test]
    fn test_parse_color_invalid() {
        assert!(parse_color("invalid").is_none());
    }

    #[test]
    fn test_set_tone() {
        let hct = Hct::from_int(0xFF4285F4);
        let darker = set_tone(hct, 30.0);
        assert!((darker.tone() - 30.0).abs() < 0.1);
    }

    #[test]
    fn test_set_alpha() {
        let hct = Hct::from_int(0xFF4285F4);
        let transparent = set_alpha(hct, 0.5);
        let alpha = get_alpha(transparent);
        assert!((alpha - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_get_alpha() {
        let hct = Hct::from_int(0x804285F4); // 128 alpha
        let alpha = get_alpha(hct);
        assert!((alpha - 128.0 / 255.0).abs() < 0.01);
    }

    #[test]
    fn test_is_dark() {
        let dark = Hct::from_int(0xFF000000);
        assert!(is_dark(dark));
        let light = Hct::from_int(0xFFFFFFFF);
        assert!(!is_dark(light));
    }

    #[test]
    fn test_contrast_color_white_bg_gray_fg() {
        let bg = Hct::from_int(0xFFFFFFFF); // White
        let fg = Hct::from_int(0xFF808080); // Gray
        let adjusted = contrast_color(bg, fg, 4.5);
        assert!(adjusted.tone() < fg.tone()); // Should be darker
    }

    #[test]
    fn test_contrast_color_black_bg_gray_fg() {
        let bg = Hct::from_int(0xFF000000); // Black
        let fg = Hct::from_int(0xFF808080); // Gray
        let target_ratio = 4.5;
        let adjusted = contrast_color(bg, fg, target_ratio);

        // Should find a tone that gives exactly the target contrast ratio
        let final_contrast = wcag_contrast(bg, adjusted);
        assert!(
            (final_contrast - target_ratio).abs() < 0.02,
            "Contrast {} should be close to target {}",
            final_contrast,
            target_ratio
        );
    }

    #[test]
    fn test_contrast_color_mid_bg_mid_fg() {
        let bg = Hct::from_int(0xFF7F7F7F); // Mid gray
        let fg = Hct::from_int(0xFF808080); // Slightly lighter gray
        let target_ratio = 4.5;
        let adjusted = contrast_color(bg, fg, target_ratio);

        // Should find a tone that gives exactly the target contrast ratio
        let final_contrast = wcag_contrast(bg, adjusted);
        assert!(
            (final_contrast - target_ratio).abs() < 0.02,
            "Contrast {} should be close to target {}",
            final_contrast,
            target_ratio
        );

        // The tone should have changed significantly from the original
        // since two nearly identical grays have very low contrast
        let tone_change = (adjusted.tone() - fg.tone()).abs();
        assert!(
            tone_change > 10.0,
            "Tone should change significantly: {}",
            tone_change
        );
    }

    #[test]
    fn test_mix() {
        let hct1 = Hct::from_int(0xFFFF0000); // Red
        let hct2 = Hct::from_int(0xFF0000FF); // Blue
        let mixed = mix(hct1, hct2, 0.5);
        // Mixed should be between the two in some properties
        assert!(mixed.hue() > 0.0 && mixed.hue() < 360.0);
    }

    #[test]
    fn test_component_extraction() {
        let hct = Hct::from_int(0xFF4285F4);
        let hue = hct.hue();
        let chroma = hct.chroma();
        let tone = hct.tone();

        assert!((0.0..=360.0).contains(&hue));
        assert!(chroma >= 0.0);
        assert!((0.0..=100.0).contains(&tone));
    }

    #[test]
    fn test_rgb_extraction() {
        let hct = Hct::from_int(0xFF4285F4);
        let argb = hct.to_int();
        let red = ((argb >> 16) & 0xFF) as u8;
        let green = ((argb >> 8) & 0xFF) as u8;
        let blue = (argb & 0xFF) as u8;
        let alpha = ((argb >> 24) & 0xFF) as u8;

        assert_eq!(red, 0x42);
        assert_eq!(green, 0x85);
        assert_eq!(blue, 0xF4);
        assert_eq!(alpha, 0xFF);
    }

    #[test]
    fn test_format() {
        let hct = Hct::from_int(0xFF4285F4);
        let formatted = format(hct, "rgb(${r}, ${g}, ${b})");
        assert!(formatted.contains("66"));
        assert!(formatted.contains("133"));
        assert!(formatted.contains("244"));
    }

    #[test]
    fn test_format_hct_components() {
        let hct = Hct::from_int(0xFF4285F4);
        let formatted = format(hct, "h=${h} c=${c} t=${t}");
        assert!(formatted.contains("h="));
        assert!(formatted.contains("c="));
        assert!(formatted.contains("t="));
    }

    #[test]
    fn test_into_srgba_trait() {
        let hct = Hct::from_int(0xFF7F7F7F); // Gray
        let srgba = hct.into_srgba();
        assert!(srgba.red > 0.4 && srgba.red < 0.6);
        assert!(srgba.green > 0.4 && srgba.green < 0.6);
        assert!(srgba.blue > 0.4 && srgba.blue < 0.6);
        assert!(srgba.alpha > 0.99);
    }

    #[test]
    fn test_roundtrip_hct_to_rgba_to_hct() {
        let original = Hct::from_int(0xFF4285F4);
        let argb_orig = original.to_int();
        let r = ((argb_orig >> 16) & 0xFF) as u8;
        let g = ((argb_orig >> 8) & 0xFF) as u8;
        let b = (argb_orig & 0xFF) as u8;
        let a = ((argb_orig >> 24) & 0xFF) as u8;
        let argb = ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
        let reconstructed = Hct::from_int(argb);

        // Tone should be very close
        assert!((original.tone() - reconstructed.tone()).abs() < 1.0);
    }

    #[test]
    fn test_wcag_contrast_black_white() {
        let black = Hct::from_int(0xFF000000);
        let white = Hct::from_int(0xFFFFFFFF);
        let contrast = wcag_contrast(black, white);
        // Black vs white should be exactly 21:1
        assert!((contrast - 21.0).abs() < 0.1);
    }

    #[test]
    fn test_wcag_contrast_same_color() {
        let color = Hct::from_int(0xFF4285F4);
        let contrast = wcag_contrast(color, color);
        // Same color should have contrast ratio of 1.0
        assert!((contrast - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_wcag_contrast_white_gray() {
        let white = Hct::from_int(0xFFFFFFFF);
        let gray = Hct::from_int(0xFF808080);
        let contrast = wcag_contrast(white, gray);
        // White vs medium gray should have contrast around 3.96:1
        // This meets WCAG A (3:1) but not AA (4.5:1)
        assert!(contrast > 3.0 && contrast < 4.5);
    }

    #[test]
    fn test_wcag_contrast_symmetry() {
        let color1 = Hct::from_int(0xFF4285F4); // Blue
        let color2 = Hct::from_int(0xFFFF0000); // Red
        let contrast1 = wcag_contrast(color1, color2);
        let contrast2 = wcag_contrast(color2, color1);
        // Contrast should be the same regardless of order
        assert!((contrast1 - contrast2).abs() < 0.001);
    }

    #[test]
    fn test_wcag_contrast_meets_aa_standard() {
        let bg = Hct::from_int(0xFFFFFFFF); // White background
        let fg = Hct::from_int(0xFF000000); // Black text
        let contrast = wcag_contrast(bg, fg);
        // Black text on white should easily meet AA standard
        assert!(contrast >= 4.5);
    }

    #[test]
    fn test_wcag_contrast_red_green() {
        let red = Hct::from_int(0xFFFF0000);
        let green = Hct::from_int(0xFF00FF00);
        let contrast = wcag_contrast(red, green);
        // Red vs green should have reasonable contrast
        assert!(contrast > 1.0 && contrast < 10.0);
    }

    #[test]
    fn test_wcag_contrast_dark_colors() {
        let dark_blue = Hct::from_int(0xFF000080);
        let dark_red = Hct::from_int(0xFF800000);
        let contrast = wcag_contrast(dark_blue, dark_red);
        // Dark colors should have low contrast
        assert!(contrast < 3.0);
    }

    #[test]
    fn test_wcag_contrast_light_colors() {
        let light_yellow = Hct::from_int(0xFFFFFF80);
        let light_cyan = Hct::from_int(0xFF80FFFF);
        let contrast = wcag_contrast(light_yellow, light_cyan);
        // Light colors should have low contrast
        assert!(contrast < 2.0);
    }

    #[test]
    fn test_wcag_contrast_blue_orange() {
        let blue = Hct::from_int(0xFF0000FF);
        let orange = Hct::from_int(0xFFFFA500);
        let contrast = wcag_contrast(blue, orange);
        // Blue vs orange should have good contrast
        assert!(contrast > 4.0);
    }

    #[test]
    fn test_wcag_contrast_gray_scale() {
        let light_gray = Hct::from_int(0xFFCCCCCC);
        let dark_gray = Hct::from_int(0xFF333333);
        let contrast = wcag_contrast(light_gray, dark_gray);
        // Light vs dark gray should meet AA standard
        assert!(contrast >= 4.5);
    }

    #[test]
    fn test_wcag_contrast_extreme_values() {
        // Test with colors that have very different luminance
        let very_dark = Hct::from_int(0xFF050505); // Very dark gray
        let very_light = Hct::from_int(0xFFFAFAFA); // Very light gray
        let contrast = wcag_contrast(very_dark, very_light);
        // Should be close to black vs white (21:1)
        assert!(contrast > 15.0);
    }

    #[test]
    fn test_bw_text_light_bg() {
        let white = Hct::from_int(0xFFFFFFFF);
        let result = hc_text(white);
        // White background should use black text
        assert_eq!(result.to_int(), 0xFF000000);
    }

    #[test]
    fn test_bw_text_dark_bg() {
        let black = Hct::from_int(0xFF000000);
        let result = hc_text(black);
        // Black background should use white text
        assert_eq!(result.to_int(), 0xFFFFFFFF);
    }

    #[test]
    fn test_bw_text_7c586e() {
        // Test with #7c586e (muted mauve)
        let color = Hct::from_int(0xFF7C586E);
        let result = hc_text(color);
        // This color is in the darker range, should prefer white text
        assert_eq!(result.to_int(), 0xFFFFFFFF);

        let result = contrast_text(color, 21.0);
        assert_eq!(result.to_int(), 0xFFFFFFFF);

        let result = contrast_color(color, color, 21.0);
        assert_eq!(result.to_int(), 0xFFFFFFFF);
    }

    #[test]
    fn test_bw_text_624d7a() {
        // Test with #624d7a (dark purple)
        let color = Hct::from_int(0xFF624D7A);
        let result = hc_text(color);
        // This color is in the darker range, should prefer white text
        assert_eq!(result.to_int(), 0xFFFFFFFF);
    }

    #[test]
    fn hex_impl_matrix_matches_all_public_hex_fns() {
        let opaque = parse_color("#4285F4").unwrap();
        let semi = parse_color("rgba(66,133,244,0.5)").unwrap();
        assert_eq!(hex_string(opaque), "#4285F4");
        assert_eq!(hex6(opaque), "#4285F4");
        assert_eq!(hexa(opaque), "#4285F4FF");
        assert_eq!(raw_hex_string(opaque), "4285F4");
        assert_eq!(raw_hex6(opaque), "4285F4");
        assert_eq!(raw_hexa(opaque), "4285F4FF");
        assert_eq!(hex_string(semi), "#4285F480");
        assert_eq!(hex6(semi), "#4285F4");
        assert_eq!(raw_hex_string(semi), "4285F480");
        // hex_impl is the single source of truth
        assert_eq!(hex_impl(semi, true, AlphaMode::Auto), "#4285F480");
        assert_eq!(hex_impl(semi, true, AlphaMode::Drop), "#4285F4");
        assert_eq!(hex_impl(opaque, false, AlphaMode::Force), "4285F4FF");
    }

    #[test]
    fn test_hex() {
        let hct = Hct::from_int(0xFF4285F4);
        assert_eq!(hex6(hct), "#4285F4");
    }

    #[test]
    fn test_hexa() {
        let hct = Hct::from_int(0xFF4285F4);
        assert_eq!(hexa(hct), "#4285F4FF");

        let hct_half_alpha = Hct::from_int(0x804285F4);
        assert_eq!(hexa(hct_half_alpha), "#4285F480");
    }

    #[test]
    fn test_plain_hex() {
        let hct = Hct::from_int(0xFF4285F4);
        assert_eq!(raw_hex6(hct), "4285F4");
    }

    #[test]
    fn test_plain_hexa() {
        let hct = Hct::from_int(0xFF4285F4);
        assert_eq!(raw_hexa(hct), "4285F4FF");

        let hct_half_alpha = Hct::from_int(0x804285F4);
        assert_eq!(raw_hexa(hct_half_alpha), "4285F480");
    }

    // Added test for rgba output formatting
    #[test]
    fn test_rgba() {
        let hct_opaque = Hct::from_int(0xFF4285F4);
        assert_eq!(rgba(hct_opaque), "rgba(66, 133, 244, 1.00)");

        let hct_half = Hct::from_int(0x804285F4);
        assert_eq!(rgba(hct_half), "rgba(66, 133, 244, 0.50)");
    }

    #[test]
    fn test_contrast_color_exact_ratio() {
        // Test that contrast_color finds the exact contrast ratio within tolerance
        // This is crucial for UI design where designers need precise contrast control

        // Use a background and foreground that will need adjustment
        let bg = Hct::from_int(0xFF808080); // Medium gray background
        let fg = Hct::from_int(0xFF707070); // Slightly darker gray foreground

        // Target an exact contrast ratio
        let target_ratio = 4.5;

        // Adjust to meet the exact contrast ratio
        let adjusted = contrast_color(bg, fg, target_ratio);
        let final_contrast = wcag_contrast(bg, adjusted);

        // Should be very close to the target ratio (within 0.01 tolerance)
        assert!(
            (final_contrast - target_ratio).abs() < 0.01,
            "Final contrast {} should be within 0.01 of target {}",
            final_contrast,
            target_ratio
        );

        // The tone should have changed from the original
        let tone_change = (adjusted.tone() - fg.tone()).abs();
        assert!(
            tone_change > 1.0,
            "Tone should have changed: {}",
            tone_change
        );
    }

    #[test]
    fn test_contrast_color_488a9b_4_5() {
        // User reported issue: c_contrast_color('#488A9B', 4.5) returns #81807F
        // but the actual contrast is less than 4.5
        let bg = Hct::from_int(0xFF488A9B);
        let result_color = Hct::from_int(0xFF81807F);

        let actual_contrast = wcag_contrast(bg, result_color);
        eprintln!("Background: #488A9B");
        eprintln!("Result color: #81807F");
        eprintln!("Actual contrast: {:.2}", actual_contrast);
        eprintln!("Expected: 4.5");

        // Test the contrast_color function
        let computed = contrast_color(bg, bg, 4.5);
        let computed_contrast = wcag_contrast(bg, computed);
        eprintln!("Computed contrast: {:.2}", computed_contrast);

        // The computed contrast should be at least 4.5
        assert!(
            computed_contrast >= 4.49,
            "Contrast {} should be >= 4.49",
            computed_contrast
        );
    }

    #[test]
    fn test_contrast_color_readable_yellow() {
        // Test that yellow background produces brownish text with readable variant
        let yellow_bg = parse_color("#FFFF00").unwrap(); // Bright yellow

        // Standard contrast_color keeps the yellow hue
        let standard = contrast_color(yellow_bg, yellow_bg, 4.5);
        eprintln!("\n=== Yellow Background Test ===");
        eprintln!("Background: {}", hex_string(yellow_bg));
        eprintln!("Standard contrast_color: {}", hex_string(standard));
        eprintln!(
            "  Hue: {:.1}, Chroma: {:.1}, Tone: {:.1}",
            standard.hue(),
            standard.chroma(),
            standard.tone()
        );
        eprintln!("  Contrast: {:.2}", wcag_contrast(yellow_bg, standard));

        // Readable variant should reduce saturation and shift hue
        let readable = contrast_color_readable(yellow_bg, yellow_bg, 4.5, None);
        eprintln!("Readable contrast_color: {}", hex_string(readable));
        eprintln!(
            "  Hue: {:.1}, Chroma: {:.1}, Tone: {:.1}",
            readable.hue(),
            readable.chroma(),
            readable.tone()
        );
        eprintln!("  Contrast: {:.2}", wcag_contrast(yellow_bg, readable));

        // Readable should always meet contrast (falls back if needed)
        assert!(wcag_contrast(yellow_bg, readable) >= 4.49);

        // If it didn't fall back, readable should have lower chroma
        if (readable.hue() - standard.hue()).abs() > 5.0
            || (readable.chroma() - standard.chroma()).abs() > 5.0
        {
            // We successfully applied readable adjustments
            eprintln!("✓ Successfully applied readable adjustments");
        } else {
            // Fell back to standard (acceptable fallback)
            eprintln!("✓ Fell back to standard (chroma reduction wasn't achievable)");
        }
    }

    #[test]
    fn test_contrast_color_readable_blue() {
        // Test that blue background works well
        let blue_bg = parse_color("#0000FF").unwrap();

        let standard = contrast_color(blue_bg, blue_bg, 4.5);
        let readable = contrast_color_readable(blue_bg, blue_bg, 4.5, None);

        eprintln!("\n=== Blue Background Test ===");
        eprintln!("Background: {}", hex_string(blue_bg));
        eprintln!(
            "Standard: {} (chroma: {:.1}, contrast: {:.2})",
            hex_string(standard),
            standard.chroma(),
            wcag_contrast(blue_bg, standard)
        );
        eprintln!(
            "Readable: {} (chroma: {:.1}, contrast: {:.2})",
            hex_string(readable),
            readable.chroma(),
            wcag_contrast(blue_bg, readable)
        );

        // Both should meet contrast
        assert!(wcag_contrast(blue_bg, readable) >= 4.49);
    }

    #[test]
    fn test_contrast_color_readable_neutral() {
        // Test that neutral/desaturated backgrounds don't need much adjustment
        let gray_bg = parse_color("#808080").unwrap();

        let readable = contrast_color_readable(gray_bg, gray_bg, 4.5, None);

        eprintln!("\n=== Gray Background Test ===");
        eprintln!("Background: {}", hex_string(gray_bg));
        eprintln!(
            "Readable: {} (chroma: {:.1})",
            hex_string(readable),
            readable.chroma()
        );

        // Should meet contrast
        assert!(wcag_contrast(gray_bg, readable) >= 4.49);

        // Low chroma backgrounds should keep relatively low chroma text
        assert!(readable.chroma() < 50.0);
    }

    #[test]
    fn test_contrast_color_readable_custom_max_chroma() {
        // Test custom max_chroma parameter
        let bg = parse_color("#FF6B6B").unwrap(); // Coral red

        let default_readable = contrast_color_readable(bg, bg, 4.5, None);
        let low_chroma = contrast_color_readable(bg, bg, 4.5, Some(20.0));

        eprintln!("\n=== Custom Max Chroma Test ===");
        eprintln!("Background: {}", hex_string(bg));
        eprintln!(
            "Default (max_chroma=48): chroma={:.1}",
            default_readable.chroma()
        );
        eprintln!("Custom (max_chroma=20): chroma={:.1}", low_chroma.chroma());

        // Both should meet contrast
        assert!(wcag_contrast(bg, default_readable) >= 4.49);
        assert!(wcag_contrast(bg, low_chroma) >= 4.49);
    }

    #[test]
    fn test_mix_perceptual() {
        // Test that perceptual mixing maintains better chroma through the gradient
        let red = parse_color("#FF0000").unwrap();
        let blue = parse_color("#0000FF").unwrap();

        // Mix at 50%
        let linear_mid = mix(red, blue, 0.5);
        let perceptual_mid = mix_perceptual(red, blue, 0.5);

        eprintln!("\n=== Mix Comparison ===");
        eprintln!("Red: {}", hex_string(red));
        eprintln!("Blue: {}", hex_string(blue));
        eprintln!(
            "Linear mix (50%): {} (chroma: {:.1})",
            hex_string(linear_mid),
            linear_mid.chroma()
        );
        eprintln!(
            "Perceptual mix (50%): {} (chroma: {:.1})",
            hex_string(perceptual_mid),
            perceptual_mid.chroma()
        );

        // Perceptual should maintain higher chroma in the middle
        // (though this may not always be true for all color pairs)
        assert!(perceptual_mid.chroma() >= 0.0); // Basic sanity check
    }
}
