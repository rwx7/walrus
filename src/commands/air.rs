//! `air` command: composite named areas into one wallpaper and write metadata.

use crate::commands::helpers::{
    AreaOptions, ScrimPolarity, analyze_area_glcm, composite_area, draw_area_preview,
};
use crate::config::ResolvedAirConfig;
use crate::core::dim::Resolution;
use crate::core::image::{self as core_image, Mode};
use anyhow::{Context, Result, anyhow};
use clap::Args;
use image::ImageFormat;
use serde_json::{Map, Value, json};
use std::path::Path;

#[derive(Args, Clone, Debug)]
pub struct AirArgs {
    /// Source image path
    pub input: String,

    /// Output wallpaper path (overrides config)
    #[arg(long)]
    pub output: Option<String>,

    /// Target size "WxH" (overrides config)
    #[arg(long)]
    pub size: Option<String>,

    /// Named area spec: name=x,y,width,height (repeatable)
    #[arg(long)]
    pub area: Vec<String>,

    /// GLCM entropy threshold for processing an area
    #[arg(long)]
    pub entropy_threshold: Option<f32>,

    /// Blur radius for high-entropy areas
    #[arg(long)]
    pub blur_radius: Option<u32>,

    /// Feather width for processed area boundaries
    #[arg(long)]
    pub feather_width: Option<u32>,

    /// Named preset for blur, feather, and entropy tuning
    #[arg(long)]
    pub preset: Option<String>,

    /// Draw area-name preview glyphs for visual inspection
    #[arg(long)]
    pub preview: bool,
}

pub fn run_air(args: AirArgs, resolved: &ResolvedAirConfig) -> Result<()> {
    let size = match &args.size {
        Some(value) => value
            .parse::<Resolution>()
            .map_err(|_| anyhow!("Invalid size format: '{}'", value))?,
        None => resolved.size,
    };
    let output = args
        .output
        .clone()
        .unwrap_or_else(|| resolved.output.clone());
    let areas = if args.area.is_empty() {
        resolved.areas.clone()
    } else {
        args.area.clone()
    };

    let source = core_image::resize_img(&args.input, size.width, size.height, Mode::Fill)
        .with_context(|| format!("Failed to resize input image: {}", args.input))?;
    let mut wallpaper = source.clone();
    let explicit_preset = match args.preset.as_deref() {
        Some(name) => Some(resolved.preset_by_name(name)?),
        None => None,
    };
    let mut area_metadata = Map::new();
    let mut analyzed_areas = Vec::new();

    for input in areas {
        let Some(area) = analyze_area_glcm(&source, &input, 4)
            .with_context(|| format!("Failed to analyze area: {}", input))?
        else {
            eprintln!(
                "Warning: area {} is empty or outside the image, skipping",
                input
            );
            continue;
        };
        let (preset_name, preset) = match explicit_preset {
            Some((name, preset)) => (name, preset),
            None => resolved.preset_for_entropy(area.analysis.entropy)?,
        };
        let entropy_threshold = args
            .entropy_threshold
            .or(resolved.entropy_threshold)
            .unwrap_or(preset.entropy_threshold);
        let blur_radius = args
            .blur_radius
            .or(resolved.blur_radius)
            .unwrap_or(preset.blur_radius);
        let feather_width = args
            .feather_width
            .or(resolved.feather_width)
            .unwrap_or(preset.feather_width);
        let options = AreaOptions {
            blur_radius,
            noise_intensity: resolved.noise.intensity,
            noise_probability: resolved.noise.probability,
            noise_seed: resolved.noise.seed,
            entropy_threshold,
            feather_width,
            scrim_enabled: false,
        };
        // Scrim stays a metadata recommendation for air (see the GLCM
        // design); composite_area owns the entropy gate, so low-entropy
        // areas are preserved exactly and scrim_applied is computed, not
        // hardcoded.
        let scrim_applied = composite_area(&source, &mut wallpaper, &area, &options)?;
        let analysis = &area.analysis;
        let mut object = Map::new();
        object.insert("spec".to_string(), Value::String(area.spec.clone()));
        object.insert(
            "rect".to_string(),
            json!({
                "x": area.rect.x,
                "y": area.rect.y,
                "width": area.rect.width,
                "height": area.rect.height,
            }),
        );
        object.insert(
            "base".to_string(),
            Value::String(analysis.quantize.base.clone()),
        );
        object.insert(
            "primary".to_string(),
            Value::String(analysis.quantize.primary.clone()),
        );
        object.insert(
            "secondary".to_string(),
            Value::String(analysis.quantize.secondary.clone()),
        );
        object.insert(
            "tertiary".to_string(),
            Value::String(analysis.quantize.tertiary.clone()),
        );
        object.insert("preset".to_string(), Value::String(preset_name.to_string()));
        object.insert("entropy".to_string(), json!(analysis.entropy));
        object.insert(
            "entropy_threshold".to_string(),
            json!(options.entropy_threshold),
        );
        object.insert("blur_radius".to_string(), json!(options.blur_radius));
        object.insert(
            "scrim".to_string(),
            json!({
                "polarity": match analysis.scrim.polarity {
                    ScrimPolarity::Black => "#000000",
                    ScrimPolarity::White => "#ffffff",
                },
                "alpha": analysis.scrim.alpha,
            }),
        );
        object.insert("scrim_applied".to_string(), Value::Bool(scrim_applied));
        object.insert("feather_width".to_string(), json!(options.feather_width));
        if let Some(glcm) = &area.glcm {
            object.insert(
                "glcm".to_string(),
                json!({
                    "entropy": glcm.entropy,
                    "contrast": glcm.contrast,
                    "homogeneity": glcm.homogeneity,
                    "dissimilarity": glcm.dissimilarity,
                    "correlation": glcm.correlation,
                }),
            );
        }
        object.insert(
            "quantize".to_string(),
            json!({
                "palette": analysis.quantize.quantize_hex.clone(),
                "counts": analysis.quantize.quantize_counts.clone(),
            }),
        );
        area_metadata.insert(area.name.clone(), Value::Object(object));
        analyzed_areas.push(area);
    }

    if args.preview {
        for area in &analyzed_areas {
            draw_area_preview(&mut wallpaper, area);
        }
    }

    for pixel in wallpaper.pixels_mut() {
        pixel[3] = 255;
    }

    let output_path = Path::new(&output);
    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create output directory: {}", parent.display())
            })?;
        }
    }
    let format = output_path
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(ImageFormat::from_extension)
        .unwrap_or(ImageFormat::Png);
    wallpaper
        .save_with_format(output_path, format)
        .with_context(|| format!("Failed to save wallpaper: {}", output))?;

    let metadata = json!({
        "input": args.input,
        "size": format!("{}x{}", size.width, size.height),
        "output": output,
        "areas": Value::Object(area_metadata),
    });
    let metadata_path = output_path.with_extension("json");
    let metadata_string =
        serde_json::to_string_pretty(&metadata).context("Failed to serialize air metadata")?;
    std::fs::write(&metadata_path, metadata_string)
        .with_context(|| format!("Failed to write metadata: {}", metadata_path.display()))?;
    eprintln!("Wrote {} and {}", output, metadata_path.display());
    Ok(())
}
