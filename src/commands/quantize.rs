use crate::commands::helpers::analyze_region;
use anyhow::{Context, Result};
use clap::Parser;
use clap::ValueEnum;
use image::{DynamicImage, GenericImageView, ImageReader};
use serde_json::{Map, Value, json};
use std::env;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug, Clone, ValueEnum)]
pub enum AnchorPoint {
    Center,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Extract a palette of the most visually significant colors from an image file.
#[derive(Parser, Debug, Clone)]
#[clap(about = "Extract a palette of the most visually significant colors from an image file")]
pub struct QuantizeArgs {
    /// Path to the image file
    pub image_file: PathBuf,
    /// Output file (optional)
    #[clap(short, long)]
    pub output: Option<PathBuf>,
    /// Crop size (percentage) to use for quantization
    #[clap(long, default_value = "100", value_parser = clap::value_parser!(u32).range(1..=100))]
    pub crop: u32,
    /// Anchor point for cropping
    #[clap(long, default_value = "center", next_line_help = true)]
    pub anchor: AnchorPoint,
}

fn dynamic_crop(mut decoded: DynamicImage, args: &QuantizeArgs) -> DynamicImage {
    if args.crop < 100 {
        let (width, height) = decoded.dimensions();
        let (x_pct, y_pct, w_pct, h_pct) = match args.anchor {
            AnchorPoint::Center => {
                let offset = (100 - args.crop) / 2;
                (offset, offset, args.crop, args.crop)
            }
            AnchorPoint::Top => {
                let offset_x = (100 - args.crop) / 2;
                (offset_x, 0, args.crop, args.crop)
            }
            AnchorPoint::Bottom => {
                let offset_x = (100 - args.crop) / 2;
                let offset_y = 100 - args.crop;
                (offset_x, offset_y, args.crop, args.crop)
            }
            AnchorPoint::Left => {
                let offset_y = (100 - args.crop) / 2;
                (0, offset_y, args.crop, args.crop)
            }
            AnchorPoint::Right => {
                let offset_x = 100 - args.crop;
                let offset_y = (100 - args.crop) / 2;
                (offset_x, offset_y, args.crop, args.crop)
            }
            AnchorPoint::TopLeft => (0, 0, args.crop, args.crop),
            AnchorPoint::TopRight => (100 - args.crop, 0, args.crop, args.crop),
            AnchorPoint::BottomLeft => (0, 100 - args.crop, args.crop, args.crop),
            AnchorPoint::BottomRight => (100 - args.crop, 100 - args.crop, args.crop, args.crop),
        };

        // Convert percentages to pixels (floor via integer division)
        let x_px = (x_pct * width) / 100;
        let y_px = (y_pct * height) / 100;
        let w_px = (w_pct * width) / 100;
        let h_px = (h_pct * height) / 100;

        // Ensure at least 1 pixel
        let w_px = w_px.max(1);
        let h_px = h_px.max(1);

        decoded.crop(x_px, y_px, w_px, h_px)
    } else {
        decoded
    }
}

pub fn run_quantize(args: QuantizeArgs) -> Result<()> {
    let img = ImageReader::open(&args.image_file)?;
    let decoded = img.decode()?;

    let final_decoded = dynamic_crop(decoded, &args);
    let img8 = final_decoded.to_rgba8();

    // Use analyze_region for unified analysis
    let analysis = analyze_region(&img8, 32)?;

    // Build output - now consistent with metasize
    let mut out_map: Map<String, Value> = Map::new();
    out_map.insert(
        "quantize".to_string(),
        json!(analysis.quantize.quantize_hex),
    );
    out_map.insert(
        "quantize_count".to_string(),
        json!(analysis.quantize.quantize_counts),
    );
    out_map.insert("entropy".to_string(), json!(analysis.entropy));
    out_map.insert(
        "semantic".to_string(),
        json!({
            "base": analysis.quantize.base,
            "primary": analysis.quantize.primary,
            "secondary": analysis.quantize.secondary,
            "tertiary": analysis.quantize.tertiary
        }),
    );
    out_map.insert(
        "scrim".to_string(),
        json!({
            "polarity": match analysis.scrim.polarity {
                crate::commands::helpers::ScrimPolarity::Black => "#000000",
                crate::commands::helpers::ScrimPolarity::White => "#ffffff",
            },
            "alpha": analysis.scrim.alpha
        }),
    );

    if env::var("DEBUG").ok().as_deref() == Some("1") {
        // out_map.insert(
        //     "raw_quantize_palette".to_string(),
        //     json!(raw_quantize_palette),
        // );
        // out_map.insert(
        //     "raw_quantize_counts".to_string(),
        //     json!(raw_quantize_counts),
        // );
    }

    let out_json = Value::Object(out_map);
    let out_str = serde_json::to_string_pretty(&out_json)?;

    match &args.output {
        Some(path) => {
            let mut file = File::create(path)
                .with_context(|| format!("Failed to create output file: {}", path.display()))?;
            file.write_all(out_str.as_bytes())?;
        }
        None => {
            println!("{}", out_str);
        }
    }
    Ok(())
}
