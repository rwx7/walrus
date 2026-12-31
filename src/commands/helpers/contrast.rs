//! Glyph-scale contrast analysis for `air`.
//!
//! Blur fixes local texture at the scale of text glyphs; scrim metadata handles
//! broader tone and contrast problems. This module deliberately evaluates
//! local luminance in glyph-sized cells instead of pixel-level entropy or the
//! whole-area mean.

use image::RgbaImage;

/// WCAG AA contrast target for normal-sized text.
pub const TARGET_CONTRAST: f32 = 4.5;

/// Fraction of glyph-scale cells that should meet the contrast target.
pub const REQUIRED_PASS_RATE: f32 = 0.90;

/// Minimum pass-rate improvement needed to justify blurring an area.
pub const BLUR_PASS_IMPROVEMENT: f32 = 0.05;

/// Minimum scrim-alpha reduction needed to justify blurring an area.
pub const BLUR_ALPHA_IMPROVEMENT: f32 = 0.05;

/// Maximum automatic blur radius in final output pixels.
const MAX_AUTO_BLUR_RADIUS: u32 = 24;

/// Maximum glyph cell size in final output pixels.
const MAX_GLYPH_SCALE: u32 = 32;

/// One polarity's contrast result for an area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarityContrast {
    /// Fraction of glyph-scale cells that meet `TARGET_CONTRAST` without a scrim.
    pub pass_rate: f32,
    /// CSS-ready scrim alpha (rounded up to 2 decimals) for `REQUIRED_PASS_RATE`.
    pub scrim_alpha: f32,
}

/// Final contrast report for both text polarities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastReport {
    pub target_contrast: f32,
    pub required_pass_rate: f32,
    pub glyph_scale: u32,
    /// Light text needs a dark scrim.
    pub light_text: PolarityContrast,
    /// Dark text needs a light scrim.
    pub dark_text: PolarityContrast,
}

impl ContrastReport {
    /// True when either text polarity is already comfortably legible without blur.
    pub fn is_legible(&self) -> bool {
        self.light_text.pass_rate >= self.required_pass_rate
            || self.dark_text.pass_rate >= self.required_pass_rate
    }

    /// Best (highest) natural pass rate across both polarities.
    pub fn best_pass_rate(&self) -> f32 {
        self.light_text.pass_rate.max(self.dark_text.pass_rate)
    }

    /// Best (lowest) scrim alpha across both polarities.
    pub fn best_scrim_alpha(&self) -> f32 {
        self.light_text.scrim_alpha.min(self.dark_text.scrim_alpha)
    }
}

#[derive(Debug, Clone, Copy)]
struct RawPolarityMetrics {
    pass_rate: f32,
    required_alpha: f32,
}

impl RawPolarityMetrics {
    fn into_public(self) -> PolarityContrast {
        PolarityContrast {
            pass_rate: (self.pass_rate * 10_000.0).round() / 10_000.0,
            scrim_alpha: round_alpha_up(self.required_alpha),
        }
    }
}

/// Glyph-scale cell size derived from the thinner dimension (bar thickness).
pub fn glyph_scale_for_dimensions(width: u32, height: u32) -> u32 {
    let thickness = width.min(height);
    if thickness == 0 {
        return 1;
    }
    (thickness / 2).clamp(1, MAX_GLYPH_SCALE)
}

/// Automatic blur radius in true final output pixels, tied to bar thickness.
pub fn auto_blur_radius(width: u32, height: u32) -> u32 {
    let thickness = width.min(height);
    if thickness <= 1 {
        return 0;
    }
    ((thickness as f32 * 0.25).round() as u32).clamp(1, MAX_AUTO_BLUR_RADIUS)
}

/// Default feather width used only when a blur is actually applied.
pub fn auto_feather_width(width: u32, height: u32, blur_radius: u32) -> u32 {
    if blur_radius == 0 {
        return 0;
    }
    let half_min_dimension = width.min(height) / 2;
    blur_radius.min(half_min_dimension)
}

fn linearize(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance_of_srgb(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * linearize(r) + 0.7152 * linearize(g) + 0.0722 * linearize(b)
}

fn contrast_ratio(lighter: f32, darker: f32) -> f32 {
    (lighter + 0.05) / (darker + 0.05)
}

fn light_text_contrast(luminance: f32) -> f32 {
    contrast_ratio(1.0, luminance)
}

fn dark_text_contrast(luminance: f32) -> f32 {
    contrast_ratio(luminance, 0.0)
}

fn cell_light_text_luminance(rgb: [f32; 3], alpha: f32) -> f32 {
    let factor = 1.0 - alpha;
    luminance_of_srgb(rgb[0] * factor, rgb[1] * factor, rgb[2] * factor)
}

fn cell_dark_text_luminance(rgb: [f32; 3], alpha: f32) -> f32 {
    let inv = 1.0 - alpha;
    luminance_of_srgb(
        rgb[0] * inv + alpha,
        rgb[1] * inv + alpha,
        rgb[2] * inv + alpha,
    )
}

fn required_alpha_for_contrast<F>(contrast_at_alpha: F, target: f32) -> f32
where
    F: Fn(f32) -> f32,
{
    if contrast_at_alpha(0.0) >= target {
        return 0.0;
    }
    // The contrast increases monotonically from alpha=0 to alpha=1, and both
    // pure black and pure white backgrounds meet the target at alpha=1.
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    for _ in 0..20 {
        let mid = (low + high) * 0.5;
        if contrast_at_alpha(mid) >= target {
            high = mid;
        } else {
            low = mid;
        }
    }
    high
}

fn round_alpha_up(alpha: f32) -> f32 {
    if alpha <= 0.0 {
        return 0.0;
    }
    let shifted = (alpha * 100.0 - 1e-5).ceil() / 100.0;
    shifted.clamp(0.0, 1.0)
}

fn cell_average_srgb(img: &RgbaImage, glyph_scale: u32) -> Vec<[f32; 3]> {
    let width = img.width();
    let height = img.height();
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let glyph_scale = glyph_scale.max(1);
    let cells_x = width.div_ceil(glyph_scale) as usize;
    let cells_y = height.div_ceil(glyph_scale) as usize;
    let mut sums = vec![[0.0_f64; 3]; cells_x * cells_y];
    let mut counts = vec![0_u32; cells_x * cells_y];

    let raw = img.as_raw();
    for y in 0..height {
        let cell_y = (y / glyph_scale) as usize;
        let row_offset = (y * width) as usize * 4;
        for x in 0..width {
            let cell_x = (x / glyph_scale) as usize;
            let cell = cell_y * cells_x + cell_x;
            let pixel_offset = row_offset + x as usize * 4;
            sums[cell][0] += raw[pixel_offset] as f64;
            sums[cell][1] += raw[pixel_offset + 1] as f64;
            sums[cell][2] += raw[pixel_offset + 2] as f64;
            counts[cell] += 1;
        }
    }

    sums.into_iter()
        .zip(counts)
        .map(|(sum, count)| {
            let denominator = (count.max(1) as f64) * 255.0;
            [
                (sum[0] / denominator) as f32,
                (sum[1] / denominator) as f32,
                (sum[2] / denominator) as f32,
            ]
        })
        .collect()
}

fn polarity_metrics(cells: &[[f32; 3]], light_text: bool) -> RawPolarityMetrics {
    if cells.is_empty() {
        return RawPolarityMetrics {
            pass_rate: 1.0,
            required_alpha: 0.0,
        };
    }

    let mut pass_count = 0_usize;
    let mut required_alphas = Vec::with_capacity(cells.len());

    for rgb in cells {
        let (required_alpha, passes_naturally) = if light_text {
            let contrast = |alpha: f32| light_text_contrast(cell_light_text_luminance(*rgb, alpha));
            (
                required_alpha_for_contrast(contrast, TARGET_CONTRAST),
                contrast(0.0) >= TARGET_CONTRAST,
            )
        } else {
            let contrast = |alpha: f32| dark_text_contrast(cell_dark_text_luminance(*rgb, alpha));
            (
                required_alpha_for_contrast(contrast, TARGET_CONTRAST),
                contrast(0.0) >= TARGET_CONTRAST,
            )
        };
        if passes_naturally {
            pass_count += 1;
        }
        required_alphas.push(required_alpha);
    }

    required_alphas.sort_by(|left, right| left.total_cmp(right));
    let needed = ((cells.len() as f32 * REQUIRED_PASS_RATE).ceil() as usize).clamp(1, cells.len());
    let required_alpha = required_alphas[needed - 1];

    RawPolarityMetrics {
        pass_rate: pass_count as f32 / cells.len() as f32,
        required_alpha,
    }
}

/// Evaluate glyph-scale legibility and scrim recommendations for an area crop.
pub fn evaluate_contrast(img: &RgbaImage) -> ContrastReport {
    let glyph_scale = glyph_scale_for_dimensions(img.width(), img.height());
    let cells = cell_average_srgb(img, glyph_scale);
    let light_metrics = polarity_metrics(&cells, true).into_public();
    let dark_metrics = polarity_metrics(&cells, false).into_public();

    ContrastReport {
        target_contrast: TARGET_CONTRAST,
        required_pass_rate: REQUIRED_PASS_RATE,
        glyph_scale,
        light_text: light_metrics,
        dark_text: dark_metrics,
    }
}

/// True when a simulated blur materially improves pass rate or scrim alpha.
pub fn blur_materially_improves(before: &ContrastReport, after: &ContrastReport) -> bool {
    let pass_improvement = after.best_pass_rate() - before.best_pass_rate();
    let alpha_improvement = before.best_scrim_alpha() - after.best_scrim_alpha();
    pass_improvement >= BLUR_PASS_IMPROVEMENT || alpha_improvement >= BLUR_ALPHA_IMPROVEMENT
}

/// Blend a scrim color over an area crop for validation helpers.
#[allow(dead_code)]
pub fn blend_scrim_in_place(img: &mut RgbaImage, color: [u8; 3], alpha: f32) {
    let alpha = alpha.clamp(0.0, 1.0);
    let inverse = 1.0 - alpha;
    for pixel in img.pixels_mut() {
        for channel in 0..3 {
            let value = pixel[channel] as f32 * inverse + color[channel] as f32 * alpha;
            pixel[channel] = value.round() as u8;
        }
        pixel[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn solid(width: u32, height: u32, value: u8) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba([value, value, value, 255]))
    }

    #[test]
    fn glyph_scale_tracks_bar_thickness() {
        assert_eq!(glyph_scale_for_dimensions(512, 32), 16);
        assert_eq!(glyph_scale_for_dimensions(32, 576), 16);
        assert_eq!(glyph_scale_for_dimensions(64, 64), 32);
        assert_eq!(glyph_scale_for_dimensions(8, 8), 4);
        assert_eq!(glyph_scale_for_dimensions(1, 1), 1);
    }

    #[test]
    fn auto_radius_is_in_final_output_pixels() {
        assert_eq!(auto_blur_radius(32, 576), 8);
        assert_eq!(auto_blur_radius(512, 32), 8);
        assert_eq!(auto_blur_radius(16, 16), 4);
        assert_eq!(auto_blur_radius(1, 10), 0);
        assert_eq!(auto_blur_radius(2560, 1440), 24);
    }

    #[test]
    fn light_sky_is_already_legible_for_dark_text() {
        let report = evaluate_contrast(&solid(128, 32, 210));
        assert!(report.is_legible());
        assert_eq!(report.dark_text.pass_rate, 1.0);
        assert_eq!(report.dark_text.scrim_alpha, 0.0);
        assert!(report.light_text.scrim_alpha > 0.0);
    }

    #[test]
    fn uniform_midtone_does_not_recommend_blur_and_has_small_alpha() {
        let report = evaluate_contrast(&solid(128, 32, 128));
        assert!(report.is_legible());
        assert_eq!(report.best_scrim_alpha(), 0.0);
        assert!(report.best_pass_rate() >= REQUIRED_PASS_RATE);
    }

    #[test]
    fn alpha_rounding_is_css_friendly_and_never_undershoots() {
        assert_eq!(round_alpha_up(0.0), 0.0);
        assert_eq!(round_alpha_up(0.30001), 0.31);
        assert_eq!(round_alpha_up(0.3), 0.30);
        assert_eq!(round_alpha_up(0.299999), 0.30);
    }

    #[test]
    fn dark_and_light_scrims_meet_target_contrast() {
        let base = solid(64, 32, 230);
        let report = evaluate_contrast(&base);
        for (color, alpha) in [
            ([0, 0, 0], report.light_text.scrim_alpha),
            ([255, 255, 255], report.dark_text.scrim_alpha),
        ] {
            let mut blended = base.clone();
            blend_scrim_in_place(&mut blended, color, alpha);
            let after = evaluate_contrast(&blended);
            assert!(after.best_pass_rate() >= REQUIRED_PASS_RATE);
        }
    }
}
