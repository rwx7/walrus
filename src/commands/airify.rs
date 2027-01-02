//! `airify` command: composite named areas into one wallpaper, write metadata,
//! and emit a Material Design theme sidecar for WM customization.

use crate::commands::gen_material::{generate_theme, Mode};
use crate::commands::helpers::{
    ContrastOptions, ContrastReport, QuantizeResult, TextColor, TextHue, auto_blur_steps,
    auto_feather_width, composite_blurred_rect, draw_area_preview_at,
    evaluate_contrast_with_options, kmeans_image_n, resolve_area_rect,
};
use crate::config::{ResolvedAirConfig, TextHueSource};
use crate::core::dim::{Rect, Resolution};
use crate::core::image::{self as core_image, noise_in_place, scale_blur_img_rect_radius_region};
use anyhow::{Context, Result, anyhow};
use clap::Args;
use image::{imageops::crop_imm, ImageFormat, RgbaImage};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Instant;

#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextColorArg {
    /// Use a tonal color derived from the area palette, falling back to black/white
    #[value(name = "tonal", alias = "hue")]
    Tonal,
    /// Always use high-contrast black or white text
    #[value(name = "black_white", alias = "bw")]
    BlackWhite,
}

impl TextColorArg {
    fn as_str(self) -> &'static str {
        match self {
            Self::Tonal => "tonal",
            Self::BlackWhite => "black_white",
        }
    }

    fn into_text_color(self) -> TextColor {
        match self {
            Self::Tonal => TextColor::Tonal,
            Self::BlackWhite => TextColor::BlackWhite,
        }
    }
}

fn validate_wcag_contrast(ratio: f32) -> Result<f32, String> {
    if ratio.is_finite() && (1.0..=21.0).contains(&ratio) {
        Ok(ratio)
    } else {
        Err(format!(
            "text contrast must be a WCAG ratio between 1.0 and 21.0 (got {ratio})"
        ))
    }
}

fn parse_wcag_contrast(value: &str) -> Result<f32, String> {
    let ratio = value
        .parse::<f32>()
        .map_err(|_| format!("invalid WCAG contrast ratio: {value:?}"))?;
    validate_wcag_contrast(ratio)
}

#[derive(Args, Clone, Debug)]
pub struct AirifyArgs {
    /// Source image path
    pub input: String,

    /// Output wallpaper path (overrides config)
    #[arg(long, help_heading = "Wallpaper options")]
    pub output: Option<String>,

    /// Target size "WxH" (overrides config)
    #[arg(long, help_heading = "Wallpaper options")]
    pub size: Option<String>,

    /// Named area spec: name=x,y,width,height (repeatable)
    #[arg(long, help_heading = "Wallpaper options")]
    pub area: Vec<String>,

    /// Manual blur radius in final output pixels (0 disables blur)
    #[arg(long, help_heading = "Blur options")]
    pub blur_radius: Option<u32>,

    /// Feather width extending outward from blurred areas (defaults to 2x blur radius)
    #[arg(long, help_heading = "Blur options")]
    pub feather_width: Option<u32>,

    /// Named manual override preset for blur and feather
    #[arg(long, help_heading = "Blur options")]
    pub preset: Option<String>,

    /// Keep the best blur attempt even when it still fails the contrast target
    #[arg(long, help_heading = "Blur options")]
    pub blur_keep_insufficient: bool,

    /// Recommended foreground color strategy (tonal or black_white)
    #[arg(
        long,
        value_enum,
        default_value = "tonal",
        help_heading = "Text options"
    )]
    pub text_color: TextColorArg,

    /// Minimum WCAG contrast ratio (1.0-21.0; defaults to air.text_contrast, usually 7.0)
    #[arg(
        long,
        value_name = "WCAG_RATIO",
        value_parser = parse_wcag_contrast,
        help_heading = "Text options"
    )]
    pub text_contrast: Option<f32>,

    /// Generate a Material Design theme from this area (same `x,y,w,h` parser
    /// as `--area`) and append it to the sidecar JSON. Dimensions are required.
    #[arg(long, help_heading = "Material theme options")]
    pub gen_theme: Option<String>,

    /// Material Design scheme variant (tonal_spot, vibrant, expressive,
    /// content, neutral, monochrome, fidelity, fruit_salad, rainbow)
    #[arg(long, default_value = "tonal_spot", help_heading = "Material theme options")]
    pub material_variant: String,

    /// Material Design theme mode (light or dark)
    #[arg(long, default_value = "dark", help_heading = "Material theme options")]
    pub material_mode: String,

    /// Draw area-name preview glyphs using the recommended foreground color
    #[arg(long, help_heading = "Diagnostics")]
    pub preview: bool,

    /// Deprecated legacy flag; entropy gating has been replaced by contrast analysis
    #[arg(long = "entropy-threshold", hide = true)]
    pub entropy_threshold: Option<f32>,
}

fn apply_noise_if_configured(processed: &mut RgbaImage, resolved: &ResolvedAirConfig) {
    if resolved.noise.intensity > 0.0 && resolved.noise.probability > 0.0 {
        noise_in_place(
            processed,
            resolved.noise.intensity,
            resolved.noise.probability,
            Some(resolved.noise.seed),
        );
    }
}

fn json_rounded(value: f32, decimals: u32) -> f64 {
    let scale = 10_f64.powi(decimals as i32);
    ((value as f64) * scale).round() / scale
}

fn color_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn seed_hex_for_source(quantize: &QuantizeResult, source: TextHueSource) -> &str {
    match source {
        TextHueSource::Base => &quantize.base,
        TextHueSource::Primary => &quantize.primary,
        TextHueSource::Secondary => &quantize.secondary,
        TextHueSource::Tertiary => &quantize.tertiary,
    }
}

struct AirAreaResult {
    name: String,
    spec: String,
    rect: Rect,
    quantize: QuantizeResult,
    blur_applied: bool,
    effective_blur_radius: u32,
    blur_reason: &'static str,
    feather_width: u32,
    report: ContrastReport,
}

struct BlurCandidate {
    radius: u32,
    feather: u32,
    image: RgbaImage,
    rect: Rect,
    report: ContrastReport,
}

fn blur_candidate(
    source: &RgbaImage,
    rect: Rect,
    radius: u32,
    feather: u32,
    contrast_options: &ContrastOptions,
) -> Result<BlurCandidate> {
    let (image, blur_rect) =
        scale_blur_img_rect_radius_region(source, rect, radius, 1.5, feather)?;
    let offset_x = (rect.x - blur_rect.x) as u32;
    let offset_y = (rect.y - blur_rect.y) as u32;
    let evaluation_crop =
        image::imageops::crop_imm(&image, offset_x, offset_y, rect.width, rect.height)
            .to_image();
    let report = evaluate_contrast_with_options(&evaluation_crop, contrast_options);
    Ok(BlurCandidate {
        radius,
        feather,
        image,
        rect: blur_rect,
        report,
    })
}

fn insufficient_candidate_is_better(
    candidate: &ContrastReport,
    candidate_radius: u32,
    best: &ContrastReport,
    best_radius: u32,
) -> bool {
    const EPSILON: f32 = 1e-4;
    if candidate.text.pass_rate > best.text.pass_rate + EPSILON {
        return true;
    }
    if candidate.text.pass_rate + EPSILON < best.text.pass_rate {
        return false;
    }
    if candidate.text.scrim.alpha + EPSILON < best.text.scrim.alpha {
        return true;
    }
    if candidate.text.scrim.alpha > best.text.scrim.alpha + EPSILON {
        return false;
    }
    candidate_radius < best_radius
}

pub fn run_airify(args: AirifyArgs, resolved: &ResolvedAirConfig) -> Result<()> {
    let debug = std::env::var("WALRUS_DEBUG").is_ok();
    let total_start = Instant::now();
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
    let text_contrast = match args.text_contrast {
        Some(ratio) => validate_wcag_contrast(ratio).map_err(|message| anyhow!(message))?,
        None => resolved.text_contrast,
    };

    let resize_start = Instant::now();
    let source = core_image::resize_img_fill_fast(&args.input, size.width, size.height)
        .with_context(|| format!("Failed to resize input image: {}", args.input))?;
    if debug {
        eprintln!("[airify] decode+resize took {:?}", resize_start.elapsed());
    }
    let mut wallpaper = source.clone();

    let explicit_preset = match args.preset.as_deref() {
        Some(name) => Some(resolved.preset_by_name(name)?),
        None => None,
    };
    let explicit_preset_name = explicit_preset.map(|(name, _)| name);
    let manual_blur_radius = args
        .blur_radius
        .or(resolved.blur_radius)
        .or(explicit_preset.map(|(_, preset)| preset.blur_radius));
    let manual_feather_width = args
        .feather_width
        .or(resolved.feather_width)
        .or(explicit_preset.map(|(_, preset)| preset.feather_width));

    // Legacy flag remains accepted for old scripts but no longer gates pixels.
    let _ = args.entropy_threshold;

    let mut analyzed_areas: Vec<AirAreaResult> = Vec::new();

    for input in areas {
        let area_start = Instant::now();
        let Some((area, rect)) = resolve_area_rect(&source, &input)
            .with_context(|| format!("Failed to analyze area: {}", input))?
        else {
            eprintln!(
                "Warning: area {} is empty or outside the image, skipping",
                input
            );
            continue;
        };

        let x = rect.x as u32;
        let y = rect.y as u32;
        let section = image::imageops::crop_imm(&source, x, y, rect.width, rect.height).to_image();
        let quantize = kmeans_image_n(&section, 4)
            .with_context(|| format!("Analysis failed for area {}", area.name))?;
        let hue_seed = TextHue::from_hex(seed_hex_for_source(&quantize, resolved.text_hue_source));
        let contrast_options = ContrastOptions {
            target_contrast: text_contrast,
            hue_seed: hue_seed.as_ref(),
            text_color: args.text_color.into_text_color(),
        };
        let before_report = evaluate_contrast_with_options(&section, &contrast_options);

        let mut applied_candidate: Option<BlurCandidate> = None;
        let mut blur_applied = false;
        let mut effective_blur_radius = 0_u32;
        let blur_reason;
        let report;

        match manual_blur_radius {
            Some(0) => {
                blur_reason = "manual_disabled";
                report = before_report;
            }
            Some(radius) => {
                if rect.width > 1 && rect.height > 1 {
                    let feather = manual_feather_width.unwrap_or_else(|| {
                        auto_feather_width(rect.width, rect.height, radius)
                    });
                    let candidate =
                        blur_candidate(&source, rect, radius, feather, &contrast_options)?;
                    let after_report = candidate.report;
                    if after_report.is_legible() {
                        applied_candidate = Some(candidate);
                        blur_applied = true;
                        effective_blur_radius = radius;
                        blur_reason = "met_target";
                        report = after_report;
                    } else if args.blur_keep_insufficient {
                        applied_candidate = Some(candidate);
                        blur_applied = true;
                        effective_blur_radius = radius;
                        blur_reason = "blur_insufficient";
                        report = after_report;
                    } else {
                        blur_reason = "blur_insufficient";
                        report = before_report;
                    }
                } else {
                    blur_reason = "manual_disabled";
                    report = before_report;
                }
            }
            None => {
                if before_report.is_legible() {
                    blur_reason = "already_legible";
                    report = before_report;
                } else if rect.width <= 1 || rect.height <= 1 {
                    blur_reason = "no_candidate";
                    report = before_report;
                } else {
                    let steps = auto_blur_steps(rect.width, rect.height);
                    if steps.is_empty() {
                        blur_reason = "no_candidate";
                        report = before_report;
                    } else {
                        let mut met: Option<BlurCandidate> = None;
                        let mut best_insufficient: Option<BlurCandidate> = None;
                        for radius in steps {
                            let feather = manual_feather_width.unwrap_or_else(|| {
                                auto_feather_width(rect.width, rect.height, radius)
                            });
                            let candidate = blur_candidate(
                                &source,
                                rect,
                                radius,
                                feather,
                                &contrast_options,
                            )?;
                            let after_report = candidate.report;
                            if after_report.is_legible() {
                                met = Some(candidate);
                                break;
                            }
                            if args.blur_keep_insufficient {
                                let replace = match &best_insufficient {
                                    Some(best) => insufficient_candidate_is_better(
                                        &after_report,
                                        radius,
                                        &best.report,
                                        best.radius,
                                    ),
                                    None => true,
                                };
                                if replace {
                                    best_insufficient = Some(candidate);
                                }
                            }
                        }
                        if let Some(candidate) = met {
                            effective_blur_radius = candidate.radius;
                            report = candidate.report;
                            applied_candidate = Some(candidate);
                            blur_applied = true;
                            blur_reason = "met_target";
                        } else if let Some(candidate) = best_insufficient {
                            effective_blur_radius = candidate.radius;
                            report = candidate.report;
                            applied_candidate = Some(candidate);
                            blur_applied = true;
                            blur_reason = "blur_insufficient";
                        } else {
                            blur_reason = "blur_insufficient";
                            report = before_report;
                        }
                    }
                }
            }
        }

        let feather_width = if let Some(candidate) = applied_candidate {
            let effective_feather = candidate.feather;
            let mut processed = candidate.image;
            apply_noise_if_configured(&mut processed, resolved);
            composite_blurred_rect(
                &mut wallpaper,
                rect,
                &processed,
                candidate.rect,
                effective_feather,
            )?;
            effective_feather
        } else {
            0
        };

        analyzed_areas.push(AirAreaResult {
            name: area.name.clone(),
            spec: area.spec,
            rect,
            quantize,
            blur_applied,
            effective_blur_radius,
            blur_reason,
            feather_width,
            report,
        });

        if debug {
            eprintln!(
                "[airify] area '{}' took {:?} (blur_applied={}, radius={}, reason={})",
                area.name,
                area_start.elapsed(),
                blur_applied,
                effective_blur_radius,
                blur_reason
            );
        }
    }

    // Metadata is built from the single raw-or-blurred crop report captured
    // during the blur decision; no re-evaluation over final wallpaper pixels.
    let mut area_metadata = Map::new();
    for result in &analyzed_areas {
        let mut object = Map::new();
        object.insert("spec".to_string(), Value::String(result.spec.clone()));
        object.insert(
            "rect".to_string(),
            json!({
                "x": result.rect.x,
                "y": result.rect.y,
                "width": result.rect.width,
                "height": result.rect.height,
            }),
        );
        object.insert(
            "base".to_string(),
            Value::String(result.quantize.base.clone()),
        );
        object.insert(
            "primary".to_string(),
            Value::String(result.quantize.primary.clone()),
        );
        object.insert(
            "secondary".to_string(),
            Value::String(result.quantize.secondary.clone()),
        );
        object.insert(
            "tertiary".to_string(),
            Value::String(result.quantize.tertiary.clone()),
        );
        object.insert(
            "preset".to_string(),
            Value::String(explicit_preset_name.unwrap_or("auto").to_string()),
        );
        object.insert("blur_applied".to_string(), Value::Bool(result.blur_applied));
        object.insert("processed".to_string(), Value::Bool(result.blur_applied));
        object.insert(
            "blur_radius".to_string(),
            json!(result.effective_blur_radius),
        );
        object.insert(
            "blur_reason".to_string(),
            Value::String(result.blur_reason.to_string()),
        );
        object.insert("feather_width".to_string(), json!(result.feather_width));
        let text = result.report.text;
        object.insert(
            "text".to_string(),
            json!({
                "foreground": color_hex(text.color),
                "mode": text.mode.as_str(),
                "hue_source": resolved.text_hue_source.as_str(),
                "prefer": args.text_color.as_str(),
                "pass_rate": json_rounded(text.pass_rate, 4),
                "min_contrast": json_rounded(text.min_contrast, 2),
                "fallback_reason": text.fallback_reason,
                "should_use_scrim": !result.report.is_legible(),
                "scrim": {
                    "background": color_hex(text.scrim.color),
                    "alpha": json_rounded(text.scrim.alpha, 2),
                },
            }),
        );
        object.insert(
            "scrim".to_string(),
            json!({
                "light_text": {
                    "color": "#000000",
                    "alpha": json_rounded(result.report.light_text.scrim_alpha, 2),
                },
                "dark_text": {
                    "color": "#ffffff",
                    "alpha": json_rounded(result.report.dark_text.scrim_alpha, 2),
                },
            }),
        );
        object.insert("scrim_applied".to_string(), Value::Bool(false));
        object.insert(
            "contrast".to_string(),
            json!({
                "target": json_rounded(result.report.target_contrast, 2),
                "required_pass_rate": json_rounded(result.report.required_pass_rate, 2),
                "glyph_scale": result.report.glyph_scale,
                "light_text": {
                    "pass_rate": json_rounded(result.report.light_text.pass_rate, 4),
                    "scrim_alpha": json_rounded(result.report.light_text.scrim_alpha, 2),
                },
                "dark_text": {
                    "pass_rate": json_rounded(result.report.dark_text.pass_rate, 4),
                    "scrim_alpha": json_rounded(result.report.dark_text.scrim_alpha, 2),
                },
            }),
        );
        object.insert(
            "quantize".to_string(),
            json!({
                "palette": result.quantize.quantize_hex.clone(),
                "counts": result.quantize.quantize_counts.clone(),
            }),
        );
        area_metadata.insert(result.name.clone(), Value::Object(object));
    }

    if args.preview {
        for result in &analyzed_areas {
            draw_area_preview_at(
                &mut wallpaper,
                &result.name,
                result.rect,
                result.report.text.color,
            );
        }
    }

    for pixel in wallpaper.pixels_mut() {
        pixel[3] = 255;
    }

    let output_path = Path::new(&output);
    if let Some(parent) = output_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create output directory: {}", parent.display()))?;
    }
    let format = output_path
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(ImageFormat::from_extension)
        .unwrap_or(ImageFormat::Png);
    let save_start = Instant::now();
    wallpaper
        .save_with_format(output_path, format)
        .with_context(|| format!("Failed to save wallpaper: {}", output))?;
    if debug {
        eprintln!("[airify] save took {:?}", save_start.elapsed());
    }

    // Optional Material Design theme sidecar, quantized from a named area of
    // the wallpaper so it stays in harmony with the image.
    let material_theme = if let Some(spec) = &args.gen_theme {
        let Some((_area, rect)) = resolve_area_rect(&source, spec)?
        else {
            return Err(anyhow!(
                "gen-theme area '{}' is empty or outside the image",
                spec
            ));
        };
        let section = crop_imm(
            &source,
            rect.x as u32,
            rect.y as u32,
            rect.width,
            rect.height,
        )
        .to_image();
        let quantize = kmeans_image_n(&section, 4)
            .with_context(|| format!("Theme analysis failed for area '{}'", spec))?;
        let source_color = &quantize.base;
        let mode = match args.material_mode.to_lowercase().as_str() {
            "light" => Mode::Light,
            _ => Mode::Dark,
        };
        let theme = generate_theme(source_color, &args.material_variant, mode)?;
        Some(serde_json::to_value(&theme).context("Failed to serialize material theme")?)
    } else {
        None
    };

    let metadata = json!({
        "input": args.input,
        "size": format!("{}x{}", size.width, size.height),
        "output": output,
        "areas": Value::Object(area_metadata),
        "material_theme": material_theme,
    });
    let metadata_path = output_path.with_extension("json");
    let metadata_string =
        serde_json::to_string_pretty(&metadata).context("Failed to serialize air metadata")?;
    std::fs::write(&metadata_path, metadata_string)
        .with_context(|| format!("Failed to write metadata: {}", metadata_path.display()))?;
    if debug {
        eprintln!("[airify] total took {:?}", total_start.elapsed());
    }
    eprintln!("Wrote {} and {}", output, metadata_path.display());
    Ok(())
}
