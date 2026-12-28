use super::glcm::calculate_glcm;
use crate::color::hct;
use anyhow::{Context, Result};
use image::GenericImageView;
use palette::{FromColor, Oklcha, Srgb};

#[derive(Debug)]
pub struct QuantizeResult {
    pub base: String,
    pub primary: String,
    pub secondary: String,
    pub tertiary: String,
    pub quantize_hex: Vec<String>,
    pub quantize_counts: Vec<u32>,
}

/// Combined analysis result for a region: quantize colors, entropy, and scrim overlay.
#[derive(Debug)]
pub struct RegionAnalysis {
    pub quantize: QuantizeResult,
    pub entropy: f32,
    pub scrim: ScrimResult,
}

/// Parse hex color to Srgb, then to Oklcha
///
/// Only `#rrggbb` is accepted: the shape check is what kept named colors and `rgb()`
/// strings out, and `str_to_rgba` would happily take them.
fn hex_to_oklch(hex: &str) -> Option<Oklcha> {
    if !hex.starts_with('#') || hex.len() != 7 {
        return None;
    }
    let [r, g, b, _] = crate::core::color::str_to_rgba(hex)?.0;
    let srgb = Srgb::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    Some(Oklcha::from_color(srgb))
}

const DITHERING_LEVEL: f32 = 1.0;

/// Select primary, secondary, and tertiary colors using visual entropy and saturation-weighted distance.
/// Visual entropy: colors with high saturation and far from base are more interesting.
/// Saturation-weighted distance: for same distance, prefer more saturated colors.
/// Excludes the base color from selection.
/// Returns (primary, secondary, tertiary) based on visual interest and saturation weighting
fn pick_ui_colors_weighted(
    base_hex: &str,
    hex_colors: &[String],
    counts: &[u32],
) -> (String, String, String) {
    // Convert base hex to Oklcha
    let base_oklch = hex_to_oklch(base_hex).unwrap_or(Oklcha::new(0.0, 0.0, 0.0, 0.0));

    // Find max values for normalization
    let max_chroma = 0.4; // typical max for OKLCH

    // Score each color (excluding base) by visual entropy and saturation-weighted distance
    let mut scored_colors: Vec<(usize, f32)> = hex_colors
        .iter()
        .zip(counts.iter())
        .enumerate()
        .filter(|(_, (hex, _))| hex.as_str() != base_hex)
        .filter_map(|(idx, (hex, _count))| {
            let oklch = hex_to_oklch(hex)?;

            // 1. Visual entropy: saturation (chroma) is the primary driver
            // Higher chroma = more visually interesting
            let saturation_score = oklch.chroma / max_chroma;

            // 2. Distance from base in OKLCH space
            let dl = (oklch.l - base_oklch.l) / 100.0;
            let dc = (oklch.chroma - base_oklch.chroma) / max_chroma;
            let dh_rad = {
                let h_diff = (oklch.hue.into_degrees() - base_oklch.hue.into_degrees()).abs();
                let shortest = if h_diff > 180.0 {
                    360.0 - h_diff
                } else {
                    h_diff
                };
                shortest / 360.0 // normalized hue distance
            };
            let distance = (dl * dl + dc * dc + dh_rad * dh_rad).sqrt();

            // 3. Saturation-weighted distance: boost distance by saturation
            // More saturated colors get proportionally more distance weight
            let saturation_weight = 0.5 + (saturation_score * 0.5); // 0.5-1.0 range
            let weighted_distance = distance * saturation_weight;

            // Final score: visual entropy (saturation) + saturation-weighted distance
            // 0.6 for visual entropy, 0.4 for distance so they're visually distinct
            let total_score = (saturation_score * 0.6) + (weighted_distance * 0.4);

            Some((idx, total_score))
        })
        .collect();

    // Sort by score descending (highest scores first)
    scored_colors.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    // Pick top 3
    let primary_hex = scored_colors
        .first()
        .and_then(|(idx, _)| hex_colors.get(*idx).cloned())
        .unwrap_or_else(|| "#000000".to_string());

    let secondary_hex = scored_colors
        .get(1)
        .and_then(|(idx, _)| hex_colors.get(*idx).cloned())
        .unwrap_or_else(|| primary_hex.clone());

    let tertiary_hex = scored_colors
        .get(2)
        .and_then(|(idx, _)| hex_colors.get(*idx).cloned())
        .unwrap_or_else(|| secondary_hex.clone());

    (primary_hex, secondary_hex, tertiary_hex)
}

pub fn kmeans_image_n<I>(img: &I, max_colors: usize) -> Result<QuantizeResult>
where
    I: GenericImageView<Pixel = image::Rgba<u8>>,
{
    // Optimization: Directly convert pixels to imagequant format without intermediate RgbaImage buffer
    let rgba_data: Vec<imagequant::RGBA> = img
        .pixels()
        .map(|(_x, _y, p)| imagequant::RGBA {
            r: p[0],
            g: p[1],
            b: p[2],
            a: p[3],
        })
        .collect();

    // Use imagequant's k-means for dominant colors
    let mut liq = imagequant::new();
    if max_colors > 0 {
        liq.set_max_colors(max_colors as u32)
            .context("Failed to set max colors for kmeans")?;
    } else {
        liq.set_quality(40, 80)
            .context("Failed to set quality for kmeans")?;
    }

    let mut img_kmeans = liq
        .new_image(rgba_data, img.width() as usize, img.height() as usize, 0.0)
        .context("Failed to create image for kmeans quantize")?;
    let mut res_kmeans = liq
        .quantize(&mut img_kmeans)
        .context("Failed to quantize image for kmeans")?;
    let _ = res_kmeans.set_dithering_level(DITHERING_LEVEL);
    let (palette_kmeans, _pixels_kmeans) = res_kmeans
        .remapped(&mut img_kmeans)
        .context("Failed to remap kmeans quantize")?;

    // Build counts from palette
    let mut quantize_counts = vec![0u32; palette_kmeans.len()];
    for &idx in &_pixels_kmeans {
        if let Some(c) = quantize_counts.get_mut(idx as usize) {
            *c += 1;
        }
    }

    // Convert to hex
    let quantize_hex: Vec<String> = palette_kmeans
        .iter()
        .map(|rgba| format!("#{:02X}{:02X}{:02X}", rgba.r, rgba.g, rgba.b))
        .collect();

    let quantize_counts: Vec<u32> = quantize_counts;

    // Find the color with the maximum count as the base
    let max_count_index = quantize_counts
        .iter()
        .enumerate()
        .max_by_key(|(_, count)| *count)
        .map(|(i, _)| i)
        .unwrap_or(0);

    let semantic_base = quantize_hex
        .get(max_count_index)
        .cloned()
        .unwrap_or_else(|| "#000000".to_string());

    let (semantic_primary, semantic_secondary, semantic_tertiary) =
        pick_ui_colors_weighted(&semantic_base, &quantize_hex, &quantize_counts);

    let primary_hct = hct::parse_color(&semantic_primary).ok_or_else(|| {
        anyhow::anyhow!("Failed to parse primary color HCT: {}", semantic_primary)
    })?;
    let secondary_hct = hct::parse_color(&semantic_secondary).ok_or_else(|| {
        anyhow::anyhow!(
            "Failed to parse secondary color HCT: {}",
            semantic_secondary
        )
    })?;
    let tertiary_hct = hct::parse_color(&semantic_tertiary).ok_or_else(|| {
        anyhow::anyhow!("Failed to parse tertiary color HCT: {}", semantic_tertiary)
    })?;

    // Prefer the more saturated (visually vibrant) colors in order
    let mut colors = vec![
        (semantic_primary, primary_hct),
        (semantic_secondary, secondary_hct),
        (semantic_tertiary, tertiary_hct),
    ];
    colors.sort_by(|a, b| b.1.chroma().partial_cmp(&a.1.chroma()).unwrap());

    let semantic_primary = colors[0].0.clone();
    let semantic_secondary = colors[1].0.clone();
    let semantic_tertiary = colors[2].0.clone();

    Ok(QuantizeResult {
        base: semantic_base,
        primary: semantic_primary,
        secondary: semantic_secondary,
        tertiary: semantic_tertiary,
        quantize_hex,
        quantize_counts,
    })
}

/// Analyze a region: quantize, calculate entropy, and determine scrim overlay.
/// This is the unified DRY function for region analysis across commands.
///
/// # Arguments
/// * `img` - A GenericImageView of the region to analyze
/// * `num_colors` - Number of colors for quantization (0 for automatic)
pub fn analyze_region<I>(img: &I, num_colors: usize) -> Result<RegionAnalysis>
where
    I: GenericImageView<Pixel = image::Rgba<u8>>,
{
    // GLCM entropy measures spatial texture for text-overlay decisions.
    let entropy = calculate_glcm(img).entropy;
    analyze_region_with_entropy(img, num_colors, entropy)
}

pub(crate) fn analyze_region_with_entropy<I>(
    img: &I,
    num_colors: usize,
    entropy: f32,
) -> Result<RegionAnalysis>
where
    I: GenericImageView<Pixel = image::Rgba<u8>>,
{
    // Quantize for colors
    let quantize = kmeans_image_n(img, num_colors)?;

    // Calculate scrim overlay recommendation (use stride=4 for performance)
    let scrim = calculate_optimal_scrim(img, 4);

    Ok(RegionAnalysis {
        quantize,
        entropy,
        scrim,
    })
}

/// Represents the color direction of the semi-transparent overlay.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum ScrimPolarity {
    /// Suggests a dark overlay to make white text readable.
    Black,
    /// Suggests a light overlay to make black text readable.
    White,
}

/// The final recommendation for the UI layer.
#[derive(Debug)]
pub struct ScrimResult {
    /// Whether the overlay should be dark or light.
    pub polarity: ScrimPolarity,
    /// The recommended opacity (0.0 to 1.0).
    pub alpha: f32,
}

/// Analyzes an image region to determine the optimal text overlay requirements.
///
/// # Arguments
/// * `img` - A GenericImageView of the region.
/// * `stride` - The sampling interval. Use 1 for maximum precision,
///              or higher (e.g., 8, 16) for better performance on large regions.
pub fn calculate_optimal_scrim<I>(img: &I, stride: usize) -> ScrimResult
where
    I: GenericImageView<Pixel = image::Rgba<u8>>,
{
    // Basic safety check for empty images.
    if img.width() == 0 || img.height() == 0 {
        return ScrimResult {
            polarity: ScrimPolarity::Black,
            alpha: 0.0,
        };
    }

    // Ensure stride is at least 1 to avoid infinite loops or division by zero.
    let stride = stride.max(1);

    let mut count = 0.0;
    let mut sum = 0.0;
    let mut sum_sq = 0.0;

    // Iterate through pixels using the specified stride.
    // This reduces CPU cycles significantly for high-res images.
    for (_x, _y, p) in img.pixels().step_by(stride) {
        // Calculate perceptual luminance using Rec. 709 weights.
        // Formula: 0.2126R + 0.7152G + 0.0722B
        let r = p[0] as f32 / 255.0;
        let g = p[1] as f32 / 255.0;
        let b = p[2] as f32 / 255.0;

        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;

        sum += l;
        sum_sq += l * l;
        count += 1.0;
    }

    // Calculate statistical Mean and Standard Deviation (used as a proxy for visual clutter).
    let mean = sum / count;
    let variance = (sum_sq / count) - (mean * mean);
    let std_dev = variance.sqrt();

    // 1. Determine Polarity (Color of the Scrim)
    // If the background is generally light (mean > 0.5), we aim for Black Text + White Scrim.
    // Otherwise, we aim for White Text + Black Scrim.
    let polarity = if mean > 0.5 {
        ScrimPolarity::White
    } else {
        ScrimPolarity::Black
    };

    // 2. Clutter Factor
    // A high std_dev (> 0.25) indicates many sharp edges or high entropy.
    // This "noise" obscures font glyphs, requiring higher alpha regardless of contrast.
    let clutter_alpha = (std_dev / 0.25).min(0.5);

    // 3. Brightness/Contrast Factor
    // Determines how much the background needs to be pushed toward the scrim color
    // to meet WCAG contrast targets for the chosen text color.
    let brightness_alpha = match polarity {
        ScrimPolarity::Black => {
            // White text needs help if the background is too bright (> 0.3).
            if mean > 0.3 {
                ((mean - 0.3) / 0.5).min(0.7)
            } else {
                0.0
            }
        }
        ScrimPolarity::White => {
            // Black text needs help if the background is too dark (< 0.7).
            if mean < 0.7 {
                ((0.7 - mean) / 0.5).min(0.7)
            } else {
                0.0
            }
        }
    };

    // Use the max of Clutter or Brightness needs.
    let mut final_alpha = clutter_alpha.max(brightness_alpha);

    // Safety buffer for "Mid-tone" gray backgrounds (roughly 0.4 to 0.6 luminance).
    // These are the most dangerous for readability and benefit from an alpha boost.
    if mean > 0.4 && mean < 0.6 && std_dev > 0.15 {
        final_alpha = (final_alpha + 0.1).min(0.7);
    }

    ScrimResult {
        polarity,
        // Round to 2 decimal places for clean UI handling.
        alpha: (final_alpha * 100.0).round() / 100.0,
    }
}

#[cfg(test)]
mod tests {
    use super::super::glcm::calculate_glcm;
    use super::analyze_region;
    use super::analyze_region_with_entropy;
    use image::{Rgba, RgbaImage};

    #[test]
    fn analyze_region_uses_glcm_entropy() {
        let mut checkerboard = RgbaImage::new(8, 8);
        let mut stripes = RgbaImage::new(8, 8);
        for y in 0..8 {
            for x in 0..8 {
                let checker_value = if (x + y) % 2 == 0 { 0 } else { 255 };
                let stripe_value = if x < 4 { 0 } else { 255 };
                checkerboard.put_pixel(
                    x,
                    y,
                    Rgba([checker_value, checker_value, checker_value, 255]),
                );
                stripes.put_pixel(x, y, Rgba([stripe_value, stripe_value, stripe_value, 255]));
            }
        }

        let analysis = analyze_region(&stripes, 4).unwrap();
        assert_eq!(analysis.entropy, calculate_glcm(&stripes).entropy);
        assert!(calculate_glcm(&stripes).entropy > calculate_glcm(&checkerboard).entropy);
    }

    #[test]
    fn analyze_region_with_entropy_uses_supplied_entropy() {
        let img = RgbaImage::from_pixel(2, 2, Rgba([100, 100, 100, 255]));
        let analysis = analyze_region_with_entropy(&img, 4, 123.0).unwrap();
        assert_eq!(analysis.entropy, 123.0);
    }
}
