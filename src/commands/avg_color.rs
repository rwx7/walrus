use crate::core;
use anyhow::{Context, Result};
use clap::Parser;
use image::GenericImageView;
use serde_json::{Value, json};

#[derive(Parser, Debug, Clone)]
#[clap(about = "Calculate average color for one or more areas of an image")]
#[clap(long_about = r#"
Calculate average color for one or more areas of an image. You can specify areas
in pixels or percentages.

A use case might be to find the average color of the top 24 pixels to set the
panel foreground color for a top transparent panel.

Examples:
  # average color of top middle starting at 45% x, 10% width and 24px height
  walrus avgcolor wallpaper.jpg --area top_middle,45%,0,10%,24
  # average color of top 24px, and left 24px
  walrus avgcolor wallpaper.jpg --area top,0,0,100%,24 --area left,0,0,24,100%
"#)]
pub struct AvgColorArgs {
    /// Wallpaper image file (required positional argument)
    pub wallpaper: String,
    /// Areas to analyze: name,x,y,w,h (repeatable)
    #[arg(long)]
    pub area: Vec<String>,
}

/// Calculates how busy an area is based on luminance distribution.
/// This is the optimized version that directly computes from pixel data
/// without creating intermediate buffers.
pub fn calculate_entropy_from_image<I>(img: &I) -> f32
where
    I: GenericImageView<Pixel = image::Rgba<u8>>,
{
    let mut histogram = [0u32; 256];
    let mut total = 0u32;

    // Compute luminance histogram directly from pixels (Rec. 709 weights)
    for (_x, _y, pixel) in img.pixels() {
        let l = (0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32) as u8;
        histogram[l as usize] += 1;
        total += 1;
    }

    if total == 0 {
        return 0.0;
    }

    let total_f32 = total as f32;
    let mut entropy = 0.0;

    for &count in &histogram {
        if count > 0 {
            let p = count as f32 / total_f32;
            entropy -= p * p.log2();
        }
    }

    // Normalize to 0-100 (max entropy for 256 levels is 8 bits)
    (entropy / 8.0 * 100.0).min(100.0)
}

pub fn run_avg_color(args: AvgColorArgs) -> Result<()> {
    let mut results_obj = serde_json::Map::new();
    let img = image::open(&args.wallpaper)
        .with_context(|| format!("Failed to open image: {}", args.wallpaper))?;
    let (img_w, img_h) = img.dimensions();

    for area_str in &args.area {
        let parts: Vec<&str> = area_str.split(',').collect();
        if parts.len() != 5 {
            anyhow::bail!("Area format must be name,x,y,w,h");
        }

        // use core::Rect to parse area
        let rect = core::dim::Rect::from_percentage_str(&parts[1..].join(","), img_w, img_h)
            .ok_or(anyhow::anyhow!("Invalid area format: {}", area_str))?;

        let name = parts[0].to_string();

        let (px_x, px_y, mut px_w, mut px_h) =
            (rect.x.max(0), rect.y.max(0), rect.width, rect.height);

        if px_x >= img_w as i32 || px_y >= img_h as i32 {
            continue;
        }
        px_w = px_w.min(img_w - px_x as u32);
        px_h = px_h.min(img_h - px_y as u32);
        if px_w == 0 || px_h == 0 {
            continue;
        }

        eprintln!(
            "Average color from area '{}': ({} x {}) at offset ({}, {})",
            name, px_w, px_h, px_x, px_y
        );
        let section = img.view(px_x as u32, px_y as u32, px_w, px_h).to_image();

        // Use analyze_region to get quantize, entropy, and scrim together
        let analysis = match crate::commands::helpers::analyze_region(&section, 4) {
            Ok(result) => result,
            Err(e) => {
                eprintln!("Warning: Failed to analyze area '{}': {}", name, e);
                // Fallback to a default analysis
                crate::commands::helpers::RegionAnalysis {
                    quantize: crate::commands::helpers::QuantizeResult {
                        base: "#808080".to_string(),
                        primary: "#808080".to_string(),
                        secondary: "#808080".to_string(),
                        tertiary: "#808080".to_string(),
                        quantize_hex: vec![],
                        quantize_counts: vec![],
                    },
                    entropy: 0.0,
                    scrim: crate::commands::helpers::ScrimResult {
                        polarity: crate::commands::helpers::ScrimPolarity::Black,
                        alpha: 0.0,
                    },
                }
            }
        };

        // Output base color
        results_obj.insert(name.clone(), Value::String(analysis.quantize.base.clone()));

        // Output entropy
        results_obj.insert(
            format!("{}_entropy", name),
            Value::Number(serde_json::Number::from_f64(analysis.entropy as f64).unwrap()),
        );

        // Output scrim recommendation
        results_obj.insert(
            format!("{}_scrim", name),
            json!({
                "polarity": match analysis.scrim.polarity {
                    crate::commands::helpers::ScrimPolarity::Black => "#000000",
                    crate::commands::helpers::ScrimPolarity::White => "#ffffff",
                },
                "alpha": analysis.scrim.alpha
            }),
        );
    }

    let output = serde_json::to_string_pretty(&Value::Object(results_obj))
        .context("Failed to serialize JSON output")?;
    println!("{}", output);
    Ok(())
}
