//! Glyph-scale contrast analysis for `air`.
//!
//! Blur fixes local texture at the scale of text glyphs; scrim metadata handles
//! broader tone and contrast problems. This module deliberately evaluates
//! local luminance in glyph-sized cells instead of pixel-level entropy or the
//! whole-area mean.

use crate::color::hct::{self, parse_color, to_rgba};
use image::RgbaImage;
use mcu_material_color::Hct;

/// Default WCAG AAA contrast target for normal/small bar text.
pub const DEFAULT_TEXT_CONTRAST: f32 = 7.0;

/// Fraction of glyph-scale cells that should meet the contrast target.
pub const REQUIRED_PASS_RATE: f32 = 0.90;

/// Minimum pass-rate improvement needed to justify blurring an area.
#[allow(dead_code)] // retained per spec; superseded in air by the target check
pub const BLUR_PASS_IMPROVEMENT: f32 = 0.05;

/// Minimum scrim-alpha reduction needed to justify blurring an area.
#[allow(dead_code)] // retained per spec; superseded in air by the target check
pub const BLUR_ALPHA_IMPROVEMENT: f32 = 0.05;

/// Maximum automatic blur radius in final output pixels.
const MAX_AUTO_BLUR_RADIUS: u32 = 24;

/// Maximum glyph cell size in final output pixels.
const MAX_GLYPH_SCALE: u32 = 32;

/// Minimum HCT chroma for a usable hue seed or hue-preserving candidate.
const MIN_HUE_CHROMA: f64 = 8.0;

/// Maximum allowed HCT hue drift after tone/gamut conversion.
const MAX_HUE_DRIFT: f64 = 5.0;

/// Luminance threshold separating dark and light text for scrim polarity.
const DARK_TEXT_LUMINANCE: f32 = 0.179;

/// Tolerance for floating-point contrast comparisons.
const CONTRAST_EPSILON: f32 = 1e-4;

/// Recommended text mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMode {
    /// Hue-preserving text color.
    SameHue,
    /// High-contrast pure black/white fallback.
    FallbackBw,
}

impl TextMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SameHue => "same_hue",
            Self::FallbackBw => "fallback_bw",
        }
    }
}

/// One polarity's contrast result for an area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarityContrast {
    /// Fraction of glyph-scale cells that meet the target without a scrim.
    pub pass_rate: f32,
    /// CSS-ready scrim alpha (rounded up to 2 decimals) for `REQUIRED_PASS_RATE`.
    pub scrim_alpha: f32,
}

/// Scrim recommendation for a specific text color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextScrim {
    pub color: [u8; 3],
    pub alpha: f32,
}

/// Concrete text color recommendation for an area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextRecommendation {
    pub color: [u8; 3],
    pub mode: TextMode,
    /// Fraction of glyph cells meeting target contrast without a scrim.
    pub pass_rate: f32,
    /// Contrast ratio at the required-pass-rate boundary.
    pub min_contrast: f32,
    pub fallback_reason: Option<&'static str>,
    pub scrim: TextScrim,
}

/// Final contrast report for both fixed polarities and the hue-aware text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastReport {
    pub target_contrast: f32,
    pub required_pass_rate: f32,
    pub glyph_scale: u32,
    /// Light text needs a dark scrim.
    pub light_text: PolarityContrast,
    /// Dark text needs a light scrim.
    pub dark_text: PolarityContrast,
    /// Recommended text color for the area.
    pub text: TextRecommendation,
}

impl ContrastReport {
    /// True when the recommended text is comfortably legible without blur.
    pub fn is_legible(&self) -> bool {
        self.text.pass_rate + CONTRAST_EPSILON >= self.required_pass_rate
    }
}

/// Precomputed hue-preserving text candidates for one area seed color.
#[derive(Debug, Clone)]
pub struct TextHue {
    seed: Hct,
    usable: bool,
    candidates: Vec<TextCandidate>,
}

#[derive(Debug, Clone, Copy)]
struct TextCandidate {
    rgb: [u8; 3],
    luminance: f32,
    tone: f64,
}

impl TextHue {
    /// Build candidates from a hex seed color.
    pub fn from_hex(hex: &str) -> Option<Self> {
        parse_color(hex).map(Self::from_hct)
    }

    /// Build candidates from an HCT seed color.
    pub fn from_hct(seed: Hct) -> Self {
        let usable = seed.chroma() >= MIN_HUE_CHROMA;
        let mut candidates = Vec::new();
        if usable {
            let seed_tone = seed.tone();
            for tone in 1..=99 {
                let hct = Hct::from(seed.hue(), seed.chroma(), tone as f64);
                let (r, g, b, _) = to_rgba(hct);
                let actual = hct::from_rgba(r, g, b, 255);
                let hue_drift = circular_hue_delta(actual.hue(), seed.hue()).abs();
                if actual.chroma() + f64::EPSILON < MIN_HUE_CHROMA || hue_drift > MAX_HUE_DRIFT {
                    continue;
                }
                let rgb = [r, g, b];
                candidates.push(TextCandidate {
                    rgb,
                    luminance: luminance_of_rgb_u8(rgb),
                    tone: actual.tone(),
                });
            }
            candidates.sort_by(|left, right| {
                (left.tone - seed_tone)
                    .abs()
                    .total_cmp(&(right.tone - seed_tone).abs())
                    .then_with(|| left.tone.total_cmp(&right.tone))
            });
        }
        Self {
            seed,
            usable,
            candidates,
        }
    }

    pub fn is_usable(&self) -> bool {
        self.usable
    }
}

/// Which text color strategy to use for the recommended foreground color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextColor {
    /// Choose a tonal variant of the area palette hue, falling back to black/white.
    #[default]
    Tonal,
    /// Always use a high-contrast black/white text color.
    BlackWhite,
}

/// Options controlling contrast evaluation.
#[derive(Debug, Clone, Copy)]
pub struct ContrastOptions<'a> {
    pub target_contrast: f32,
    pub hue_seed: Option<&'a TextHue>,
    pub text_color: TextColor,
}

impl Default for ContrastOptions<'_> {
    fn default() -> Self {
        Self {
            target_contrast: DEFAULT_TEXT_CONTRAST,
            hue_seed: None,
            text_color: TextColor::Tonal,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct GlyphCell {
    rgb: [f32; 3],
    luminance: f32,
}

#[derive(Debug, Clone, Copy)]
struct RawPolarityMetrics {
    pass_rate: f32,
    required_alpha: f32,
}

impl RawPolarityMetrics {
    fn into_public(self) -> PolarityContrast {
        PolarityContrast {
            pass_rate: round_pass_rate(self.pass_rate),
            scrim_alpha: round_alpha_up(self.required_alpha),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct TextMetrics {
    pass_rate: f32,
    min_contrast: f32,
}

/// Glyph-scale cell size derived from the thinner dimension (bar thickness).
pub fn glyph_scale_for_dimensions(width: u32, height: u32) -> u32 {
    let thickness = width.min(height);
    if thickness == 0 {
        return 1;
    }
    (thickness / 2).clamp(1, MAX_GLYPH_SCALE)
}

/// Automatic blur radius steps in true final output pixels, tied to bar
/// thickness. Steps ascend from subtle to at most half the bar thickness
/// (capped at MAX_AUTO_BLUR_RADIUS) so automatic mode can stop at the smallest
/// radius that meets the contrast target.
pub fn auto_blur_steps(width: u32, height: u32) -> Vec<u32> {
    let thickness = width.min(height);
    if thickness <= 1 {
        return Vec::new();
    }
    let max_radius = (thickness / 2).clamp(1, MAX_AUTO_BLUR_RADIUS);
    let mut steps = Vec::with_capacity(4);
    for divisor in [8u32, 4, 2, 1] {
        let radius = (max_radius / divisor).max(1);
        if steps.last().copied() != Some(radius) {
            steps.push(radius);
        }
    }
    steps.sort_unstable();
    steps.dedup();
    steps
}

/// Default feather width used only when a blur is actually applied.
pub fn auto_feather_width(_width: u32, _height: u32, blur_radius: u32) -> u32 {
    blur_radius.saturating_mul(2)
}

fn circular_hue_delta(first: f64, second: f64) -> f64 {
    let mut delta = (first - second) % 360.0;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta < -180.0 {
        delta += 360.0;
    }
    delta
}

fn round_pass_rate(pass_rate: f32) -> f32 {
    (pass_rate * 10_000.0).round() / 10_000.0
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

fn luminance_of_rgb_u8([r, g, b]: [u8; 3]) -> f32 {
    luminance_of_srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

fn contrast_ratio(first: f32, second: f32) -> f32 {
    let (lighter, darker) = if first >= second {
        (first, second)
    } else {
        (second, first)
    };
    (lighter + 0.05) / (darker + 0.05)
}

fn required_alpha_for_contrast<F>(contrast_at_alpha: F, target: f32) -> f32
where
    F: Fn(f32) -> f32,
{
    if contrast_at_alpha(0.0) + CONTRAST_EPSILON >= target {
        return 0.0;
    }
    if contrast_at_alpha(1.0) + CONTRAST_EPSILON < target {
        return 1.0;
    }
    // The contrast increases monotonically from alpha=0 to alpha=1.
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    for _ in 0..20 {
        let mid = (low + high) * 0.5;
        if contrast_at_alpha(mid) + CONTRAST_EPSILON >= target {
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

fn cell_average_srgb(img: &RgbaImage, glyph_scale: u32) -> Vec<GlyphCell> {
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
            let rgb = [
                (sum[0] / denominator) as f32,
                (sum[1] / denominator) as f32,
                (sum[2] / denominator) as f32,
            ];
            GlyphCell {
                rgb,
                luminance: luminance_of_srgb(rgb[0], rgb[1], rgb[2]),
            }
        })
        .collect()
}

fn text_metrics(cells: &[GlyphCell], text_luminance: f32, target: f32) -> TextMetrics {
    if cells.is_empty() {
        return TextMetrics {
            pass_rate: 1.0,
            min_contrast: 21.0,
        };
    }

    let mut ratios: Vec<f32> = cells
        .iter()
        .map(|cell| contrast_ratio(cell.luminance, text_luminance))
        .collect();
    let pass_count = ratios
        .iter()
        .filter(|&&ratio| ratio + CONTRAST_EPSILON >= target)
        .count();
    let pass_rate = pass_count as f32 / ratios.len() as f32;

    ratios.sort_by(|left, right| left.total_cmp(right));
    let needed =
        ((ratios.len() as f32 * REQUIRED_PASS_RATE).ceil() as usize).clamp(1, ratios.len());
    let min_contrast = ratios[ratios.len() - needed];

    TextMetrics {
        pass_rate,
        min_contrast,
    }
}

fn scrim_luminance_for_alpha(cell: &GlyphCell, scrim_rgb: [u8; 3], alpha: f32) -> f32 {
    let inverse = 1.0 - alpha;
    let scrim = [
        scrim_rgb[0] as f32 / 255.0,
        scrim_rgb[1] as f32 / 255.0,
        scrim_rgb[2] as f32 / 255.0,
    ];
    luminance_of_srgb(
        cell.rgb[0] * inverse + scrim[0] * alpha,
        cell.rgb[1] * inverse + scrim[1] * alpha,
        cell.rgb[2] * inverse + scrim[2] * alpha,
    )
}

fn required_scrim_alpha(
    cells: &[GlyphCell],
    text_luminance: f32,
    scrim_rgb: [u8; 3],
    target: f32,
) -> f32 {
    if cells.is_empty() {
        return 0.0;
    }

    let mut required = Vec::with_capacity(cells.len());
    for cell in cells {
        let contrast = |alpha: f32| {
            let cell_luminance = scrim_luminance_for_alpha(cell, scrim_rgb, alpha);
            contrast_ratio(cell_luminance, text_luminance)
        };
        required.push(required_alpha_for_contrast(contrast, target));
    }
    required.sort_by(|left, right| left.total_cmp(right));
    let needed =
        ((required.len() as f32 * REQUIRED_PASS_RATE).ceil() as usize).clamp(1, required.len());
    round_alpha_up(required[needed - 1])
}

fn scrim_for_text(cells: &[GlyphCell], text_luminance: f32, target: f32) -> TextScrim {
    let scrim_rgb = if text_luminance < DARK_TEXT_LUMINANCE {
        [255, 255, 255]
    } else {
        [0, 0, 0]
    };
    TextScrim {
        color: scrim_rgb,
        alpha: required_scrim_alpha(cells, text_luminance, scrim_rgb, target),
    }
}

fn recommendation_for_color(
    cells: &[GlyphCell],
    color: [u8; 3],
    mode: TextMode,
    fallback_reason: Option<&'static str>,
    target: f32,
) -> (f32, TextRecommendation) {
    let luminance = luminance_of_rgb_u8(color);
    let metrics = text_metrics(cells, luminance, target);
    let recommendation = TextRecommendation {
        color,
        mode,
        pass_rate: round_pass_rate(metrics.pass_rate),
        min_contrast: metrics.min_contrast,
        fallback_reason,
        scrim: scrim_for_text(cells, luminance, target),
    };
    (metrics.pass_rate, recommendation)
}

fn recommend_text(
    cells: &[GlyphCell],
    hue_seed: Option<&TextHue>,
    target: f32,
    prefer: TextColor,
) -> TextRecommendation {
    if cells.is_empty() {
        let fallback_reason = match prefer {
            TextColor::BlackWhite => "black_white_preferred",
            TextColor::Tonal => "same_hue_unattainable",
        };
        return TextRecommendation {
            color: [0, 0, 0],
            mode: TextMode::FallbackBw,
            pass_rate: 1.0,
            min_contrast: 21.0,
            fallback_reason: Some(fallback_reason),
            scrim: TextScrim {
                color: [255, 255, 255],
                alpha: 0.0,
            },
        };
    }

    if prefer == TextColor::Tonal
        && let Some(hue) = hue_seed
        && hue.usable
    {
        let seed_tone = hue.seed.tone();
        let mut best: Option<(f64, f32, TextRecommendation)> = None;
        for candidate in &hue.candidates {
            let distance = (candidate.tone - seed_tone).abs();
            if let Some((best_distance, _, _)) = best
                && distance > best_distance + f64::EPSILON
            {
                break;
            }
            let metrics = text_metrics(cells, candidate.luminance, target);
            if metrics.pass_rate + CONTRAST_EPSILON < REQUIRED_PASS_RATE {
                continue;
            }
            let scrim = scrim_for_text(cells, candidate.luminance, target);
            let recommendation = TextRecommendation {
                color: candidate.rgb,
                mode: TextMode::SameHue,
                pass_rate: round_pass_rate(metrics.pass_rate),
                min_contrast: metrics.min_contrast,
                fallback_reason: None,
                scrim,
            };
            let replace = match &best {
                None => true,
                Some((best_distance, best_raw_pass, existing)) => {
                    let same_distance = (distance - *best_distance).abs() <= f64::EPSILON;
                    if !same_distance {
                        false
                    } else if metrics.pass_rate > *best_raw_pass + CONTRAST_EPSILON {
                        true
                    } else if (metrics.pass_rate - *best_raw_pass).abs() <= CONTRAST_EPSILON {
                        recommendation.scrim.alpha < existing.scrim.alpha
                    } else {
                        false
                    }
                }
            };
            if replace {
                best = Some((distance, metrics.pass_rate, recommendation));
            }
        }
        if let Some((_, _, recommendation)) = best {
            return recommendation;
        }
    }

    let fallback_reason = match prefer {
        TextColor::BlackWhite => "black_white_preferred",
        TextColor::Tonal if hue_seed.is_some_and(TextHue::is_usable) => "same_hue_unattainable",
        TextColor::Tonal => "low_seed_chroma",
    };
    let (black_pass, black) = recommendation_for_color(
        cells,
        [0, 0, 0],
        TextMode::FallbackBw,
        Some(fallback_reason),
        target,
    );
    let (white_pass, white) = recommendation_for_color(
        cells,
        [255, 255, 255],
        TextMode::FallbackBw,
        Some(fallback_reason),
        target,
    );

    if (black_pass - white_pass).abs() > CONTRAST_EPSILON {
        if black_pass > white_pass {
            black
        } else {
            white
        }
    } else if black.scrim.alpha < white.scrim.alpha {
        black
    } else if white.scrim.alpha < black.scrim.alpha {
        white
    } else {
        let average_luminance =
            cells.iter().map(|cell| cell.luminance).sum::<f32>() / cells.len() as f32;
        let black_contrast = contrast_ratio(0.0, average_luminance);
        let white_contrast = contrast_ratio(1.0, average_luminance);
        if black_contrast >= white_contrast {
            black
        } else {
            white
        }
    }
}

fn polarity_metrics(
    cells: &[GlyphCell],
    text_rgb: [u8; 3],
    scrim_rgb: [u8; 3],
    target: f32,
) -> RawPolarityMetrics {
    if cells.is_empty() {
        return RawPolarityMetrics {
            pass_rate: 1.0,
            required_alpha: 0.0,
        };
    }

    let text_luminance = luminance_of_rgb_u8(text_rgb);
    let metrics = text_metrics(cells, text_luminance, target);
    RawPolarityMetrics {
        pass_rate: metrics.pass_rate,
        required_alpha: required_scrim_alpha(cells, text_luminance, scrim_rgb, target),
    }
}

/// Evaluate glyph-scale legibility with default options (7:1, no hue seed).
#[allow(dead_code)]
pub fn evaluate_contrast(img: &RgbaImage) -> ContrastReport {
    evaluate_contrast_with_options(img, &ContrastOptions::default())
}

/// Evaluate a fixed text color against glyph-scale cells.
///
/// Intended for validation/tests that need to confirm an emitted text color
/// and its scrim against final wallpaper pixels.
#[allow(dead_code)]
pub fn evaluate_text_color(
    img: &RgbaImage,
    color: [u8; 3],
    target_contrast: f32,
) -> TextRecommendation {
    let glyph_scale = glyph_scale_for_dimensions(img.width(), img.height());
    let cells = cell_average_srgb(img, glyph_scale);
    recommendation_for_color(&cells, color, TextMode::SameHue, None, target_contrast).1
}

/// Evaluate glyph-scale legibility and recommendations for an area crop.
pub fn evaluate_contrast_with_options(
    img: &RgbaImage,
    options: &ContrastOptions<'_>,
) -> ContrastReport {
    let glyph_scale = glyph_scale_for_dimensions(img.width(), img.height());
    let cells = cell_average_srgb(img, glyph_scale);
    let target = options.target_contrast;

    let light_metrics = polarity_metrics(&cells, [255, 255, 255], [0, 0, 0], target).into_public();
    let dark_metrics = polarity_metrics(&cells, [0, 0, 0], [255, 255, 255], target).into_public();
    let text = recommend_text(&cells, options.hue_seed, target, options.text_color);

    ContrastReport {
        target_contrast: target,
        required_pass_rate: REQUIRED_PASS_RATE,
        glyph_scale,
        light_text: light_metrics,
        dark_text: dark_metrics,
        text,
    }
}

/// True when a simulated blur materially improves the recommended text.
#[allow(dead_code)] // retained per spec; superseded in air by the target check
pub fn blur_materially_improves(before: &ContrastReport, after: &ContrastReport) -> bool {
    let pass_improvement = after.text.pass_rate - before.text.pass_rate;
    let alpha_improvement = before.text.scrim.alpha - after.text.scrim.alpha;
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

    fn solid_rgb(width: u32, height: u32, rgb: [u8; 3]) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba([rgb[0], rgb[1], rgb[2], 255]))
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
    fn auto_blur_steps_are_in_final_output_pixels() {
        assert_eq!(auto_blur_steps(32, 576), vec![2, 4, 8, 16]);
        assert_eq!(auto_blur_steps(512, 32), vec![2, 4, 8, 16]);
        assert_eq!(auto_blur_steps(16, 16), vec![1, 2, 4, 8]);
        assert!(auto_blur_steps(1, 10).is_empty());
        assert_eq!(auto_blur_steps(2560, 1440), vec![3, 6, 12, 24]);
    }

    #[test]
    fn default_target_is_wcag_aaa() {
        assert_eq!(DEFAULT_TEXT_CONTRAST, 7.0);
    }

    #[test]
    fn light_sky_is_already_legible_for_dark_text() {
        let report = evaluate_contrast(&solid(128, 32, 210));
        assert!(report.is_legible());
        assert_eq!(report.dark_text.pass_rate, 1.0);
        assert_eq!(report.dark_text.scrim_alpha, 0.0);
        assert_eq!(report.text.mode, TextMode::FallbackBw);
        assert_eq!(report.text.color, [0, 0, 0]);
        assert_eq!(report.text.fallback_reason, Some("low_seed_chroma"));
        assert!(report.light_text.scrim_alpha > 0.0);
    }

    #[test]
    fn uniform_midtone_falls_back_to_bw_and_needs_scrim() {
        let report = evaluate_contrast(&solid(128, 32, 128));
        assert!(!report.is_legible());
        assert_eq!(report.text.mode, TextMode::FallbackBw);
        assert_eq!(report.text.fallback_reason, Some("low_seed_chroma"));
        assert!(report.text.pass_rate < REQUIRED_PASS_RATE);
        assert!(report.text.scrim.alpha > 0.0);

        let mut blended = solid(128, 32, 128);
        blend_scrim_in_place(
            &mut blended,
            report.text.scrim.color,
            report.text.scrim.alpha,
        );
        let after = evaluate_contrast(&blended);
        assert_eq!(after.text.pass_rate, 1.0);
    }

    #[test]
    fn same_hue_text_preserves_hue_and_meets_target() {
        let seed_hex = "#6E8FB5";
        let hue = TextHue::from_hex(seed_hex).unwrap();
        assert!(hue.is_usable());
        let img = solid_rgb(128, 32, [210, 220, 235]);
        let options = ContrastOptions {
            target_contrast: DEFAULT_TEXT_CONTRAST,
            hue_seed: Some(&hue),
            text_color: TextColor::Tonal,
        };
        let report = evaluate_contrast_with_options(&img, &options);
        assert_eq!(report.text.mode, TextMode::SameHue);
        assert_eq!(report.text.fallback_reason, None);
        assert!(report.is_legible());
        assert!(report.text.pass_rate >= REQUIRED_PASS_RATE);
        assert!(report.text.min_contrast + CONTRAST_EPSILON >= DEFAULT_TEXT_CONTRAST);

        let text_hct = hct::from_rgba(
            report.text.color[0],
            report.text.color[1],
            report.text.color[2],
            255,
        );
        let seed_hct = hct::parse_color(seed_hex).unwrap();
        let drift = circular_hue_delta(text_hct.hue(), seed_hct.hue()).abs();
        assert!(drift <= MAX_HUE_DRIFT + 1e-3, "hue drift {drift}");
        assert!(text_hct.chroma() >= MIN_HUE_CHROMA);

        let mut blended = img.clone();
        blend_scrim_in_place(
            &mut blended,
            report.text.scrim.color,
            report.text.scrim.alpha,
        );
        let after = evaluate_contrast_with_options(&blended, &options);
        assert!(after.text.pass_rate >= REQUIRED_PASS_RATE);
    }

    #[test]
    fn low_chroma_seed_falls_back_to_bw() {
        let hue = TextHue::from_hex("#808080").unwrap();
        assert!(!hue.is_usable());
        let img = solid_rgb(128, 32, [220, 220, 220]);
        let options = ContrastOptions {
            target_contrast: DEFAULT_TEXT_CONTRAST,
            hue_seed: Some(&hue),
            text_color: TextColor::Tonal,
        };
        let report = evaluate_contrast_with_options(&img, &options);
        assert_eq!(report.text.mode, TextMode::FallbackBw);
        assert_eq!(report.text.fallback_reason, Some("low_seed_chroma"));
        assert_eq!(report.text.color, [0, 0, 0]);
    }

    #[test]
    fn mixed_cells_fall_back_to_bw() {
        let hue = TextHue::from_hex("#6E8FB5").unwrap();
        let mut img = RgbaImage::new(128, 32);
        for y in 0..32 {
            for x in 0..128 {
                let value = if x < 64 { 15 } else { 240 };
                img.put_pixel(x, y, Rgba([value, value, value, 255]));
            }
        }
        let options = ContrastOptions {
            target_contrast: DEFAULT_TEXT_CONTRAST,
            hue_seed: Some(&hue),
            text_color: TextColor::Tonal,
        };
        let report = evaluate_contrast_with_options(&img, &options);
        assert_eq!(report.text.mode, TextMode::FallbackBw);
        assert_eq!(report.text.fallback_reason, Some("same_hue_unattainable"));
    }

    #[test]
    fn black_white_preference_skips_hue_candidate() {
        let hue = TextHue::from_hex("#6E8FB5").unwrap();
        let img = solid_rgb(128, 32, [210, 220, 235]);
        let options = ContrastOptions {
            target_contrast: DEFAULT_TEXT_CONTRAST,
            hue_seed: Some(&hue),
            text_color: TextColor::BlackWhite,
        };
        let report = evaluate_contrast_with_options(&img, &options);
        assert_eq!(report.text.mode, TextMode::FallbackBw);
        assert_eq!(report.text.fallback_reason, Some("black_white_preferred"));
        assert_eq!(report.text.color, [0, 0, 0]);
        assert!(report.is_legible());
    }

    #[test]
    fn auto_feather_width_is_twice_blur_radius() {
        assert_eq!(auto_feather_width(512, 32, 32), 64);
        assert_eq!(auto_feather_width(32, 576, 2), 4);
        assert_eq!(auto_feather_width(1, 1, 0), 0);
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
            let polarity_pass = if color == [0, 0, 0] {
                after.light_text.pass_rate
            } else {
                after.dark_text.pass_rate
            };
            assert!(polarity_pass + CONTRAST_EPSILON >= REQUIRED_PASS_RATE);
        }
    }
}
