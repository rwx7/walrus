use anyhow::Context;
use image::{ImageBuffer, Rgba, RgbaImage};
use mcu_material_color::Hct;
use std::collections::HashSet;
use std::io::Write;
use std::sync::Mutex;

use crate::config::{Band, ResolvedAiroConfig, UserAiroConfig};
use crate::core;
use crate::core::color::str_to_rgba;
use crate::core::dim::Rect;
use crate::core::image::{self as core_image, ImageSource};
use crate::core::os::{expand, run_cmd};
use anyhow::Result;
use clap::Args;

// Local timing macro used for lightweight profiling in CLI commands
macro_rules! time {
    ($msg:expr, $code:block) => {{
        let start = std::time::Instant::now();
        let result = $code;
        let duration = start.elapsed();
        println!("{}: {} ms", $msg, duration.as_millis());
        std::io::stdout().flush().ok();
        result
    }};
}

#[derive(Clone, Debug, Args)]
pub struct AiroArgs {
    /// Input image file
    pub input: String,

    /// Output image file
    pub output: String,

    /// Mode (dark or light)
    #[clap(long, default_value = "dark")]
    pub mode: String,

    /// Size of the final image (e.g. 2560x1440)
    #[clap(long, required = true)]
    pub size: String,

    /// Bar rectangle (x,y,width,height)
    #[clap(long, required = true)]
    pub bar: String,

    // Save heavy blurred image. Use as lock screen.
    #[clap(long, default_value = "")]
    pub output_blurred: String,

    // Save bar separately, and DO NOT burn into image. Can use bar background.
    #[clap(long, default_value = "")]
    pub output_bar: String,

    /// Internal Airo configuration (not a CLI argument)
    #[clap(skip)]
    pub config: Option<UserAiroConfig>,
}

#[derive(Clone, Debug)]
struct BlurBarsArgs {
    input: ImageSource,
    bar_rect: Rect,
    config: ResolvedAiroConfig,
    is_debug: bool,
    output_blurred: String,
}

/// Result of blur step: (heavy_blurred_image, light_blurred_image)
struct BlurResult {
    heavy_blurred: ImageSource,
    light_blurred: RgbaImage,
}

/// Blur the bar area
fn step_blur_bars(is_enabled: bool, args: BlurBarsArgs) -> Result<BlurResult> {
    let config = args.config;
    let img = load_image_source(&args.input)?;

    if !is_enabled {
        // Return blank/passthrough images (create two separate allocations rather than clone)
        return Ok(BlurResult {
            heavy_blurred: ImageSource::RgbaImage(RgbaImage::new(
                args.bar_rect.width,
                args.bar_rect.height,
            )),
            light_blurred: RgbaImage::new(args.bar_rect.width, args.bar_rect.height),
        });
    }

    // Light blur: use helper that expands, pads if needed, blurs, and returns bar-sized image
    // if the light_radius < 2, then we don't need to blur
    let lightly_blurred_bar = if config.blur.light_radius < 1 {
        image::imageops::crop(
            &mut img.clone(),
            args.bar_rect.x.try_into().unwrap(),
            args.bar_rect.y.try_into().unwrap(),
            args.bar_rect.width.try_into().unwrap(),
            args.bar_rect.height.try_into().unwrap(),
        )
        .to_image()
    } else {
        core_image::scale_blur_img_rect(
            img,
            args.bar_rect,
            config.blur.light_radius,
            config.blur.light_shrink_factor,
            config.blur.bleed_multiplier,
        )?
    };

    // Store light blurred for return
    let light_blurred = lightly_blurred_bar.clone();

    // Heavy blur: determine bar source based on output_blurred
    let heavy_blurred = if args.output_blurred.is_empty() {
        // Original logic: blur bar region only
        let blurred_bar = core_image::scale_blur_img_rect(
            img,
            args.bar_rect,
            config.blur.heavy_radius,
            config.blur.heavy_shrink_factor,
            config.blur.bleed_multiplier,
        )?;
        save_or_memory(blurred_bar, "02_bar_blurred.png", args.is_debug)?
    } else {
        // Blur the full image and save it, then extract the bar region in-memory
        let full_blurred = core_image::scale_blur(
            img.clone(),
            config.blur.heavy_radius,
            config.blur.heavy_shrink_factor,
        )?;
        let blurred_file = args.output_blurred;
        core_image::save_rgba_image(&full_blurred, &blurred_file)
            .context("Failed to save full blurred image")?;

        // Extract bar region directly from RgbaImage (no disk I/O)
        let extracted_bar = image::imageops::crop_imm(
            &full_blurred,
            args.bar_rect.x as u32,
            args.bar_rect.y as u32,
            args.bar_rect.width,
            args.bar_rect.height,
        )
        .to_image();
        ImageSource::RgbaImage(extracted_bar)
    };

    Ok(BlurResult {
        heavy_blurred,
        light_blurred,
    })
}

// #[derive(Clone, Debug)]
// struct ExtractBarArgs {
//     input_file: String,
//     output_file: String,
//     rect: Rect,
//     config: AiroConfig,
// }
// fn step_extract_bar(is_enabled: bool, args: ExtractBarArgs) -> Result<()> {
//     if is_enabled {
//         let bleed = (args.config.bleed_multiplier * args.config.blur_radius as f32) as u32;
//         // Create adjusted rect accounting for bleed padding
//         let adjusted_rect = Rect {
//             x: args.rect.x + bleed as i32,
//             y: args.rect.y + bleed as i32,
//             width: args.rect.width,
//             height: args.rect.height,
//         };
//         core_image::extract(&args.input_file, &args.output_file, &adjusted_rect)?;
//     } else {
//         std::fs::copy(&args.input_file, &args.output_file)?;
//     }
//     Ok(())
// }

// Desaturate step removed to avoid dead code

#[derive(Clone, Debug)]
struct SaturationBoostArgs {
    input: ImageSource,
    config: ResolvedAiroConfig,
    is_debug: bool,
}
/// Boost saturation/color in the blurred bar area
fn step_saturation_boost(is_enabled: bool, args: SaturationBoostArgs) -> Result<ImageSource> {
    if !is_enabled {
        return Ok(args.input);
    }

    let img = load_image_source(&args.input)?;
    let rgba_img = img;

    let mut result = RgbaImage::new(rgba_img.width(), rgba_img.height());

    for (x, y, pixel) in rgba_img.enumerate_pixels() {
        let r = pixel[0];
        let g = pixel[1];
        let b = pixel[2];
        let a = pixel[3];

        let mut hct: Hct = crate::color::hct::from_rgba(r, g, b, a);
        let chroma_boost = if hct.chroma() > 5.0 {
            args.config.blur_saturation_boost
        } else {
            1.0 // Ignore neutrals/greys
        } as f64;

        hct.set_chroma(hct.chroma() * chroma_boost);
        let (r1, g1, b1, _a1) = crate::color::hct::to_rgba(hct);

        result.put_pixel(x, y, Rgba([r1, g1, b1, a]));
    }

    save_or_memory(result, "03_bar_saturation.png", args.is_debug)
}

#[derive(Clone, Debug)]
struct BlendWithShineArgs {
    blurred: ImageSource,
    original: ImageSource,
    mask: ImageSource,
    config: ResolvedAiroConfig,
    is_debug: bool,
}
/// Blend blurred bar with light_blurred using shine mask, then tint
fn step_blend_with_shine(is_enabled: bool, args: BlendWithShineArgs) -> Result<ImageSource> {
    if !is_enabled {
        return Ok(args.blurred);
    }

    let blurred_bar = load_image_source(&args.blurred)?;
    // this is the lightly blurred bar. users may set blur to 0 and it would be
    // the original bar, but we still want to apply the shine/tint effects, so
    // we need to load it as well
    let original_bar = load_image_source(&args.original)?;
    let mask = load_image_source(&args.mask)?;

    let width = blurred_bar.width();
    let height = blurred_bar.height();

    // Assume all images have the same dimensions
    assert_eq!(original_bar.width(), width);
    assert_eq!(original_bar.height(), height);
    assert_eq!(mask.width(), width);
    assert_eq!(mask.height(), height);

    let mut result = RgbaImage::new(width, height);

    let mut min_mask: f32 = 1.0;
    let mut max_mask: f32 = 0.0;
    // let mut sum_mask: f32 = 0.0;
    // let mut count = 0;

    for y in 0..height {
        for x in 0..width {
            let b_pixel = blurred_bar.get_pixel(x, y);
            let o_pixel = original_bar.get_pixel(x, y);
            let m_pixel = mask.get_pixel(x, y);

            // Mask image now encodes mask intensity as gray levels (RGB),
            // not in the alpha channel. Compute luminance from RGB.
            let mask = {
                let r = m_pixel[0] as f32 / 255.0;
                let g = m_pixel[1] as f32 / 255.0;
                let b = m_pixel[2] as f32 / 255.0;
                // Use Rec.709 luminance weighting for perceived brightness
                (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0)
            };
            min_mask = min_mask.min(mask);
            max_mask = max_mask.max(mask);
            // sum_mask += mask;
            // count += 1;

            // First, blend blurred and original based on mask (as before)
            let base_r = (b_pixel[0] as f32 * mask + o_pixel[0] as f32 * (1.0 - mask)) / 255.0;
            let base_g = (b_pixel[1] as f32 * mask + o_pixel[1] as f32 * (1.0 - mask)) / 255.0;
            let base_b = (b_pixel[2] as f32 * mask + o_pixel[2] as f32 * (1.0 - mask)) / 255.0;

            // Apply subtle brightening based on mask intensity
            let brighten_factor = mask * 0.08; // Very subtle brightening

            let final_r = (base_r + brighten_factor).min(1.0);
            let final_g = (base_g + brighten_factor).min(1.0);
            let final_b = (base_b + brighten_factor).min(1.0);

            let r = (final_r * 255.0).min(255.0) as u8;
            let g = (final_g * 255.0).min(255.0) as u8;
            let b = (final_b * 255.0).min(255.0) as u8;
            let a = o_pixel[3]; // Preserve original alpha

            result.put_pixel(x, y, Rgba([r, g, b, a]));
        }
    }

    // Apply tint to the result image to give it that slightly glass color.
    let tint_rgba = str_to_rgba(&args.config.tint_rgba).unwrap();
    if tint_rgba[3] > 0 {
        core_image::tint_in_place(&mut result, tint_rgba);
    }

    save_or_memory(result, "05_bar_with_shine.png", args.is_debug)
}

fn generate_band_mask(
    bands: &[Band],
    output_file: &str,
    rect: &Rect,
    config: &ResolvedAiroConfig,
) -> Result<()> {
    let radians = config.diagonal_angle.to_radians();
    let tan_theta = radians.tan();
    let show_min = config.band_show_min;
    let offset = (rect.height as f32 / tan_theta) as usize;

    let mut svg = format!(
        r#"<svg width="{}" height="{}" xmlns="http://www.w3.org/2000/svg">"#,
        rect.width, rect.height
    );
    svg.push_str(r#"<defs>"#);

    // Define gradient for each band
    for (i, band) in bands.iter().enumerate() {
        if band.width < show_min {
            continue; // Skip narrow bands for performance
        }
        let mut final_opacity = band.opacity * config.diagonal_shine_factor;
        final_opacity = final_opacity.min(1.0);

        let start_alpha = final_opacity.powf(config.gamma).clamp(0.0, 1.0);
        let end_alpha = start_alpha * 0.9;
        // let start_alpha = 1.0;
        // let end_alpha = 1.0;

        let start_color = format!("hsl(0,0%,{}%)", start_alpha * 100.0);
        let end_color = format!("hsl(0,0%,{}%)", end_alpha * 100.0);

        svg.push_str(&format!(r#"<linearGradient id="shine{}" x1="0%" y1="0%" x2="100%" y2="100%" gradientTransform="rotate({})"><stop offset="0%" style="stop-color:{}"/><stop offset="100%" style="stop-color:{}"/></linearGradient>"#, i, config.diagonal_angle - 90.0, start_color, end_color));
    }
    svg.push_str(r#"</defs>"#);

    // Base 2% white opacity layer
    //r#"<rect width="100%" height="100%" fill="rgba(255,255,255,{})"/>"#,
    let base_gray = (0.0 + config.base_opacity * 100.0) as u8;
    println!(
        "[airo.rs] Base opacity: {}% (gray {})",
        config.base_opacity * 100.0,
        base_gray
    );
    svg.push_str(&format!(
        r#"<rect width="100%" height="100%" fill="hsl(0,0%,{}%)"/>"#,
        base_gray
    ));

    use rand::Rng;
    for (i, band) in bands.iter().enumerate() {
        // Compute band position from alignment or explicit u value
        let band_x = band.compute_position(rect, config.diagonal_angle)?;

        let points = format!(
            "{},{} {},{} {},{} {},{}",
            band_x,
            0,
            (band_x + band.width as i32),
            0,
            (band_x + band.width as i32 + offset as i32),
            rect.height,
            (band_x + offset as i32),
            rect.height
        );

        // --- SVG Mask for band (no per-band striations) ---
        let mask_id = format!("bandmask{}", i);
        svg.push_str(&format!(r#"<mask id="{}">"#, mask_id));
        // Band area: white (opaque)
        svg.push_str(&format!(
            r#"<polygon points="{}" fill="white" fill-opacity="1"/>"#,
            points
        ));
        svg.push_str("</mask>");

        // --- Band polygon with mask applied ---
        svg.push_str(&format!(
            r#"<polygon points="{}" fill="url(#shine{})" mask="url(#{})"/>"#,
            points, i, mask_id
        ));
    }

    // --- Ensure at least 2 striations in wide bands (> 200px) ---
    let mut rng = rand::rng();

    // --- Global random striations across entire mask ---
    if config.striations.enabled || config.striations.frequency > 0.0 {
        let factor = (rect.width as f32 / 100f32 * config.striations.frequency) as usize;
        let num_striations = factor.min(48);
        println!(
            "[airo.rs] Generating {} global striations (frequency {})",
            num_striations, config.striations.frequency
        );

        for _ in 0..num_striations {
            let striation_width =
                rng.random_range(config.striations.width[0]..=config.striations.width[1]) as u32;

            let sx = rng.random_range(0..=(rect.width - striation_width));
            let ex = sx + striation_width;
            let striation_points = format!(
                "{},{} {},{} {},{} {},{}",
                sx,
                0,
                ex,
                0,
                ex + offset as u32,
                rect.height,
                sx + offset as u32,
                rect.height
            );

            let fill = if rng.random_bool(0.5) {
                "black"
            } else {
                "white"
            };

            let striation_opacity =
                rng.random_range(config.striations.alpha[0]..=config.striations.alpha[1]);
            svg.push_str(&format!(
                r#"<polygon points="{}" fill="{}" fill-opacity="{}"/>"#,
                striation_points, fill, striation_opacity
            ));
        }
    }

    svg.push_str(r#"</svg>"#);

    let svg_file = temp_filename("bar_shine.svg");
    std::fs::write(&svg_file, svg)?;

    if false {
        run_cmd(&["vips", "svgload", &svg_file, output_file])?;
    } else {
        core_image::svg_to_png(&svg_file, output_file)?;
    }

    Ok(())
}

#[derive(Clone, Debug)]
struct ShineMaskArgs {
    bands: Vec<Band>,
    rect: Rect,
    config: ResolvedAiroConfig,
    is_debug: bool,
}
/// Generate shine effect mask with diagonal striations
fn step_shine_mask(is_enabled: bool, args: ShineMaskArgs) -> Result<ImageSource> {
    if is_enabled {
        let output_file = temp_filename("060_bar_bands_mask.png");
        generate_band_mask(&args.bands, &output_file, &args.rect, &args.config)?;
        // Load the PNG back into memory instead of returning File variant
        let img = image::open(&output_file)
            .context("Failed to open generated band mask PNG")?
            .to_rgba8();
        save_or_memory(img, "04_shine_mask.png", args.is_debug)
    } else {
        let img = RgbaImage::new(args.rect.width, args.rect.height);
        save_or_memory(img, "04_shine_mask.png", args.is_debug)
    }
}

// Removed unused ExtractOriginalBar and Tint steps to avoid dead code.
#[derive(Clone, Debug)]
struct ApplyGlossArgs {
    input: ImageSource,
    config: ResolvedAiroConfig,
    is_debug: bool,
}
/// Apply glossy reflection/gradient effect to bar
fn step_apply_gloss(is_enabled: bool, args: ApplyGlossArgs) -> Result<ImageSource> {
    if is_enabled {
        let mut base = load_image_source(&args.input)?.clone();

        // Skip the gloss if both alpha values are 0 (allows users to disable gloss without removing config)
        if args.config.gloss.alpha[0] > 0.0 && args.config.gloss.alpha[1] > 0.0 {
            core_image::glass_reflection(
                &mut base,
                args.config.gloss.alpha[0],
                args.config.gloss.alpha[1],
            );
        }

        save_or_memory(base, "06_bar_with_gloss.png", args.is_debug)
    } else {
        Ok(args.input)
    }
}

#[derive(Clone, Debug)]
struct CompositeBarArgs {
    base: ImageSource,
    bar: ImageSource,
    rect: Rect,
    config: ResolvedAiroConfig,
    is_debug: bool,
}
fn step_composite_bar(is_enabled: bool, args: CompositeBarArgs) -> Result<ImageSource> {
    if is_enabled {
        let mut base = load_image_source(&args.base)?.clone();
        let mut bar = load_image_source(&args.bar)?.clone();

        core_image::noise_in_place(
            &mut bar,
            args.config.noise.intensity,
            args.config.noise.probability,
            Some(args.config.noise.seed),
        );

        image::imageops::overlay(&mut base, &bar, args.rect.x as i64, args.rect.y as i64);

        save_or_memory(base, "09_final_composited.png", args.is_debug)
    } else {
        Ok(args.base)
    }
}

#[derive(Clone, Debug)]
struct ApplyBevelArgs {
    input: ImageSource,
    rect: Rect,
    image_width: u32,
    image_height: u32,
    config: ResolvedAiroConfig,
    is_debug: bool,
}
/// Apply beveled outline/border effect to bar
fn step_apply_bevel(is_enabled: bool, args: ApplyBevelArgs) -> Result<ImageSource> {
    let main_alpha = core::color::str_to_srgba(&args.config.outline.highlight_rgba)
        .unwrap()
        .alpha;
    let secondary_alpha = core::color::str_to_srgba(&args.config.outline.shadow_rgba)
        .unwrap()
        .alpha;

    if is_enabled && (main_alpha > 0.0 || secondary_alpha > 0.0) {
        let outline = generate_edge_bevel(
            &args.rect,
            args.image_width,
            args.image_height,
            &args.config,
        )?;
        let base = load_image_source(&args.input)?;
        let mut result = base.clone();
        // outline is already RgbaImage, just overlay it directly
        image::imageops::overlay(&mut result, &outline, 0, 0);
        save_or_memory(result, "07_bar_with_bevel.png", args.is_debug)
    } else {
        Ok(args.input)
    }
}

fn generate_edge_bevel(
    rect: &Rect,
    image_width: u32,
    image_height: u32,
    config: &ResolvedAiroConfig,
) -> Result<RgbaImage> {
    let mut svg = format!(
        r#"<svg width="{}" height="{}" xmlns="http://www.w3.org/2000/svg" shape-rendering="crispEdges">"#,
        rect.width, rect.height
    );
    svg.push_str(r#"<defs>"#);
    svg.push_str(r#"</defs>"#);

    // Check if bar is snapped to edge
    let is_top_edge = rect.y == 0 && rect.width == image_width;
    let is_left_edge = rect.x == 0 && rect.height == image_height;

    if is_top_edge {
        // Draw top line - main border at OUTLINE_OPACITY
        svg.push_str(&format!(
            "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"1\" fill=\"{}\"/>",
            rect.width, config.outline.highlight_rgba,
        ));
        // Draw bottom line - shadow with OUTLINE_SHADOW_FACTOR opacity
        svg.push_str(&format!(
            "<rect x=\"0\" y=\"{}\" width=\"{}\" height=\"1\" fill=\"{}\"/>",
            rect.height - 1,
            rect.width,
            config.outline.shadow_rgba,
        ));
    } else if is_left_edge {
        // Draw left line - main border at OUTLINE_OPACITY
        svg.push_str(&format!(
            "<rect x=\"0\" y=\"0\" width=\"1\" height=\"{}\" fill=\"{}\"/>",
            rect.height, config.outline.highlight_rgba
        ));
        // Draw right line - shadow with OUTLINE_SHADOW_FACTOR opacity
        svg.push_str(&format!(
            "<rect x=\"{}\" y=\"0\" width=\"1\" height=\"{}\" fill=\"{}\"/>",
            rect.width - 1,
            rect.height,
            config.outline.shadow_rgba
        ));
    } else {
        // Draw full rectangle outline - main color for aero glass effect
        svg.push_str(&format!("<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\" />", rect.width, rect.height, config.outline.highlight_rgba));
    }

    svg.push_str(r#"</svg>"#);
    core_image::svg_to_rgba_buffer(&svg)
}

fn generate_rounded_rect_mask(
    width: u32,
    height: u32,
    radius: u32,
    bg_color: (u8, u8, u8),
    rect_color: (u8, u8, u8),
) -> Result<image::RgbImage> {
    let mut img: image::RgbImage = ImageBuffer::new(width, height);

    // Fill with bg_color
    for pixel in img.pixels_mut() {
        *pixel = image::Rgb([bg_color.0, bg_color.1, bg_color.2]);
    }

    // Draw rounded rectangle
    for y in 0..height {
        for x in 0..width {
            let inside = if x >= radius
                && x < width.saturating_sub(radius)
                && y >= radius
                && y < height.saturating_sub(radius)
            {
                // Center area
                true
            } else if x < radius && y < radius {
                // Top-left corner
                let dx = radius as f32 - x as f32;
                let dy = radius as f32 - y as f32;
                (dx * dx + dy * dy).sqrt() <= radius as f32
            } else if x < radius && y >= height.saturating_sub(radius) {
                // Bottom-left corner
                let dx = radius as f32 - x as f32;
                let dy = y as f32 - (height - radius) as f32;
                (dx * dx + dy * dy).sqrt() <= radius as f32
            } else if x >= width.saturating_sub(radius) && y < radius {
                // Top-right corner
                let dx = x as f32 - (width - radius) as f32;
                let dy = radius as f32 - y as f32;
                (dx * dx + dy * dy).sqrt() <= radius as f32
            } else if x >= width.saturating_sub(radius) && y >= height.saturating_sub(radius) {
                // Bottom-right corner
                let dx = x as f32 - (width - radius) as f32;
                let dy = y as f32 - (height - radius) as f32;
                (dx * dx + dy * dy).sqrt() <= radius as f32
            } else if x < radius || x >= width.saturating_sub(radius) {
                // Left or right edge
                true
            } else if y < radius || y >= height.saturating_sub(radius) {
                // Top or bottom edge
                true
            } else {
                false
            };

            if inside {
                img.put_pixel(x, y, image::Rgb([rect_color.0, rect_color.1, rect_color.2]));
            }
        }
    }

    Ok(img)
}

#[derive(Clone, Debug)]
struct ApplyCornerMaskArgs {
    input: ImageSource,
    width: u32,
    height: u32,
    config: ResolvedAiroConfig,
    is_debug: bool,
}
/// Apply rounded corners to bar
fn step_apply_corner_mask(is_enabled: bool, args: ApplyCornerMaskArgs) -> Result<ImageSource> {
    #[allow(clippy::absurd_extreme_comparisons)]
    if is_enabled && args.config.bar_corner_radius > 0 {
        let mask = generate_rounded_rect_mask(
            args.width,
            args.height,
            args.config.bar_corner_radius,
            (0, 0, 0),
            (255, 255, 255),
        )?;

        let mut bar = load_image_source(&args.input)?.clone();

        // Apply mask as alpha channel
        for (x, y, pixel) in bar.enumerate_pixels_mut() {
            let mask_pixel = mask.get_pixel(x, y);
            pixel[3] = mask_pixel[0]; // Use red channel as alpha
        }

        save_or_memory(bar, "08_bar_with_corners.png", args.is_debug)
    } else {
        Ok(args.input)
    }
}
static USED_FILENAMES: std::sync::OnceLock<Mutex<HashSet<String>>> = std::sync::OnceLock::new();

pub fn temp_filename(s: &str) -> String {
    let used = USED_FILENAMES.get_or_init(|| Mutex::new(HashSet::new()));
    let tmp_dir = expand("~/tmp/");
    let mut filename = format!("{}/tmp_{}", tmp_dir, s);
    let mut counter = 1;

    // Lock the mutex to access the set
    let mut set = used.lock().unwrap();

    while set.contains(&filename) {
        // Insert counter before extension
        let parts: Vec<&str> = s.split('.').collect();
        if parts.len() > 1 {
            let name = parts[0];
            let ext = parts[1..].join(".");
            filename = format!("{}/tmp_{}_{}.{}", tmp_dir, name, counter, ext);
        } else {
            filename = format!("{}/tmp_{}_{}", tmp_dir, s, counter);
        }
        counter += 1;
    }

    set.insert(filename.clone());
    filename
}

/// Load an RgbaImage reference from an ImageSource (must be in-memory)
fn load_image_source(source: &ImageSource) -> Result<&RgbaImage> {
    match source {
        ImageSource::File(_) => Err(anyhow::anyhow!(
            "File-backed images not supported in pipeline. Use step_resize to load file at entry point."
        )),
        ImageSource::RgbaImage(img) => Ok(img),
    }
}

/// Load a DynamicImage from an ImageSource (in-memory only, returns owned image)

/// Save an image to a temporary file if debug mode is enabled, or return in-memory variant
fn save_or_memory(img: RgbaImage, temp_name: &str, is_debug: bool) -> Result<ImageSource> {
    if is_debug {
        let temp_file = temp_filename(temp_name);
        core_image::save_rgba_image(&img, &temp_file)
            .context("Failed to save temporary debug image")?;
        Ok(ImageSource::File(temp_file))
    } else {
        Ok(ImageSource::RgbaImage(img))
    }
}

pub fn run_airo(mut args: AiroArgs, image: Option<ImageSource>) -> Result<()> {
    // if config is none, return an error
    if args.config.is_none() {
        return Err(anyhow::anyhow!("Configuration not provided"));
    }

    // check if args.config has overrides[args.mode]
    let mode_overrides = {
        let config_ref = args.config.as_ref().unwrap();
        if let Some(overrides) = &config_ref.mode_overrides {
            overrides.get(&args.mode).cloned()
        } else {
            None
        }
    };

    if let Some(mode_overrides) = mode_overrides {
        // Apply overrides to config
        args.config
            .as_mut()
            .unwrap()
            .apply_overrides(&mode_overrides);
    }

    time!("Total execution time", { run_airo_inner(args, image) })
}

fn run_airo_inner(args: AiroArgs, image: Option<ImageSource>) -> Result<()> {
    let output_file = &args.output;
    let mode_str = args.mode;

    // let size = dim::parse_dim(&args.size).ok_or(anyhow::anyhow!("Invalid size format"))?;
    // let bar_rect = dim::Rect::from_percentage_str(&args.bar, size.0, size.1)
    //     .ok_or(anyhow::anyhow!("Invalid bar format"))?;

    let mut config = args
        .config
        .ok_or(anyhow::anyhow!("Configuration not loaded"))?;

    // Apply CLI overrides for size and bar if provided
    if !args.size.is_empty() {
        config.parse_size(&args.size)?;
    }

    if !args.bar.is_empty() {
        config.parse_bar(&args.bar)?;
    }

    // Resolve user configuration to concrete configuration (parse strings, compute positions, etc.)
    let resolved_config = config.resolve()?;

    // Extract size and bar from resolved config
    let size = resolved_config.size.unwrap();
    let bar = resolved_config.bar.unwrap();
    let is_debug = resolved_config.is_debug;
    let bands = &resolved_config.bands;

    println!("Generating glass wallpaper in {} mode...", mode_str);
    if is_debug {
        println!("[debug] Intermediate files will be saved to ~/tmp/");
    }

    // Load the image: use provided image or load from args.input
    let image_to_use = if let Some(img) = image {
        img
    } else {
        // Load from file if not provided
        let loaded = core_image::open_file(&args.input)
            .context("Failed to open image from file")?
            .to_rgba8();
        ImageSource::RgbaImage(loaded)
    };

    // Thread ImageSource through the pipeline
    // Use the (pre-loaded or newly loaded) image and clone it for the background
    let mut current = time!("Preparing image...", {
        // Load and resize the image to target dimensions
        let img = load_image_source(&image_to_use)?;
        let resized =
            core_image::resize_img_buffer(&img, size.width, size.height, core_image::Mode::Fill)?;
        save_or_memory(resized, "01_base_resized.png", is_debug)?
    });

    // Clone current (the resized image) for background use
    let background = current.clone();

    // 2. Blur & Tint bar area
    let blur_result = time!("Blurring and tinting...", {
        step_blur_bars(
            true,
            BlurBarsArgs {
                input: current,
                bar_rect: bar,
                config: resolved_config.clone(),
                is_debug,
                output_blurred: args.output_blurred.clone(),
            },
        )?
    });

    current = blur_result.heavy_blurred;
    let light_blurred = ImageSource::RgbaImage(blur_result.light_blurred);

    // 3. Boost color saturation in bar
    current = time!("Boosting saturation...", {
        step_saturation_boost(
            true,
            SaturationBoostArgs {
                input: current,
                config: resolved_config.clone(),
                is_debug,
            },
        )?
    });

    // 4. Generate shine mask (diagonal striations)
    let band_mask = time!("Generating shine mask...", {
        step_shine_mask(
            true,
            ShineMaskArgs {
                bands: bands.to_vec(),
                rect: bar,
                config: resolved_config.clone(),
                is_debug,
            },
        )?
    });

    // 5. Blend blurred bars with shine effect
    current = time!("Blending with shine...", {
        step_blend_with_shine(
            true,
            BlendWithShineArgs {
                blurred: current,
                original: light_blurred,
                mask: band_mask,
                config: resolved_config.clone(),
                is_debug,
            },
        )?
    });

    // 6. Apply glossy reflection to bar
    current = time!("Applying gloss...", {
        step_apply_gloss(
            true,
            ApplyGlossArgs {
                input: current,
                config: resolved_config.clone(),
                is_debug,
            },
        )?
    });

    // 7. Apply beveled outline to bar
    current = time!("Applying bevel...", {
        step_apply_bevel(
            true,
            ApplyBevelArgs {
                input: current,
                rect: bar,
                image_width: size.width,
                image_height: size.height,
                config: resolved_config.clone(),
                is_debug,
            },
        )?
    });

    // 8. Apply rounded corners to bar
    current = time!("Applying corner mask...", {
        step_apply_corner_mask(
            false,
            ApplyCornerMaskArgs {
                input: current,
                width: bar.width,
                height: bar.height,
                config: resolved_config.clone(),
                is_debug,
            },
        )?
    });

    if args.output_bar.is_empty() {
        // 9. Composite Bar onto Background
        current = time!("Compositing bar onto background...", {
            step_composite_bar(
                true,
                CompositeBarArgs {
                    base: background,
                    bar: current,
                    rect: bar,
                    config: resolved_config.clone(),
                    is_debug,
                },
            )?
        });
    } else {
        // save bar separately and skip compositing
        time!("Saving bar image...", {
            let bar_img = load_image_source(&current)?;
            core_image::save_rgba_image(&bar_img, &args.output_bar)
                .context("Failed to save bar image")?;
        });
        current = background; // Use background as final image since bar is saved separately
    }

    // 11. Save Final Image
    time!("Saving final image...", {
        let final_img = load_image_source(&current)?;
        core_image::save_rgba_image(&final_img, output_file)
            .context("Failed to save final image")?;
    });

    println!(
        "Glass wallpaper generated: {} ({} mode)",
        output_file, mode_str
    );

    Ok(())
}
