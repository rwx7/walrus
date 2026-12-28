use image::{GenericImageView, Rgba};

const LEVELS: usize = 16;
const DISTANCE: u32 = 1;

#[derive(Debug, Clone, Default)]
pub struct GlcmStats {
    pub entropy: f32,
    pub contrast: f32,
    pub homogeneity: f32,
    pub dissimilarity: f32,
    pub correlation: f32,
}

fn luminance_level(pixel: Rgba<u8>) -> u8 {
    let r = pixel[0] as f32 / 255.0;
    let g = pixel[1] as f32 / 255.0;
    let b = pixel[2] as f32 / 255.0;
    let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    ((luminance * (LEVELS - 1) as f32).round() as u8).min((LEVELS - 1) as u8)
}

fn direction_stats(width: u32, height: u32, levels: &[u8], horizontal: bool) -> Option<GlcmStats> {
    let mut counts = vec![0u32; LEVELS * LEVELS];
    let mut total = 0u32;
    let width = width as usize;
    let height = height as usize;
    let distance = DISTANCE as usize;

    if horizontal {
        for y in 0..height {
            for x in 0..width.saturating_sub(distance) {
                let first = levels[y * width + x] as usize;
                let second = levels[y * width + x + distance] as usize;
                counts[first * LEVELS + second] += 1;
                total += 1;
            }
        }
    } else {
        for y in 0..height.saturating_sub(distance) {
            for x in 0..width {
                let first = levels[y * width + x] as usize;
                let second = levels[(y + distance) * width + x] as usize;
                counts[first * LEVELS + second] += 1;
                total += 1;
            }
        }
    }

    if total == 0 {
        return None;
    }

    let total_f = total as f64;
    let mut entropy = 0.0;
    let mut contrast = 0.0;
    let mut homogeneity = 0.0;
    let mut dissimilarity = 0.0;
    let mut mean_first = 0.0;
    let mut mean_second = 0.0;

    for first in 0..LEVELS {
        for second in 0..LEVELS {
            let count = counts[first * LEVELS + second];
            if count == 0 {
                continue;
            }
            let probability = count as f64 / total_f;
            let difference = first as f64 - second as f64;
            entropy -= probability * probability.log2();
            contrast += difference * difference * probability;
            homogeneity += probability / (1.0 + difference.abs());
            dissimilarity += difference.abs() * probability;
            mean_first += first as f64 * probability;
            mean_second += second as f64 * probability;
        }
    }

    let mut variance_first = 0.0;
    let mut variance_second = 0.0;
    let mut covariance = 0.0;
    for first in 0..LEVELS {
        for second in 0..LEVELS {
            let count = counts[first * LEVELS + second];
            if count == 0 {
                continue;
            }
            let probability = count as f64 / total_f;
            let first_delta = first as f64 - mean_first;
            let second_delta = second as f64 - mean_second;
            variance_first += first_delta * first_delta * probability;
            variance_second += second_delta * second_delta * probability;
            covariance += first_delta * second_delta * probability;
        }
    }

    let correlation = if variance_first > 0.0 && variance_second > 0.0 {
        covariance / (variance_first * variance_second).sqrt()
    } else {
        0.0
    };
    let max_entropy = 2.0 * (LEVELS as f64).log2();

    Some(GlcmStats {
        entropy: (entropy / max_entropy * 100.0) as f32,
        contrast: contrast as f32,
        homogeneity: homogeneity as f32,
        dissimilarity: dissimilarity as f32,
        correlation: correlation as f32,
    })
}

fn average(first: GlcmStats, second: GlcmStats) -> GlcmStats {
    GlcmStats {
        entropy: (first.entropy + second.entropy) / 2.0,
        contrast: (first.contrast + second.contrast) / 2.0,
        homogeneity: (first.homogeneity + second.homogeneity) / 2.0,
        dissimilarity: (first.dissimilarity + second.dissimilarity) / 2.0,
        correlation: (first.correlation + second.correlation) / 2.0,
    }
}

pub fn calculate_glcm<I>(img: &I) -> GlcmStats
where
    I: GenericImageView<Pixel = Rgba<u8>>,
{
    let levels: Vec<u8> = img
        .pixels()
        .map(|(_, _, pixel)| luminance_level(pixel))
        .collect();
    let width = img.width();
    let height = img.height();
    match (
        direction_stats(width, height, &levels, true),
        direction_stats(width, height, &levels, false),
    ) {
        (Some(horizontal), Some(vertical)) => average(horizontal, vertical),
        (Some(horizontal), None) => horizontal,
        (None, Some(vertical)) => vertical,
        (None, None) => GlcmStats::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::{GlcmStats, calculate_glcm};
    use image::{Rgba, RgbaImage};

    #[test]
    fn glcm_uniform_and_tiny_images() {
        let uniform = RgbaImage::from_pixel(4, 4, Rgba([100, 100, 100, 255]));
        let stats: GlcmStats = calculate_glcm(&uniform);
        assert_eq!(stats.entropy, 0.0);
        assert_eq!(stats.contrast, 0.0);
        assert_eq!(stats.homogeneity, 1.0);

        let tiny = RgbaImage::from_pixel(1, 1, Rgba([100, 100, 100, 255]));
        let tiny_stats = calculate_glcm(&tiny);
        assert_eq!(tiny_stats.entropy, 0.0);
    }

    #[test]
    fn glcm_distinguishes_spatial_texture() {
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

        let checker_stats = calculate_glcm(&checkerboard);
        let stripe_stats = calculate_glcm(&stripes);
        assert!((checker_stats.entropy - stripe_stats.entropy).abs() > 0.001);
        assert!(stripe_stats.entropy > checker_stats.entropy);
    }

    #[test]
    fn glcm_known_values() {
        let mut pair = RgbaImage::new(2, 1);
        pair.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        pair.put_pixel(1, 0, Rgba([255, 255, 255, 255]));
        let stats = calculate_glcm(&pair);
        assert_eq!(stats.entropy, 0.0);
        assert_eq!(stats.contrast, 225.0);
        assert!((stats.homogeneity - 1.0 / 16.0).abs() < 0.0001);
        assert_eq!(stats.dissimilarity, 15.0);
        assert_eq!(stats.correlation, 0.0);

        let mut checkerboard = RgbaImage::new(2, 2);
        checkerboard.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        checkerboard.put_pixel(1, 0, Rgba([255, 255, 255, 255]));
        checkerboard.put_pixel(0, 1, Rgba([255, 255, 255, 255]));
        checkerboard.put_pixel(1, 1, Rgba([0, 0, 0, 255]));
        let stats = calculate_glcm(&checkerboard);
        assert!((stats.entropy - 12.5).abs() < 0.001);
    }
}
