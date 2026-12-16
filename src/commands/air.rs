//! `air` command: waybar strip + swaylock full image, one run.

use crate::commands::gen_material::build_theme_json;
use crate::core::color::str_to_rgba;
use crate::core::dim::Rect;
use crate::core::image::{self as core_image, Mode};
use crate::config::ResolvedAirConfig;
use anyhow::{anyhow, Result};
use clap::Args;
use image::{GenericImage, GenericImageView, Rgba};

#[derive(Args, Clone, Debug)]
pub struct AirArgs {
    /// Source image path
    pub input: String,

    /// Output directory (overrides config)
    #[arg(long)]
    pub output_dir: Option<String>,

    /// Target size "WxH" (overrides config)
    #[arg(long)]
    pub size: Option<String>,

    /// Mode override (e.g. "dark") (overrides config)
    #[arg(long)]
    pub mode: Option<String>,
}

macro_rules! air_phase {
    ($name:expr, $start:expr) => {
        if std::env::var("WALRUS_DEBUG").is_ok() {
            eprintln!("[air] {} took {:?}", $name, $start.elapsed());
        }
    };
}

/// Inner 80% centered crop of a WxH image (10% margin each side), clamped to >= 1px.
fn inner_80_rect(w: u32, h: u32) -> Rect {
    let x = (w / 10) as i32;
    let y = (h / 10) as i32;
    let iw = ((w * 8 / 10).max(1)).min(w.saturating_sub(w / 10));
    let ih = ((h * 8 / 10).max(1)).min(h.saturating_sub(h / 10));
    Rect { x, y, width: iw, height: ih }
}

pub fn run_air(args: AirArgs, resolved: &ResolvedAirConfig) -> Result<()> {
    let t_total = std::time::Instant::now();
    let output_dir = resolved
        .output_dir
        .clone()
        .unwrap_or_else(|| ".".to_string());
    std::fs::create_dir_all(&output_dir)
        .map_err(|e| anyhow!("Failed to create output dir '{}': {}", output_dir, e))?;

    let size = resolved.size;

    // 1. Load + resize source once (Fill)
    let t = std::time::Instant::now();
    let img = core_image::resize_img(&args.input, size.width, size.height, Mode::Fill)?;
    air_phase!("resize (decode+fill)", t);

    let strip_height = resolved.bar.height;

    // 2. Strip: base = crop of resized image (full width x bar height);
    //    regions blurred (+ noise) and pasted over base
    let t = std::time::Instant::now();
    let mut strip = image::imageops::crop_imm(&img, 0, 0, size.width, strip_height.min(size.height)).to_image();

    for region in &resolved.bar.regions {
        if region.rect.width == 0 || region.rect.height == 0 {
            continue;
        }
        let blurred = core_image::scale_blur_img_rect(
            &img,
            region.rect,
            resolved.bar.blur_radius,
            4,
            1.5,
        )?;
        let mut region_img = blurred;
        if region.noise_intensity > 0.0 {
            core_image::noise_in_place(
                &mut region_img,
                region.noise_intensity,
                region.noise_probability,
                Some(region.noise_seed),
            );
        }
        // paste over strip at region rect (x, y)
        let px = region.rect.x.max(0) as u32;
        let py = region.rect.y.max(0) as u32;
        let rw = region.rect.width.min(strip.width().saturating_sub(px));
        let rh = region.rect.height.min(strip.height().saturating_sub(py));
        if rw == 0 || rh == 0 {
            continue;
        }
        let region_w = region_img.width().min(rw);
        let region_h = region_img.height().min(rh);
        let crop = image::imageops::crop_imm(&region_img, 0, 0, region_w, region_h).to_image();
        strip.copy_from(&crop, px, py).map_err(|e| anyhow!("strip paste failed: {}", e))?;
    }

    // strip must be fully opaque
    for px in strip.pixels_mut() {
        px[3] = 255;
    }

    air_phase!("strip (crop+blur+noise)", t);
    let t = std::time::Instant::now();
    let strip_path = format!("{}/air-bar.png", output_dir);
    strip
        .save(&strip_path)
        .map_err(|e| anyhow!("Failed to save strip: {}", e))?;
    air_phase!("save strip png", t);

    // 3. Swaylock: pixelate (downscale, upscale back) + darken overlay
    let t = std::time::Instant::now();
    let pixel_size = resolved.lockscreen.pixel_size.max(1);
    let small_w = pixel_size.min(size.width);
    let small_h = ((size.height as u64 * small_w as u64) / size.width as u64).max(1) as u32;
    let small = image::imageops::resize(
        &img,
        small_w,
        small_h,
        image::imageops::FilterType::Lanczos3,
    );
    let pixelated = image::imageops::resize(
        &small,
        size.width,
        size.height,
        image::imageops::FilterType::Nearest,
    );

    let darken = str_to_rgba(&resolved.lockscreen.darken_rgba)
        .ok_or_else(|| anyhow!("Invalid darken_rgba: '{}'", resolved.lockscreen.darken_rgba))?;
    let darken_alpha = resolved.lockscreen.darken_alpha.clamp(0.0, 1.0);
    let darken_color = Rgba([
        darken[0],
        darken[1],
        darken[2],
        (darken_alpha * 255.0) as u8,
    ]);
    let mut darkened = pixelated;
    air_phase!("lockscreen pixelate", t);
    let t = std::time::Instant::now();
    core_image::tint_in_place(&mut darkened, darken_color);
    air_phase!("tint", t);

    let t = std::time::Instant::now();
    let lockscreen_path = format!("{}/air-lockscreen.png", output_dir);
    darkened.save(&lockscreen_path).map_err(|e| anyhow!("Failed to save lockscreen: {}", e))?;
    air_phase!("save lockscreen png", t);

    let t = std::time::Instant::now();
    let theme_path = format!("{}/air-theme.json", output_dir);
    let dark = resolved.mode.as_deref() != Some("light");
    let theme_result = (|| -> Result<String> {
        let rect = inner_80_rect(img.width(), img.height());
        let crop =
            img.view(rect.x.max(0) as u32, rect.y.max(0) as u32, rect.width, rect.height)
                .to_image();
        let analysis = crate::commands::helpers::analyze_region(&crop, 4)?;
        build_theme_json(&analysis.quantize.base, dark)
    })();
    match theme_result {
        Ok(json) => {
            std::fs::write(&theme_path, json)
                .map_err(|e| anyhow!("Failed to write theme: {e}"))?;
            eprintln!("Wrote {}", theme_path);
        }
        Err(e) => eprintln!("Warning: theme generation skipped: {e}"),
    }
    air_phase!("theme", t);

    air_phase!("TOTAL", t_total);

    eprintln!("Wrote {} and {}", strip_path, lockscreen_path);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        ResolvedAirBar, ResolvedAirConfig, ResolvedAirLockscreen, ResolvedAirRegion,
    };
    use crate::core::dim::{Rect, Resolution};
    use image::RgbaImage;
    use std::path::PathBuf;

    fn fixture_image() -> RgbaImage {
        let mut img = RgbaImage::new(4, 4);
        for px in img.pixels_mut() {
            *px = Rgba([100, 120, 140, 255]);
        }
        img
    }

    fn tmp_path(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("air_test_{}_{}", std::process::id(), name));
        p
    }

    #[test]
    fn air_bar_strip_dimensions_and_opaque() {
        let src = tmp_path("src.png");
        fixture_image().save(&src).unwrap();
        let out_dir = tmp_path("out");

        let resolved = ResolvedAirConfig {
            mode: Some("dark".to_string()),
            output_dir: Some(out_dir.to_str().unwrap().to_string()),
            size: Resolution { width: 4, height: 4 },
            bar: ResolvedAirBar {
                height: 2,
                blur_radius: 2,
                regions: vec![ResolvedAirRegion {
                    name: "left".to_string(),
                    rect: Rect { x: 0, y: 0, width: 2, height: 2 },
                    noise_intensity: 0.0,
                    noise_probability: 1.0,
                    noise_seed: 0,
                }],
            },
            lockscreen: ResolvedAirLockscreen {
                pixel_size: 2,
                darken_rgba: "#000000".to_string(),
                darken_alpha: 0.35,
            },
        };

        let args = AirArgs {
            input: src.to_str().unwrap().to_string(),
            output_dir: None,
            size: None,
            mode: None,
        };

        run_air(args, &resolved).unwrap();

        let strip_path = out_dir.join("air-bar.png");
        let strip = image::ImageReader::open(&strip_path).unwrap().decode().unwrap().to_rgba8();
        assert_eq!(strip.width(), 4);
        assert_eq!(strip.height(), 2);
        for px in strip.pixels() {
            assert_eq!(px[3], 255);
        }

        let _ = std::fs::remove_file(&src);
        let _ = std::fs::remove_dir_all(&out_dir);
    }
}
