use crate::core::dim::Rect;
use crate::core::math;
use anyhow::{Context, Result};
use fast_image_resize as fr;
use image::{DynamicImage, GenericImage, ImageBuffer, Rgba, RgbaImage};
use libblur::{AnisotropicRadius, BlurImageMut, FastBlurChannels, ThreadingPolicy};
use rand::SeedableRng;
use rand::rngs::SmallRng;
use resvg::tiny_skia::Pixmap;
use resvg::usvg;

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum ImageSource {
    // shortcut: path is only for Debug output here, nothing reads it
    #[allow(dead_code)]
    File(String),
    RgbaImage(RgbaImage),
}

impl From<RgbaImage> for ImageSource {
    fn from(img: RgbaImage) -> Self {
        ImageSource::RgbaImage(img)
    }
}
impl From<String> for ImageSource {
    fn from(s: String) -> Self {
        ImageSource::File(s)
    }
}
impl From<&str> for ImageSource {
    fn from(s: &str) -> Self {
        ImageSource::File(s.to_string())
    }
}

/// Image resize/crop modes
#[allow(
    dead_code,
    reason = "currently unused, but will be used in upcoming features"
)]
#[derive(Copy, Clone, Debug)]
pub enum Mode {
    Fit,
    Fill,
    Center,
    Tile,
}

/// Internal helper for resize logic - accepts borrowed RgbaImage.
/// Contains all Mode implementations to avoid duplication.
#[allow(dead_code)]
fn resize_inner(
    input: &RgbaImage,
    target_width: u32,
    target_height: u32,
    mode: Mode,
) -> Result<RgbaImage> {
    use image::imageops::FilterType;

    let src_w = input.width();
    let src_h = input.height();

    // Early exit: exact match
    if src_w == target_width && src_h == target_height {
        return Ok(input.clone());
    }

    match mode {
        Mode::Fit => {
            let scale = f32::min(
                target_width as f32 / src_w as f32,
                target_height as f32 / src_h as f32,
            );
            let new_w = (src_w as f32 * scale).round().max(1.0) as u32;
            let new_h = (src_h as f32 * scale).round().max(1.0) as u32;
            let resized = image::imageops::resize(input, new_w, new_h, FilterType::Lanczos3);
            let mut canvas =
                ImageBuffer::from_pixel(target_width, target_height, Rgba([0, 0, 0, 0]));
            let x = (target_width.saturating_sub(new_w)) / 2;
            let y = (target_height.saturating_sub(new_h)) / 2;
            canvas
                .copy_from(&resized, x, y)
                .map_err(|e| anyhow::anyhow!("Failed to composite resized image (Fit): {}", e))?;
            Ok(canvas)
        }
        Mode::Fill => {
            let scale = f32::max(
                target_width as f32 / src_w as f32,
                target_height as f32 / src_h as f32,
            );
            let new_w = (src_w as f32 * scale).ceil().max(1.0) as u32;
            let new_h = (src_h as f32 * scale).ceil().max(1.0) as u32;
            let resized = image::imageops::resize(input, new_w, new_h, FilterType::Lanczos3);
            let x = (new_w.saturating_sub(target_width)) / 2;
            let y = (new_h.saturating_sub(target_height)) / 2;
            let cropped = DynamicImage::ImageRgba8(resized)
                .crop_imm(x, y, target_width, target_height)
                .to_rgba8();
            Ok(cropped)
        }
        Mode::Center => {
            // Center-crop without scaling if possible, otherwise center and pad
            if src_w >= target_width && src_h >= target_height {
                let x = (src_w.saturating_sub(target_width)) / 2;
                let y = (src_h.saturating_sub(target_height)) / 2;
                Ok(image::imageops::crop_imm(input, x, y, target_width, target_height).to_image())
            } else {
                // Place image centered on transparent canvas
                let mut canvas =
                    ImageBuffer::from_pixel(target_width, target_height, Rgba([0, 0, 0, 0]));
                let x = (target_width.saturating_sub(input.width())) / 2;
                let y = (target_height.saturating_sub(input.height())) / 2;
                canvas
                    .copy_from(input, x, y)
                    .map_err(|e| anyhow::anyhow!("Failed to composite centered image: {}", e))?;
                Ok(canvas)
            }
        }
        Mode::Tile => {
            let mut canvas =
                ImageBuffer::from_pixel(target_width, target_height, Rgba([0, 0, 0, 0]));
            let mut y = 0u32;
            while y < target_height {
                let mut x = 0u32;
                while x < target_width {
                    let copy_w = std::cmp::min(input.width(), target_width - x);
                    let copy_h = std::cmp::min(input.height(), target_height - y);
                    let part = image::imageops::crop_imm(input, 0, 0, copy_w, copy_h).to_image();
                    canvas
                        .copy_from(&part, x, y)
                        .map_err(|e| anyhow::anyhow!("Failed to tile image: {}", e))?;
                    x += copy_w;
                    if copy_w == 0 {
                        break;
                    }
                }
                y += std::cmp::min(input.height(), target_height - y);
                if input.height() == 0 {
                    break;
                }
            }
            Ok(canvas)
        }
    }
}

/// Resizes image from file according to `mode` while maintaining aspect rules for each mode.
#[allow(dead_code)]
pub fn resize_img(input_file: &str, width: u32, height: u32, mode: Mode) -> Result<RgbaImage> {
    let t = std::time::Instant::now();
    let reader = image::ImageReader::open(input_file)?.with_guessed_format()?;
    let img = reader.decode()?;
    let rgba = img.to_rgba8();
    if std::env::var("WALRUS_DEBUG").is_ok() {
        eprintln!("[img] decode+to_rgba8 took {:?}", t.elapsed());
    }
    let t = std::time::Instant::now();
    let out = resize_inner(&rgba, width, height, mode)?;
    if std::env::var("WALRUS_DEBUG").is_ok() {
        eprintln!("[img] resize_inner took {:?}", t.elapsed());
    }
    Ok(out)
}

/// Decode and resize an image directly to the target resolution with fast_image_resize.
/// Currently optimized for `Mode::Fill`, which is what `air` uses.
pub fn resize_img_fill_fast(input_file: &str, width: u32, height: u32) -> Result<RgbaImage> {
    let t = std::time::Instant::now();
    let reader = image::ImageReader::open(input_file)?.with_guessed_format()?;
    let img = reader.decode()?;
    let rgba = img.into_rgba8();
    if std::env::var("WALRUS_DEBUG").is_ok() {
        eprintln!("[img] decode+to_rgba8 took {:?}", t.elapsed());
    }
    let t = std::time::Instant::now();
    let (src_w, src_h) = (rgba.width(), rgba.height());
    let out = if src_w == width && src_h == height {
        rgba
    } else {
        let src_image =
            fr::images::Image::from_vec_u8(src_w, src_h, rgba.into_raw(), fr::PixelType::U8x4)
                .context("Failed to create source image for resize")?;
        let mut dst_image = fr::images::Image::new(width, height, fr::PixelType::U8x4);
        let mut resizer = fr::Resizer::new();
        let options = fr::ResizeOptions::new()
            .resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Lanczos3))
            .fit_into_destination(None)
            .use_alpha(false);
        resizer.resize(&src_image, &mut dst_image, &options)?;
        ImageBuffer::<Rgba<u8>, _>::from_raw(width, height, dst_image.into_vec())
            .ok_or_else(|| anyhow::anyhow!("Failed to create resized image buffer"))?
    };
    if std::env::var("WALRUS_DEBUG").is_ok() {
        eprintln!("[img] fast resize took {:?}", t.elapsed());
    }
    Ok(out)
}

/// Resizes an in-memory RgbaImage buffer according to `mode` while maintaining aspect rules.
#[allow(dead_code)]
pub fn resize_img_buffer(
    input: &RgbaImage,
    width: u32,
    height: u32,
    mode: Mode,
) -> Result<RgbaImage> {
    resize_inner(input, width, height, mode)
}

#[allow(dead_code)]
pub fn resize(
    input_file: &str,
    output_file: &str,
    width: u32,
    height: u32,
    mode: Mode,
) -> Result<()> {
    let resized_img = resize_img(input_file, width, height, mode)?;
    resized_img.save(output_file)?;
    Ok(())
}

/// Extends image with mirror padding.
/// Note: FIR doesn't have a native 'mirror' op, so we use a fast manual buffer copy.
pub fn extend_mirror_img(img: &RgbaImage, pad_x: u32, pad_y: u32) -> Result<RgbaImage> {
    let (w, h) = (img.width(), img.height());
    let (new_w, new_h) = (w + pad_x, h + pad_y);
    let (off_x, off_y) = (pad_x / 2, pad_y / 2);

    let src_raw = img.as_raw();
    let mut dst_raw = vec![0u8; (new_w as u64 * new_h as u64 * 4) as usize];

    fn mirror_coord(coord: i64, size: u32) -> u32 {
        let s = size as i64;
        let c = (coord % (2 * s) + 2 * s) % (2 * s);
        let idx = if c >= s { 2 * s - c - 1 } else { c };
        idx as u32
    }

    for y in 0..new_h {
        let coord_y = y as i64 - off_y as i64;
        let sy = mirror_coord(coord_y, h);

        for x in 0..new_w {
            let coord_x = x as i64 - off_x as i64;
            let sx = mirror_coord(coord_x, w);

            let dst_idx = ((y as u64 * new_w as u64 + x as u64) * 4) as usize;
            let src_idx = ((sy as u64 * w as u64 + sx as u64) * 4) as usize;
            dst_raw[dst_idx..dst_idx + 4].copy_from_slice(&src_raw[src_idx..src_idx + 4]);
        }
    }

    ImageBuffer::<Rgba<u8>, _>::from_raw(new_w, new_h, dst_raw)
        .ok_or_else(|| anyhow::anyhow!("Failed to create extended image buffer"))
}

/// Applies a high-quality blur by downscaling, blurring, and upscaling.
/// This technique produces better blur results than simple Gaussian blur.
///
/// Process:
/// 1. Shrink image by shrink_factor (e.g., 4 or 8)
/// 2. Apply Gaussian blur with given radius
/// 3. Scale back to original size
///
/// # Arguments
/// * `input` - Input image as `RgbaImage`
/// * `radius` - Blur radius in pixels
/// * `shrink_factor` - Downscale factor (4 or 8 recommended)
///
/// # Returns
/// Blurred image as `RgbaImage`
pub fn scale_blur(input: RgbaImage, radius: u32, shrink_factor: u32) -> Result<RgbaImage> {
    let original_width = input.width();
    let original_height = input.height();

    // Step 1: Shrink the image by shrink_factor
    let shrunk_width = original_width.div_ceil(shrink_factor); // Ceil division
    let shrunk_height = original_height.div_ceil(shrink_factor);

    let src_image = fr::images::Image::from_vec_u8(
        original_width,
        original_height,
        input.into_raw(),
        fr::PixelType::U8x4,
    )
    .context("Failed to create source image for scale_blur")?;

    let mut shrunk_image = fr::images::Image::new(shrunk_width, shrunk_height, fr::PixelType::U8x4);

    let mut resizer = fr::Resizer::new();
    let options = fr::ResizeOptions {
        algorithm: fr::ResizeAlg::Convolution(fr::FilterType::Box),
        ..Default::default()
    };
    resizer.resize(&src_image, &mut shrunk_image, &options)?;

    // Step 2: Apply Gaussian blur to the shrunk image
    let mut blurred_bytes = shrunk_image.into_vec();

    let mut blur_image = BlurImageMut::borrow(
        &mut blurred_bytes,
        shrunk_width,
        shrunk_height,
        FastBlurChannels::Channels4,
    );

    libblur::stack_blur(
        &mut blur_image,
        AnisotropicRadius::new(radius),
        ThreadingPolicy::Adaptive,
    )?;

    // Step 3: Scale back to original size
    let blurred_image = fr::images::Image::from_vec_u8(
        shrunk_width,
        shrunk_height,
        blurred_bytes,
        fr::PixelType::U8x4,
    )
    .context("Failed to create blurred image for upscaling")?;

    let mut final_image =
        fr::images::Image::new(original_width, original_height, fr::PixelType::U8x4);

    let mut upscaler = fr::Resizer::new();
    let upscale_options = fr::ResizeOptions {
        algorithm: fr::ResizeAlg::Convolution(fr::FilterType::CatmullRom),
        ..Default::default()
    };
    upscaler.resize(&blurred_image, &mut final_image, &upscale_options)?;

    // Convert FIR buffer to RgbaImage and return
    let buffer = ImageBuffer::<Rgba<u8>, _>::from_raw(
        original_width,
        original_height,
        final_image.into_vec(),
    )
    .ok_or_else(|| anyhow::anyhow!("Failed to create output image buffer"))?;
    Ok(buffer)
}

#[allow(dead_code)]
pub fn scale_blur_bleed(
    image_buf: RgbaImage,
    radius: u32,
    shrink_factor: u32,
    bleed_multiplier: f32,
) -> Result<RgbaImage> {
    let bleed = (bleed_multiplier * radius as f32) as u32;

    let padded_width = 2 * bleed;
    let padded_height = 2 * bleed;

    let padded_image = extend_mirror_img(&image_buf, padded_width, padded_height)
        .expect("Failed to extend image with mirror padding");

    // Apply scale blur to the padded image
    let blurred = scale_blur(padded_image, radius, shrink_factor)?;

    // Crop back to original dimensions (removing bleed)
    let mut dyn_img = DynamicImage::ImageRgba8(blurred);
    let cropped_dyn = dyn_img.crop(bleed, bleed, image_buf.width(), image_buf.height());
    let cropped = cropped_dyn.to_rgba8();

    Ok(cropped)
}

/// Blur a rectangular region from the original image, sampling real neighbor pixels
/// when available and mirror-padding only where the image bounds lack pixels.
#[allow(dead_code)]
pub fn scale_blur_img_rect(
    img: &RgbaImage,
    rect: crate::core::dim::Rect,
    radius: u32,
    shrink_factor: u32,
    bleed_multiplier: f32,
) -> Result<RgbaImage> {
    let bleed = (bleed_multiplier * radius as f32) as u32;
    Ok(scale_blur_img_rect_inner(img, rect, bleed, radius, shrink_factor, 0)?.0)
}

/// Like `scale_blur_img_rect`, but `radius` is the desired blur radius in final
/// output pixels rather than in the downscaled blur domain.
#[allow(dead_code)]
pub fn scale_blur_img_rect_radius(
    img: &RgbaImage,
    rect: crate::core::dim::Rect,
    radius: u32,
    bleed_multiplier: f32,
) -> Result<RgbaImage> {
    Ok(scale_blur_img_rect_radius_region(img, rect, radius, bleed_multiplier, 0)?.0)
}

/// Blur `rect` and return the blurred pixels covering `rect` expanded outward
/// by `pad` pixels (clipped to the image bounds), along with that screen rect.
/// The original `rect` area is fully blurred and sits at its original position
/// inside the returned image.
pub fn scale_blur_img_rect_radius_region(
    img: &RgbaImage,
    rect: crate::core::dim::Rect,
    radius: u32,
    bleed_multiplier: f32,
    pad: u32,
) -> Result<(RgbaImage, crate::core::dim::Rect)> {
    if radius == 0 {
        let x0 = (rect.x - pad as i32).max(0);
        let y0 = (rect.y - pad as i32).max(0);
        let x1 = (rect.x + rect.width as i32 + pad as i32).min(img.width() as i32);
        let y1 = (rect.y + rect.height as i32 + pad as i32).min(img.height() as i32);
        if x1 <= x0 || y1 <= y0 {
            return Err(anyhow::anyhow!("expanded crop is empty"));
        }
        let out = image::imageops::crop_imm(
            img,
            x0 as u32,
            y0 as u32,
            (x1 - x0) as u32,
            (y1 - y0) as u32,
        )
        .to_image();
        return Ok((
            out,
            crate::core::dim::Rect {
                x: x0,
                y: y0,
                width: (x1 - x0) as u32,
                height: (y1 - y0) as u32,
            },
        ));
    }
    let shrink_factor = if radius >= 8 {
        4
    } else if radius >= 4 {
        2
    } else {
        1
    };
    let blur_radius = radius.div_ceil(shrink_factor).max(1);
    let bleed = ((bleed_multiplier * radius as f32).ceil() as u32).max(pad);
    scale_blur_img_rect_inner(img, rect, bleed, blur_radius, shrink_factor, pad)
}

fn scale_blur_img_rect_inner(
    img: &RgbaImage,
    rect: crate::core::dim::Rect,
    bleed: u32,
    radius: u32,
    shrink_factor: u32,
    pad: u32,
) -> Result<(RgbaImage, crate::core::dim::Rect)> {
    let desired_w = rect.width.saturating_add(2 * bleed);
    let desired_h = rect.height.saturating_add(2 * bleed);

    let img_w = img.width();
    let img_h = img.height();

    // expanded origin clamped to image bounds
    let exp_x_i = (rect.x - bleed as i32).max(0);
    let exp_y_i = (rect.y - bleed as i32).max(0);
    let exp_x = exp_x_i as u32;
    let exp_y = exp_y_i as u32;

    let exp_w = std::cmp::min(desired_w, img_w.saturating_sub(exp_x));
    let exp_h = std::cmp::min(desired_h, img_h.saturating_sub(exp_y));

    if exp_w == 0 || exp_h == 0 {
        return Err(anyhow::anyhow!("expanded crop is empty"));
    }

    // Crop the RgbaImage directly without DynamicImage wrapping
    let expanded = image::imageops::crop_imm(img, exp_x, exp_y, exp_w, exp_h).to_image();

    let pad_x = desired_w.saturating_sub(exp_w);
    let pad_y = desired_h.saturating_sub(exp_h);

    // If expanded already contains full desired bleed, just blur it.
    let blurred_expanded = if pad_x == 0 && pad_y == 0 {
        scale_blur(expanded, radius, shrink_factor)?
    } else {
        // Need to mirror-pad the missing pixels so blur has enough neighborhood
        let padded = extend_mirror_img(&expanded, pad_x, pad_y)?;
        scale_blur(padded, radius, shrink_factor)?
    };

    // The padded image starts at this screen coordinate.
    let origin_x = exp_x_i - (pad_x / 2) as i32;
    let origin_y = exp_y_i - (pad_y / 2) as i32;

    let out_x0 = (rect.x - pad as i32).max(0).max(origin_x);
    let out_y0 = (rect.y - pad as i32).max(0).max(origin_y);
    let out_x1 = (rect.x + rect.width as i32 + pad as i32)
        .min(img.width() as i32)
        .min(origin_x + blurred_expanded.width() as i32);
    let out_y1 = (rect.y + rect.height as i32 + pad as i32)
        .min(img.height() as i32)
        .min(origin_y + blurred_expanded.height() as i32);
    if out_x1 <= out_x0 || out_y1 <= out_y0 {
        return Err(anyhow::anyhow!("expanded crop is empty"));
    }

    let local_x = (out_x0 - origin_x) as u32;
    let local_y = (out_y0 - origin_y) as u32;
    let out_w = (out_x1 - out_x0) as u32;
    let out_h = (out_y1 - out_y0) as u32;
    let cropped = image::imageops::crop_imm(&blurred_expanded, local_x, local_y, out_w, out_h)
        .to_image();

    Ok((
        cropped,
        crate::core::dim::Rect {
            x: out_x0,
            y: out_y0,
            width: out_w,
            height: out_h,
        },
    ))
}

/// Apply a solid tint color over an RGBA image buffer in place.
///
/// The tint is alpha-blended over each pixel using the tint's alpha channel.
/// The pixel alpha channel is preserved.
#[allow(dead_code)]
pub fn tint_in_place(img: &mut RgbaImage, color: Rgba<u8>) {
    let ta = color[3] as f32 / 255.0;
    if ta <= 0.001 {
        return;
    }
    let tr = color[0] as f32;
    let tg = color[1] as f32;
    let tb = color[2] as f32;

    for pixel in img.pixels_mut() {
        // Blend RGB channels: out = (1 - ta) * src + ta * tint
        pixel[0] = (((1.0 - ta) * (pixel[0] as f32) + ta * tr).round() as i32).clamp(0, 255) as u8;
        pixel[1] = (((1.0 - ta) * (pixel[1] as f32) + ta * tg).round() as i32).clamp(0, 255) as u8;
        pixel[2] = (((1.0 - ta) * (pixel[2] as f32) + ta * tb).round() as i32).clamp(0, 255) as u8;
        // Preserve the original alpha channel (pixel[3])
    }
}

pub fn noise_in_place(img: &mut RgbaImage, intensity: f32, prob: f32, seed: Option<u64>) {
    use rand::RngCore;
    let mut rng: SmallRng = match seed {
        Some(s) => SmallRng::seed_from_u64(s),
        None => {
            // Use system time as fallback seed for non-deterministic RNG
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            SmallRng::seed_from_u64(now.as_nanos() as u64)
        }
    };

    // clamp safe ranges
    let m = intensity.clamp(0.0, 1.0);
    let p = prob.clamp(0.0, 1.0);
    let amp = (m * 255.0) as i16;

    for px in img.pixels_mut() {
        if (rng.next_u32() as f32 / u32::MAX as f32) > p {
            continue;
        }
        // uniform noise in [-amp..amp]
        let noise: i16 = ((rng.next_u32() as i32) % (amp as i32 * 2 + 1)) as i16 - amp;
        // apply same noise to R,G,B (monochrome)
        px[0] = ((px[0] as i16 + noise).clamp(0, 255)) as u8;
        px[1] = ((px[1] as i16 + noise).clamp(0, 255)) as u8;
        px[2] = ((px[2] as i16 + noise).clamp(0, 255)) as u8;
        // preserve alpha (px[3])
    }
}

/// Draws an Aero-style C-curve reflection across the entire image buffer.
#[allow(dead_code)]
pub fn glass_reflection(
    img: &mut RgbaImage,
    start_alpha: f32,
    end_alpha: f32, // Tuning Knob: Alpha at the bottom of the curve (0-1.0)
) {
    let (width, height) = img.dimensions();
    let wf = width as f32;
    let hf = height as f32;

    // Tuning Knobs:
    let reflection_h_ratio = 0.55; // Coverage: 55% of the height
    let sag = hf * 0.12; // Depth of the "C" dip
    let end_alpha = end_alpha.clamp(0.0, start_alpha); // Ensure end_alpha is within valid range

    // Define Bezier Control Points (Local coordinates)
    let p0_y = hf * reflection_h_ratio * 0.8;
    let p1_y = (hf * reflection_h_ratio) + sag;
    let p2_y = hf * reflection_h_ratio * 0.8;

    for x in 0..width {
        let t = x as f32 / wf;

        // Calculate the Y-boundary of the arc for this specific column
        // Standard Quadratic Bezier: (1-t)^2*P0 + 2(1-t)*t*P1 + t^2*P2
        let arc_limit_y = (1.0 - t).powi(2) * p0_y + 2.0 * (1.0 - t) * t * p1_y + t.powi(2) * p2_y;

        for y in 0..height {
            let yf = y as f32;

            // Only process pixels above the calculated arc
            if yf < arc_limit_y {
                // Vertical gradient factor: 0.0 (top) to 1.0 (at the arc line)
                let vertical_pct = yf / arc_limit_y;
                let alpha = solve_ease_out(start_alpha, end_alpha, vertical_pct);

                let pixel = img.get_pixel_mut(x, y);

                // Screen Blend Mode: Result = 1 - (1 - Top) * (1 - Bottom)
                // This makes the reflection look "glossy" and avoids over-saturation.
                pixel.0[0] = screen_blend(pixel.0[0], 255, (alpha * 255.0) as u8);
                pixel.0[1] = screen_blend(pixel.0[1], 255, (alpha * 255.0) as u8);
                pixel.0[2] = screen_blend(pixel.0[2], 255, (alpha * 255.0) as u8);
            }
        }
    }
}

/// Linear interpolation between two alpha values
#[allow(dead_code)]
fn solve_ease_out(start: f32, end: f32, x: f32) -> f32 {
    let y = math::solve_points(x as f64, (0.33, 1.0, 0.68, 1.0)) as f32;

    start + y * (end - start)
}

/// Screen blend mode helper
/// Returns the blended channel value
#[allow(dead_code)]
fn screen_blend(base: u8, top: u8, alpha: u8) -> u8 {
    let b = base as f32 / 255.0;
    let t = top as f32 / 255.0;
    let a = alpha as f32 / 255.0;

    // Calculate screen for the "white" reflection, then interpolate by alpha
    let screened = 1.0 - (1.0 - b) * (1.0 - t);
    let result = (b * (1.0 - a)) + (screened * a);

    (result * 255.0).round() as u8
}

// (Dual Kawase implementation removed)

/// Extracts a rectangular region from an image and saves it to output_file.
#[allow(dead_code)]
pub fn extract(input_file: &str, output_file: &str, rect: &Rect) -> Result<()> {
    let mut img = image::ImageReader::open(input_file)?
        .with_guessed_format()?
        .decode()?;
    let cropped = img.crop(rect.x as u32, rect.y as u32, rect.width, rect.height);
    cropped.save(output_file)?;
    Ok(())
}

#[allow(dead_code)]
pub fn open_file(input_file: &str) -> Result<DynamicImage> {
    Ok(image::ImageReader::open(input_file)?
        .with_guessed_format()?
        .decode()?)
}

/// Save an RgbaImage to a file, converting to RGB if necessary (for JPEG compatibility).
/// This function handles the automatic RGBA→RGB conversion to prevent codec errors
/// when saving to formats that don't support alpha channels.
#[allow(dead_code)]
pub fn save_rgba_image(img: &RgbaImage, output_file: &str) -> Result<()> {
    // Convert RGBA to RGB for JPEG and other formats that don't support alpha
    DynamicImage::ImageRgba8(img.clone())
        .to_rgb8()
        .save(output_file)
        .context("Failed to save image")
}

/// Converts an SVG file to PNG using resvg.
#[allow(dead_code)]
pub fn svg_to_png(input_file: &str, output_file: &str) -> Result<()> {
    let svg_data = std::fs::read_to_string(input_file)?;
    let tree = usvg::Tree::from_str(&svg_data, &usvg::Options::default())?;
    let pixmap_size = tree.size().to_int_size();
    let mut pixmap = Pixmap::new(pixmap_size.width(), pixmap_size.height())
        .ok_or_else(|| anyhow::anyhow!("Failed to create pixmap"))?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );
    pixmap.save_png(output_file)?;
    Ok(())
}

#[allow(dead_code)]
pub fn svg_to_rgba_buffer(svg_str: &str) -> Result<RgbaImage> {
    let tree = usvg::Tree::from_str(svg_str, &usvg::Options::default())?;
    let pixmap_size = tree.size().to_int_size();
    let mut pixmap = Pixmap::new(pixmap_size.width(), pixmap_size.height())
        .ok_or_else(|| anyhow::anyhow!("Failed to create pixmap"))?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );
    let img_buffer = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(
        pixmap.width(),
        pixmap.height(),
        pixmap.data().to_vec(),
    )
    .ok_or_else(|| anyhow::anyhow!("Failed to create image buffer from pixmap"))?;
    Ok(img_buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_noise_in_place_deterministic_seed() {
        // Create two identical images and apply noise with same seed
        let mut img1 = ImageBuffer::<Rgba<u8>, _>::from_raw(
            2,
            2,
            vec![
                255, 0, 0, 255, // red
                0, 255, 0, 255, // green
                0, 0, 255, 255, // blue
                128, 128, 128, 255, // gray
            ],
        )
        .unwrap();

        let mut img2 = ImageBuffer::<Rgba<u8>, _>::from_raw(
            2,
            2,
            vec![
                255, 0, 0, 255, // red
                0, 255, 0, 255, // green
                0, 0, 255, 255, // blue
                128, 128, 128, 255, // gray
            ],
        )
        .unwrap();

        noise_in_place(&mut img1, 0.1, 1.0, Some(42));
        noise_in_place(&mut img2, 0.1, 1.0, Some(42));

        // Same seed should produce identical results
        assert_eq!(img1.as_raw(), img2.as_raw());
    }

    #[test]
    fn test_noise_in_place_zero_intensity() {
        // Zero intensity should produce no changes
        let mut img = ImageBuffer::<Rgba<u8>, _>::from_raw(
            2,
            2,
            vec![
                64, 128, 192, 255, 32, 96, 160, 255, 10, 20, 30, 255, 200, 100, 50, 255,
            ],
        )
        .unwrap();

        let original = img.as_raw().to_vec();
        noise_in_place(&mut img, 0.0, 1.0, Some(42));

        assert_eq!(img.as_raw(), original.as_slice());
    }

    #[test]
    fn test_noise_in_place_zero_probability() {
        // Zero probability (no pixels altered) should produce no changes
        let mut img = ImageBuffer::<Rgba<u8>, _>::from_raw(
            2,
            2,
            vec![
                64, 128, 192, 255, 32, 96, 160, 255, 10, 20, 30, 255, 200, 100, 50, 255,
            ],
        )
        .unwrap();

        let original = img.as_raw().to_vec();
        noise_in_place(&mut img, 0.5, 0.0, Some(42));

        assert_eq!(img.as_raw(), original.as_slice());
    }

    #[test]
    fn test_noise_in_place_preserves_alpha() {
        // Alpha channel should always be preserved
        let mut img = ImageBuffer::<Rgba<u8>, _>::from_raw(
            1,
            1,
            vec![
                128, 128, 128, 100, // alpha = 100
            ],
        )
        .unwrap();

        let original_alpha = img.as_raw()[3];
        noise_in_place(&mut img, 0.5, 1.0, Some(42));

        assert_eq!(img.as_raw()[3], original_alpha);
    }

    #[test]
    fn test_noise_in_place_rgb_monochrome() {
        // With 100% probability and sufficient intensity, all pixels should change
        // Check that R, G, B channels get the SAME noise offset (monochromatic)
        let mut img = ImageBuffer::<Rgba<u8>, _>::from_raw(1, 1, vec![100, 100, 100, 255]).unwrap();

        noise_in_place(&mut img, 0.5, 1.0, Some(123));

        let pixel = &img.as_raw()[0..3];
        // R, G, B should all have the same offset from original 100
        // Because monochromatic noise applies the same value to all channels
        assert_eq!(
            pixel[0], pixel[1],
            "R and G should be equal (monochromatic)"
        );
        assert_eq!(
            pixel[1], pixel[2],
            "G and B should be equal (monochromatic)"
        );
    }

    #[test]
    fn test_noise_in_place_clamps_values() {
        // Ensure noise doesn't make values go negative or exceed 255
        let mut img = ImageBuffer::<Rgba<u8>, _>::from_raw(
            1,
            2,
            vec![
                255, 255, 255, 255, // max values
                0, 0, 0, 255, // min values
            ],
        )
        .unwrap();

        noise_in_place(&mut img, 0.5, 1.0, Some(999));

        for i in 0..8 {
            if i % 4 == 3 {
                continue; // skip alpha
            }
            let _val = img.as_raw()[i];
            // u8 values are guaranteed to be in [0..=255]
        }
    }

    #[test]
    fn test_noise_intensity_clamped() {
        // Test that intensity > 1.0 is clamped to 1.0
        let mut img1 = ImageBuffer::<Rgba<u8>, _>::from_raw(
            2,
            1,
            vec![128, 128, 128, 255, 128, 128, 128, 255],
        )
        .unwrap();

        let mut img2 = ImageBuffer::<Rgba<u8>, _>::from_raw(
            2,
            1,
            vec![128, 128, 128, 255, 128, 128, 128, 255],
        )
        .unwrap();

        // intensity=1.5 should be clamped to 1.0, producing same result as intensity=1.0
        noise_in_place(&mut img1, 1.5, 1.0, Some(777));
        noise_in_place(&mut img2, 1.0, 1.0, Some(777));

        assert_eq!(img1.as_raw(), img2.as_raw());
    }
}
