use super::{RegionAnalysis, ScrimPolarity, analyze_region};
use crate::core::dim::Rect;
use crate::core::image::{noise_in_place, scale_blur_img_rect, tint_in_place};
use anyhow::{Context, Result, anyhow};
use image::{Rgba, RgbaImage};

#[derive(Debug, Clone)]
pub struct AreaSpec {
    pub name: String,
    pub spec: String,
}

#[derive(Debug)]
#[allow(dead_code)]
pub struct AreaAnalysis {
    pub name: String,
    pub spec: String,
    pub rect: Rect,
    pub analysis: RegionAnalysis,
}

#[derive(Debug, Clone)]
pub struct AreaOptions {
    pub blur_radius: u32,
    pub noise_intensity: f32,
    pub noise_probability: f32,
    pub noise_seed: u64,
    pub entropy_threshold: f32,
    pub feather_width: u32,
    pub scrim_enabled: bool,
}

pub fn is_valid_region_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic() && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn parse_area_spec(input: &str) -> Result<AreaSpec> {
    let (name, spec) = input
        .split_once('=')
        .ok_or_else(|| anyhow!("Invalid area format: {}", input))?;
    if !is_valid_region_name(name) {
        return Err(anyhow!("Invalid area name: {}", name));
    }
    if spec.is_empty() {
        return Err(anyhow!("Invalid area spec: {}", spec));
    }
    Ok(AreaSpec {
        name: name.to_string(),
        spec: spec.to_string(),
    })
}

fn clamped_rect(rect: Rect, image_width: u32, image_height: u32) -> Option<Rect> {
    if image_width == 0 || image_height == 0 || rect.width == 0 || rect.height == 0 {
        return None;
    }
    let x = rect.x.max(0);
    let y = rect.y.max(0);
    if x >= image_width as i32 || y >= image_height as i32 {
        return None;
    }
    let width = rect.width.min(image_width - x as u32);
    let height = rect.height.min(image_height - y as u32);
    if width == 0 || height == 0 {
        return None;
    }
    Some(Rect {
        x,
        y,
        width,
        height,
    })
}

pub fn resolve_area_rect(img: &RgbaImage, input: &str) -> Result<Option<(AreaSpec, Rect)>> {
    let area = parse_area_spec(input)?;
    let rect = Rect::from_percentage_str(&area.spec, img.width(), img.height())
        .ok_or_else(|| anyhow!("Invalid area spec: {}", area.spec))?;
    let Some(rect) = clamped_rect(rect, img.width(), img.height()) else {
        return Ok(None);
    };
    Ok(Some((area, rect)))
}

#[allow(dead_code)]
pub fn analyze_area(
    img: &RgbaImage,
    input: &str,
    num_colors: usize,
) -> Result<Option<AreaAnalysis>> {
    let Some((area, rect)) = resolve_area_rect(img, input)? else {
        return Ok(None);
    };
    let section =
        image::imageops::crop_imm(img, rect.x as u32, rect.y as u32, rect.width, rect.height)
            .to_image();
    let analysis = analyze_region(&section, num_colors)
        .with_context(|| format!("Analysis failed for area {}", area.name))?;
    Ok(Some(AreaAnalysis {
        name: area.name,
        spec: area.spec,
        rect,
        analysis,
    }))
}

#[allow(dead_code)]
pub fn scrim_needed(entropy: f32, scrim_alpha: f32, threshold: f32) -> bool {
    entropy >= threshold && scrim_alpha > 0.0
}

#[allow(dead_code)]
pub fn composite_area(
    source: &RgbaImage,
    output: &mut RgbaImage,
    area: &AreaAnalysis,
    options: &AreaOptions,
) -> Result<bool> {
    // The helper owns the entropy gate: below the threshold the area is
    // preserved exactly, for both callers. This replaces the caller’s
    // pre-check and keeps blur, feather, and scrim decisions in one place.
    if area.analysis.entropy < options.entropy_threshold {
        return Ok(false);
    }
    let Some(rect) = clamped_rect(area.rect, source.width(), source.height()) else {
        return Ok(false);
    };
    let x = rect.x as u32;
    let y = rect.y as u32;
    if x >= output.width() || y >= output.height() {
        return Ok(false);
    }
    let output_width = rect.width.min(output.width() - x);
    let output_height = rect.height.min(output.height() - y);
    if output_width == 0 || output_height == 0 {
        return Ok(false);
    }

    let mut processed = if options.blur_radius > 0 && rect.width > 1 && rect.height > 1 {
        scale_blur_img_rect(source, rect, options.blur_radius, 4, 1.5)?
    } else {
        image::imageops::crop_imm(source, x, y, rect.width, rect.height).to_image()
    };
    if processed.width() < rect.width || processed.height() < rect.height {
        return Err(anyhow!("Blurred area is smaller than requested"));
    }
    processed = image::imageops::crop_imm(&processed, 0, 0, output_width, output_height).to_image();

    if options.noise_intensity > 0.0 && options.noise_probability > 0.0 {
        noise_in_place(
            &mut processed,
            options.noise_intensity,
            options.noise_probability,
            Some(options.noise_seed),
        );
    }

    let mut scrim_applied = options.scrim_enabled
        && scrim_needed(
            area.analysis.entropy,
            area.analysis.scrim.alpha,
            options.entropy_threshold,
        );
    if scrim_applied {
        let alpha = (area.analysis.scrim.alpha.clamp(0.0, 1.0) * 255.0) as u8;
        if alpha == 0 {
            scrim_applied = false;
        } else {
            let color = match area.analysis.scrim.polarity {
                ScrimPolarity::Black => Rgba([0, 0, 0, alpha]),
                ScrimPolarity::White => Rgba([255, 255, 255, alpha]),
            };
            tint_in_place(&mut processed, color);
        }
    }

    let any_visible = composite_rect(
        output,
        source.width(),
        source.height(),
        rect,
        &processed,
        options.feather_width,
    )?;
    Ok(scrim_applied && any_visible)
}

/// Blend an already-processed crop into `output` with the existing feathered
/// boundary behavior. `processed` only needs to cover the intersection of
/// `rect` with `output`.
pub fn composite_rect(
    output: &mut RgbaImage,
    source_width: u32,
    source_height: u32,
    rect: Rect,
    processed: &RgbaImage,
    feather_width: u32,
) -> Result<bool> {
    let x = rect.x.max(0) as u32;
    let y = rect.y.max(0) as u32;
    if x >= output.width() || y >= output.height() {
        return Ok(false);
    }
    let output_width = rect.width.min(output.width() - x);
    let output_height = rect.height.min(output.height() - y);
    if output_width == 0 || output_height == 0 {
        return Ok(false);
    }
    if processed.width() < output_width || processed.height() < output_height {
        return Err(anyhow!("Processed area is smaller than requested"));
    }

    let feather = feather_width.min(rect.width).min(rect.height);
    let left_screen = rect.x == 0;
    let top_screen = rect.y == 0;
    let right_screen = x + rect.width == source_width;
    let bottom_screen = y + rect.height == source_height;
    let mut any_visible = false;

    for local_y in 0..output_height {
        for local_x in 0..output_width {
            let mut mask = 1.0_f32;
            if feather > 0 {
                if !left_screen {
                    mask = mask.min((local_x as f32 / feather as f32).min(1.0));
                }
                if !right_screen {
                    let distance = rect.width.saturating_sub(local_x + 1);
                    mask = mask.min((distance as f32 / feather as f32).min(1.0));
                }
                if !top_screen {
                    mask = mask.min((local_y as f32 / feather as f32).min(1.0));
                }
                if !bottom_screen {
                    let distance = rect.height.saturating_sub(local_y + 1);
                    mask = mask.min((distance as f32 / feather as f32).min(1.0));
                }
            }
            if mask > 0.0 {
                any_visible = true;
            }
            let processed_pixel = processed.get_pixel(local_x, local_y);
            let output_pixel = output.get_pixel_mut(x + local_x, y + local_y);
            for channel in 0..4 {
                output_pixel[channel] = (processed_pixel[channel] as f32 * mask
                    + output_pixel[channel] as f32 * (1.0 - mask))
                    .round() as u8;
            }
        }
    }

    Ok(any_visible)
}

/// Blend a blurred region into `output`, keeping the original `area` fully
/// blurred and fading outward over `feather_width` pixels beyond its edges.
/// `processed` covers `processed_rect` in screen coordinates.
pub fn composite_blurred_rect(
    output: &mut RgbaImage,
    area: Rect,
    processed: &RgbaImage,
    processed_rect: Rect,
    feather_width: u32,
) -> Result<bool> {
    if processed.width() != processed_rect.width
        || processed.height() != processed_rect.height
    {
        return Err(anyhow!("Processed blur region does not match its rect"));
    }

    fn outward_distance(coord: i32, start: i32, len: u32) -> f32 {
        let end = start + len as i32;
        if coord < start {
            (start - coord) as f32
        } else if coord >= end {
            (coord - end + 1) as f32
        } else {
            0.0
        }
    }

    let feather = feather_width as f32;
    let mut any_visible = false;
    for local_y in 0..processed.height() {
        let screen_y = processed_rect.y + local_y as i32;
        if screen_y < 0 || screen_y >= output.height() as i32 {
            continue;
        }
        let dy = outward_distance(screen_y, area.y, area.height);
        for local_x in 0..processed.width() {
            let screen_x = processed_rect.x + local_x as i32;
            if screen_x < 0 || screen_x >= output.width() as i32 {
                continue;
            }
            let dx = outward_distance(screen_x, area.x, area.width);
            let mask = if feather <= 0.0 {
                if dx == 0.0 && dy == 0.0 { 1.0 } else { 0.0 }
            } else {
                let distance = (dx * dx + dy * dy).sqrt();
                (1.0 - distance / feather).clamp(0.0, 1.0)
            };
            if mask <= 0.0 {
                continue;
            }
            any_visible = true;
            let processed_pixel = processed.get_pixel(local_x, local_y);
            let output_pixel = output.get_pixel_mut(screen_x as u32, screen_y as u32);
            for channel in 0..4 {
                output_pixel[channel] = (processed_pixel[channel] as f32 * mask
                    + output_pixel[channel] as f32 * (1.0 - mask))
                    .round() as u8;
            }
        }
    }

    Ok(any_visible)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn options() -> AreaOptions {
        AreaOptions {
            blur_radius: 0,
            noise_intensity: 0.0,
            noise_probability: 0.0,
            noise_seed: 0,
            entropy_threshold: 40.0,
            feather_width: 0,
            scrim_enabled: true,
        }
    }

    fn varied_image() -> RgbaImage {
        let mut img = RgbaImage::new(8, 8);
        for y in 0..8 {
            for x in 0..8 {
                let value = ((y * 8 + x) * 4) as u8;
                img.put_pixel(x, y, Rgba([value, value, value, 255]));
            }
        }
        img
    }

    #[test]
    fn parses_metasize_area_spec() {
        let area = parse_area_spec("top=0,0,100%,30").unwrap();
        assert_eq!(area.name, "top");
        assert_eq!(area.spec, "0,0,100%,30");
    }

    #[test]
    fn scrim_threshold_requires_visible_alpha() {
        assert!(!scrim_needed(80.0, 0.0, 40.0));
        assert!(scrim_needed(40.0, 0.2, 40.0));
    }

    #[test]
    fn zero_alpha_scrim_is_not_applied() {
        let source = varied_image();
        let mut area = analyze_area(&source, "top=0,0,100%,100%", 4)
            .unwrap()
            .unwrap();
        area.analysis.scrim.alpha = 0.0;
        let mut output = source.clone();
        let applied = composite_area(&source, &mut output, &area, &options()).unwrap();
        assert!(!applied);
        assert_eq!(output, source);
    }

    #[test]
    fn uniform_area_does_not_apply_scrim() {
        let source = RgbaImage::from_pixel(8, 8, Rgba([90, 110, 130, 255]));
        let area = analyze_area(&source, "top=0,0,100%,100%", 4)
            .unwrap()
            .unwrap();
        assert_eq!(area.analysis.entropy, 0.0);
        let mut output = source.clone();
        let applied = composite_area(&source, &mut output, &area, &options()).unwrap();
        assert!(!applied);
        assert_eq!(output, source);
    }

    #[test]
    fn below_threshold_preserves_source_even_with_blur_and_scrim() {
        let mut source = RgbaImage::new(8, 8);
        for y in 0..8 {
            for x in 0..8 {
                let value = if x < 4 { 0 } else { 255 };
                source.put_pixel(x, y, Rgba([value, value, value, 255]));
            }
        }
        let area = analyze_area(&source, "top=0,0,100%,100%", 4)
            .unwrap()
            .unwrap();
        assert!(area.analysis.entropy < 40.0);
        let mut opts = options();
        opts.blur_radius = 2;
        opts.feather_width = 0;
        let mut output = source.clone();
        assert!(!composite_area(&source, &mut output, &area, &opts).unwrap());
        assert_eq!(output, source);
    }

    #[test]
    fn high_entropy_area_applies_scrim() {
        let source = varied_image();
        let area = analyze_area(&source, "top=0,0,100%,100%", 4)
            .unwrap()
            .unwrap();
        assert!(area.analysis.entropy >= 40.0);
        let mut output = source.clone();
        let applied = composite_area(&source, &mut output, &area, &options()).unwrap();
        assert!(applied);
        assert!(output.pixels().zip(source.pixels()).any(|(a, b)| a != b));
    }

    #[test]
    fn empty_area_returns_none() {
        let source = varied_image();
        assert!(analyze_area(&source, "top=0,0,0,2", 4).unwrap().is_none());
        assert!(
            analyze_area(&source, "top=100,100,2,2", 4)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn feather_preserves_screen_edge() {
        let source = varied_image();
        let area = analyze_area(&source, "top=0,0,100%,50%", 4)
            .unwrap()
            .unwrap();
        let mut opts = options();
        opts.feather_width = 4;
        let mut output = source.clone();
        assert!(composite_area(&source, &mut output, &area, &opts).unwrap());

        let mut expected = image::imageops::crop_imm(&source, 0, 0, 8, 4).to_image();
        let alpha = (area.analysis.scrim.alpha * 255.0) as u8;
        let color = match area.analysis.scrim.polarity {
            ScrimPolarity::Black => Rgba([0, 0, 0, alpha]),
            ScrimPolarity::White => Rgba([255, 255, 255, alpha]),
        };
        crate::core::image::tint_in_place(&mut expected, color);
        assert_eq!(output.get_pixel(0, 0), expected.get_pixel(0, 0));
        assert_eq!(output.get_pixel(0, 3), source.get_pixel(0, 3));
    }

    #[test]
    fn tiny_area_does_not_panic() {
        let source = RgbaImage::from_pixel(2, 2, Rgba([100, 100, 100, 255]));
        let area = analyze_area(&source, "top=0,0,100%,100%", 4)
            .unwrap()
            .unwrap();
        let mut opts = options();
        opts.feather_width = 12;
        let mut output = source.clone();
        composite_area(&source, &mut output, &area, &opts).unwrap();
        assert_eq!(output.dimensions(), (2, 2));
    }

    #[test]
    fn blurred_composite_feathers_outward_and_clips() {
        let mut output = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 255]));
        let processed = RgbaImage::from_pixel(8, 8, Rgba([255, 255, 255, 255]));
        let area = Rect {
            x: 2,
            y: 2,
            width: 4,
            height: 4,
        };
        let processed_rect = Rect {
            x: 0,
            y: 0,
            width: 8,
            height: 8,
        };
        assert!(
            composite_blurred_rect(&mut output, area, &processed, processed_rect, 2).unwrap()
        );
        assert_eq!(output.get_pixel(4, 4)[0], 255);
        assert_eq!(output.get_pixel(1, 4)[0], 128);
        let corner = output.get_pixel(1, 1)[0];
        assert!(corner > 0 && corner < 128, "corner feather was {corner}");
        assert_eq!(output.get_pixel(0, 4)[0], 0);
        assert_eq!(output.get_pixel(0, 0)[0], 0);
    }

    #[test]
    fn valid_area_names_are_accepted() {
        assert!(is_valid_region_name("top_left"));
        assert!(is_valid_region_name("A1"));
        assert!(is_valid_region_name("a"));
        assert!(!is_valid_region_name("1start"));
        assert!(!is_valid_region_name("bad-name"));
        assert!(!is_valid_region_name("has space"));
        assert!(!is_valid_region_name(""));
    }

    #[test]
    fn invalid_area_names_are_rejected_by_parse() {
        assert!(parse_area_spec("1start=0,0,10%,10%").is_err());
        assert!(parse_area_spec("bad-name=0,0,10%,10%").is_err());
        assert!(parse_area_spec("=0,0,10%,10%").is_err());
    }
}
