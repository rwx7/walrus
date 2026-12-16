use anyhow::{Context, Result};
use clap::Parser;
use image::{GenericImageView, ImageFormat};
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

    // Load final image once for analysis and saving
    let img = image::open(&final_image_path)
        .with_context(|| format!("Failed to open processed image: {}", final_image_path))?;
    let (img_w, img_h) = img.dimensions();

    // Regions: parse or default
    let regions = if args.region.is_empty() {
        vec![String::from("main=0,0,100%,100%")]
    } else {
        args.region.clone()
    };

    let mut regions_map = Map::new();

    for area in regions {
        // split into name and spec
        let (name, spec) = match area.split_once('=') {
            Some((n, s)) => (n.to_string(), s.to_string()),
            None => return Err(anyhow::anyhow!("Invalid region format: {}", area)),
        };

        if !is_valid_region_name(&name) {
            return Err(anyhow::anyhow!("Invalid region name"));
        }

        // resolve rect
        let rect = crate::core::dim::Rect::from_percentage_str(&spec, img_w, img_h)
            .ok_or_else(|| anyhow::anyhow!("Invalid region spec: {}", spec))?;

        let px_x = rect.x.max(0);
        let px_y = rect.y.max(0);
        let mut px_w = rect.width;
        let mut px_h = rect.height;

        if px_x as u32 >= img_w || px_y as u32 >= img_h {
            eprintln!("Warning: region {} is outside image bounds, skipping", name);
            continue;
        }
        px_w = px_w.min(img_w - px_x as u32);
        px_h = px_h.min(img_h - px_y as u32);
        if px_w == 0 || px_h == 0 {
            eprintln!(
                "Warning: region {} has zero area after clamping, skipping",
                name
            );
            continue;
        }

        eprintln!(
            "Processing region '{}' at ({}, {}) size {}x{}",
            name, px_x, px_y, px_w, px_h
        );
        let section = img.view(px_x as u32, px_y as u32, px_w, px_h).to_image();

        let analysis = crate::commands::helpers::analyze_region(&section, 32)
            .with_context(|| format!("Analysis failed for region {}", name))?;

        let mut region_obj = Map::new();
        region_obj.insert("spec".to_string(), Value::String(spec.clone()));
        region_obj.insert(
            "rect".to_string(),
            json!({"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height}),
        );
        region_obj.insert("base".to_string(), Value::String(analysis.quantize.base));
        region_obj.insert(
            "primary".to_string(),
            Value::String(analysis.quantize.primary),
        );
        region_obj.insert(
            "secondary".to_string(),
            Value::String(analysis.quantize.secondary),
        );
        region_obj.insert(
            "tertiary".to_string(),
            Value::String(analysis.quantize.tertiary),
        );
        region_obj.insert(
            "entropy".to_string(),
            Value::Number(serde_json::Number::from_f64(analysis.entropy as f64).unwrap()),
        );
        region_obj.insert(
            "scrim".to_string(),
            json!({"polarity": match analysis.scrim.polarity {
                crate::commands::helpers::ScrimPolarity::Black => "#000000",
                crate::commands::helpers::ScrimPolarity::White => "#ffffff",
            }, "alpha": analysis.scrim.alpha}),
        );
        region_obj.insert(
            "quantize".to_string(),
            json!({"palette": analysis.quantize.quantize_hex, "counts": analysis.quantize.quantize_counts}),
        );

        regions_map.insert(name, Value::Object(region_obj));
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
            let rgba = img.to_rgb8();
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
            img.save_with_format(
                out_path,
                ImageFormat::from_extension(ext).unwrap_or(ImageFormat::Png),
            )
            .context("Failed to save output wallpaper")?;
        }
    } else {
        // No extension: default to PNG
        img.save_with_format(out_path, ImageFormat::Png)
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
    let mut chars = name.chars();
    if let Some(first) = chars.next() {
        if !first.is_ascii_alphabetic() {
            return false;
        }
        return chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    }
    false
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
