use crate::commands::helpers::{AreaOptions, analyze_area, composite_area, parse_area_spec};
use anyhow::{Context, Result};
use clap::Parser;
use image::ImageFormat;
use serde_json::{Map, Value, json};
use std::path::Path;

#[derive(Parser, Debug, Clone)]
#[clap(about = "Resize wallpaper, analyze regions, and emit metadata")]
pub struct MetasizeArgs {
    /// Input image file (positional)
    pub input: String,

    /// Final image dimensions, e.g. 2560x1440
    #[clap(long, default_value = "")]
    pub size: String,

    /// Airo bar rectangle (x,y,w,h) relative to final image (percent or px)
    #[clap(long, default_value = "")]
    pub bar: String,

    /// Save blurred image to file. Use for lockscreens.
    #[clap(long, default_value = "")]
    pub output_blurred: String,

    /// Save bar to separate file. Use as background.
    #[clap(long, default_value = "")]
    pub output_bar: String,

    /// Named region specs: name=x,y,w,h (repeatable). If omitted, a default main region is used.
    #[clap(long)]
    pub region: Vec<String>,

    /// JPEG quality (0-100). Default 80.
    #[clap(long)]
    pub quality: Option<u8>,

    /// Output wallpaper path
    #[clap(long)]
    pub output: String,

    #[clap(long)]
    pub lockscreen_output: Option<String>,
}

pub fn run_metasize(args: MetasizeArgs, config: &crate::config::Config) -> Result<()> {
    eprintln!("Resizing image to {}...", args.size);

    // change extension of output path to .json for metadata output
    let output_meta = Path::new(&args.output)
        .with_extension("json")
        .to_string_lossy()
        .into_owned();

    // Expand input path
    let input_expanded = crate::core::os::expand(&args.input);

    // Use an owned mutable copy of the airo config so we can apply CLI overrides
    let mut airo_conf = config.airo.clone();
    if !args.size.is_empty() {
        airo_conf.parse_size(&args.size)?;
    } else if airo_conf.size.is_none() {
        return Err(anyhow::anyhow!("No airo size specified in config or CLI"));
    }

    // Parse size string to Resolution
    let size_str = airo_conf.size.as_ref().unwrap();
    let res = size_str
        .parse::<crate::core::dim::Resolution>()
        .map_err(|_| anyhow::anyhow!("Invalid size format: '{}'", size_str))?;

    // Temporary resized path
    let pid = std::process::id();
    let tmp_dir = std::env::temp_dir();
    let tmp_resized = tmp_dir.join(format!("walrus_metasize_{}_resized.png", pid));
    let tmp_resized_str = tmp_resized.to_string_lossy().into_owned();

    crate::core::image::resize(
        &input_expanded,
        &tmp_resized_str,
        res.width,
        res.height,
        crate::core::image::Mode::Fill,
    )
    .context("Failed to resize input image")?;

    // Optional airo
    let final_image_path = if !args.bar.is_empty() {
        eprintln!("Applying airo effects...");

        // Load the resized image into memory to pass to run_airo
        let img = crate::core::image::open_file(&tmp_resized_str)
            .context("Failed to open resized image")?
            .to_rgba8();
        let image_source = crate::core::image::ImageSource::RgbaImage(img);

        let airo_args = crate::commands::airo::AiroArgs {
            input: tmp_resized_str.clone(),
            output: args.output.clone(), // Use user's output for blurred_suffix to work correctly
            mode: String::from("dark"),
            size: format!("{}x{}", res.width, res.height),
            bar: args.bar.clone(),
            output_blurred: args.output_blurred.clone(),
            output_bar: args.output_bar.clone(),
            config: Some(airo_conf.clone()),
        };

        crate::commands::airo::run_airo(airo_args, Some(image_source))
            .context("Airo processing failed")?;
        args.output.clone() // Image is now at the user's output path
    } else {
        tmp_resized_str
    };

    // Analyze and composite the final image after any optional airo processing.
    let source = image::open(&final_image_path)
        .with_context(|| format!("Failed to open processed image: {}", final_image_path))?
        .to_rgba8();
    let mut output = source.clone();
    let options = AreaOptions {
        blur_radius: 0,
        noise_intensity: 0.0,
        noise_probability: 0.0,
        noise_seed: 0,
        entropy_threshold: config.air.entropy_threshold.unwrap_or(40.0),
        feather_width: config.air.feather_width.unwrap_or(12),
        scrim_enabled: true,
    };

    // Regions: parse or default
    let regions = if args.region.is_empty() {
        vec![String::from("main=0,0,100%,100%")]
    } else {
        args.region.clone()
    };

    let mut regions_map = Map::new();

    for area in regions {
        let parsed = parse_area_spec(&area)?;
        let Some(area_analysis) = analyze_area(&source, &area, 32)? else {
            eprintln!(
                "Warning: region {} is empty or outside image bounds, skipping",
                parsed.name
            );
            continue;
        };
        let rect = area_analysis.rect;
        eprintln!(
            "Processing region '{}' at ({}, {}) size {}x{}",
            parsed.name, rect.x, rect.y, rect.width, rect.height
        );
        let scrim_applied = composite_area(&source, &mut output, &area_analysis, &options)?;
        let analysis = &area_analysis.analysis;

        let mut region_obj = Map::new();
        region_obj.insert(
            "spec".to_string(),
            Value::String(area_analysis.spec.clone()),
        );
        region_obj.insert(
            "rect".to_string(),
            json!({"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height}),
        );
        region_obj.insert(
            "base".to_string(),
            Value::String(analysis.quantize.base.clone()),
        );
        region_obj.insert(
            "primary".to_string(),
            Value::String(analysis.quantize.primary.clone()),
        );
        region_obj.insert(
            "secondary".to_string(),
            Value::String(analysis.quantize.secondary.clone()),
        );
        region_obj.insert(
            "tertiary".to_string(),
            Value::String(analysis.quantize.tertiary.clone()),
        );
        region_obj.insert("entropy".to_string(), json!(analysis.entropy));
        region_obj.insert(
            "scrim".to_string(),
            json!({"polarity": match analysis.scrim.polarity {
                crate::commands::helpers::ScrimPolarity::Black => "#000000",
                crate::commands::helpers::ScrimPolarity::White => "#ffffff",
            }, "alpha": analysis.scrim.alpha}),
        );
        region_obj.insert("scrim_applied".to_string(), Value::Bool(scrim_applied));
        region_obj.insert(
            "entropy_threshold".to_string(),
            json!(options.entropy_threshold),
        );
        region_obj.insert("feather_width".to_string(), json!(options.feather_width));
        region_obj.insert(
            "quantize".to_string(),
            json!({"palette": analysis.quantize.quantize_hex.clone(), "counts": analysis.quantize.quantize_counts.clone()}),
        );

        regions_map.insert(area_analysis.name.clone(), Value::Object(region_obj));
    }

    // Build metadata
    let input_tilde = crate::core::file_path::tildify(Path::new(&input_expanded));
    let output_tilde = crate::core::file_path::tildify(Path::new(&args.output));

    let meta = json!({
        "input": input_tilde,
        "crop": args.size,
        "output": output_tilde,
        "regions": Value::Object(regions_map),
    });

    // Save output wallpaper: reuse already-loaded image
    eprintln!("Writing output wallpaper...");
    // Determine format by extension
    let out_path = Path::new(&args.output);
    if let Some(ext) = out_path.extension().and_then(|e| e.to_str()) {
        let ext_l = ext.to_lowercase();
        if ext_l == "jpg" || ext_l == "jpeg" {
            // JPEG: encode with quality
            let quality = args.quality.unwrap_or(80);
            let file = std::fs::File::create(out_path)
                .context("Failed to create output wallpaper file")?;
            let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(file, quality);
            let rgba = image::DynamicImage::ImageRgba8(output.clone()).to_rgb8();
            encoder
                .encode(
                    &rgba,
                    rgba.width(),
                    rgba.height(),
                    image::ColorType::Rgb8.into(),
                )
                .context("Failed to write JPEG output")?;
        } else {
            // Use image crate to save (PNG, etc.)
            output
                .save_with_format(
                    out_path,
                    ImageFormat::from_extension(ext).unwrap_or(ImageFormat::Png),
                )
                .context("Failed to save output wallpaper")?;
        }
    } else {
        // No extension: default to PNG
        output
            .save_with_format(out_path, ImageFormat::Png)
            .context("Failed to save output wallpaper as PNG")?;
    }

    // Write metadata
    eprintln!("Writing metadata...");
    let meta_str =
        serde_json::to_string_pretty(&meta).context("Failed to serialize metadata JSON")?;
    std::fs::write(&output_meta, meta_str).context("Failed to write metadata file")?;

    Ok(())
}

/// Validate region name: start with ASCII letter, then ASCII alnum or underscore
pub fn is_valid_region_name(name: &str) -> bool {
    crate::commands::helpers::is_valid_region_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_rect_from_percentage_spec() {
        let r = crate::core::dim::Rect::from_percentage_str("10%,10%,50%,50%", 200, 100)
            .expect("should parse");
        assert_eq!(r.x, 20);
        assert_eq!(r.y, 10);
        assert_eq!(r.width, 100);
        assert_eq!(r.height, 50);
    }

    #[test]
    fn test_valid_region_names() {
        assert!(is_valid_region_name("top_left"));
        assert!(is_valid_region_name("A1"));
        assert!(is_valid_region_name("a"));
    }

    #[test]
    fn test_invalid_region_names() {
        assert!(!is_valid_region_name("1start"));
        assert!(!is_valid_region_name("bad-name"));
        assert!(!is_valid_region_name("has space"));
        assert!(!is_valid_region_name(""));
    }
}
