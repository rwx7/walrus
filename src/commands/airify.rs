//! `airify` command: composite named areas into one wallpaper, write metadata,
//! and emit a Material Design theme sidecar for WM customization.

use crate::commands::gen_material::{Mode, generate_theme};
use crate::commands::helpers::{
    ContrastOptions, ContrastReport, QuantizeResult, TextColor, TextHue, auto_blur_steps,
    auto_feather_width, composite_blurred_rect, draw_area_preview_at,
    evaluate_contrast_with_options, kmeans_image_n, parse_dimension_spec, resolve_area_rect,
};
use crate::config::{AirPreset, BlurMode, ResolvedAirConfig, TextHueSource, UserAirConfig};
use crate::core::dim::{Rect, Resolution};
use crate::core::image::{self as core_image, noise_in_place, scale_blur_img_rect_radius_region};
use anyhow::{Context, Result, anyhow};
use clap::Args;
use image::{ImageFormat, RgbaImage, imageops::crop_imm};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

#[derive(clap::ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextColorArg {
    /// Use a tonal color derived from the area palette, falling back to black/white
    #[default]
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

    /// Named area keyed spec (repeatable, no spaces): name=NAME,x=...,y=...,w=...,h=...
    #[arg(
        long,
        help_heading = "Wallpaper options",
        long_help = "Named area spec (repeatable): name=NAME,x=X,y=Y,w=W,h=H\n\nGeometry values are pixels or percentages (for example name=left,x=0,y=30%,w=32,h=40%). Spaces are not allowed."
    )]
    pub area: Vec<String>,

    /// Blur strategy (auto, fallback, force, best_effort)
    #[arg(
        long,
        value_enum,
        value_name = "BLUR_MODE",
        help_heading = "Blur options",
        long_help = "Blur strategy:\n  auto         automatic blur steps; discard blur if the contrast target is not met\n  fallback     automatic steps first; if none meets the target, apply --blur-radius and keep it\n  force        skip automatic steps; always apply and keep --blur-radius\n  best_effort  automatic steps first; if none meets the target, keep the best failed candidate"
    )]
    pub blur_mode: Option<BlurMode>,

    /// Manual blur radius in output pixels for --blur-mode fallback/force (0 disables in force)
    #[arg(long, help_heading = "Blur options")]
    pub blur_radius: Option<u32>,

    /// Feather width extending outward from blurred areas (defaults to 2x blur radius)
    #[arg(long, help_heading = "Blur options")]
    pub feather_width: Option<u32>,

    /// Named preset from config (explicit CLI options override its values)
    #[arg(long, help_heading = "Wallpaper options")]
    pub preset: Option<String>,

    /// Recommended foreground color strategy (default: tonal; or black_white)
    #[arg(long, value_enum, help_heading = "Text options")]
    pub text_color: Option<TextColorArg>,

    /// Minimum WCAG contrast ratio (1.0-21.0; defaults to air.text_contrast, usually 7.0)
    #[arg(
        long,
        value_name = "WCAG_RATIO",
        value_parser = parse_wcag_contrast,
        help_heading = "Text options"
    )]
    pub text_contrast: Option<f32>,

    /// Generate a Material Design theme: `no`, centered `<percent>%`, or keyed
    /// `x=...,y=...,w=...,h=...` dimensions
    #[arg(
        long,
        help_heading = "Material theme options",
        long_help = "Generate a Material Design theme from an area: `no`, a centered `<percent>%` such as `80%`, or keyed dimensions `x=...,y=...,w=...,h=...` (for example `x=10%,y=10%,w=80%,h=80%`). Spaces are not allowed."
    )]
    pub gen_theme: Option<String>,

    /// Material Design scheme variant (default: tonal_spot; also vibrant,
    /// expressive, content, neutral, monochrome, fidelity, fruit_salad, rainbow)
    #[arg(long, help_heading = "Material theme options")]
    pub material_variant: Option<String>,

    /// Material Design theme mode (default: dark; or light)
    #[arg(long, help_heading = "Material theme options")]
    pub material_mode: Option<String>,

    /// Draw area-name preview glyphs using the recommended foreground color
    #[arg(long, help_heading = "Diagnostics")]
    pub preview: bool,

    /// Deprecated legacy flag; entropy gating has been replaced by contrast analysis
    #[arg(long = "entropy-threshold", hide = true)]
    pub entropy_threshold: Option<f32>,
}

impl AirifyArgs {
    /// Fill fields left unset on `self` with values from a selected preset.
    /// Input and `--preset` are never inherited from the preset itself.
    fn apply_lower_precedence(&mut self, fallback: &AirifyArgs) {
        if self.output.is_none() {
            self.output = fallback.output.clone();
        }
        if self.size.is_none() {
            self.size = fallback.size.clone();
        }
        if self.area.is_empty() {
            self.area = fallback.area.clone();
        }
        if self.blur_mode.is_none() {
            self.blur_mode = fallback.blur_mode;
        }
        if self.blur_radius.is_none() {
            self.blur_radius = fallback.blur_radius;
        }
        if self.feather_width.is_none() {
            self.feather_width = fallback.feather_width;
        }
        if self.text_color.is_none() {
            self.text_color = fallback.text_color;
        }
        if self.text_contrast.is_none() {
            self.text_contrast = fallback.text_contrast;
        }
        if self.gen_theme.is_none() {
            self.gen_theme = fallback.gen_theme.clone();
        }
        if self.material_variant.is_none() {
            self.material_variant = fallback.material_variant.clone();
        }
        if self.material_mode.is_none() {
            self.material_mode = fallback.material_mode.clone();
        }
        self.preview |= fallback.preview;
        if self.entropy_threshold.is_none() {
            self.entropy_threshold = fallback.entropy_threshold;
        }
    }
}

#[derive(clap::Parser)]
struct PresetCli {
    #[command(flatten)]
    air: AirifyArgs,
}

fn split_preset_tokens(name: &str, entries: &[String]) -> Result<Vec<String>> {
    let mut tokens = Vec::new();
    for entry in entries {
        let mut current = String::new();
        let mut in_token = false;
        let mut quote: Option<char> = None;
        let mut chars = entry.chars();
        while let Some(ch) = chars.next() {
            match quote {
                Some(q) => {
                    if ch == q {
                        quote = None;
                    } else if ch == '\\' && q == '"' {
                        let Some(next) = chars.next() else {
                            return Err(anyhow!("Unfinished escape in air preset '{}'", name));
                        };
                        current.push(next);
                    } else {
                        current.push(ch);
                    }
                }
                None => {
                    if ch.is_whitespace() {
                        if in_token {
                            tokens.push(std::mem::take(&mut current));
                            in_token = false;
                        }
                    } else if ch == '\'' || ch == '"' {
                        quote = Some(ch);
                        in_token = true;
                    } else if ch == '\\' {
                        let Some(next) = chars.next() else {
                            return Err(anyhow!("Unfinished escape in air preset '{}'", name));
                        };
                        current.push(next);
                        in_token = true;
                    } else {
                        current.push(ch);
                        in_token = true;
                    }
                }
            }
        }
        if quote.is_some() {
            return Err(anyhow!("Unclosed quote in air preset '{}'", name));
        }
        if in_token {
            tokens.push(current);
        }
    }
    Ok(tokens)
}

fn parse_preset_args(name: &str, entries: &[String]) -> Result<AirifyArgs> {
    let tokens = split_preset_tokens(name, entries)?;
    let mut argv = Vec::with_capacity(tokens.len() + 2);
    argv.push("walrus".to_string());
    argv.push("__airify_preset__".to_string());
    argv.extend(tokens);
    let parsed = <PresetCli as clap::Parser>::try_parse_from(&argv)
        .map_err(|err| anyhow!("Invalid air preset '{}': {}", name, err))?;
    if parsed.air.preset.is_some() {
        return Err(anyhow!(
            "Air preset '{}' cannot reference another preset with --preset",
            name
        ));
    }
    Ok(parsed.air)
}

fn effective_cli_args(
    args: &AirifyArgs,
    presets: &BTreeMap<String, AirPreset>,
) -> Result<AirifyArgs> {
    let mut effective = args.clone();
    if let Some(name) = args.preset.as_deref() {
        let preset = presets
            .get(name)
            .ok_or_else(|| anyhow!("Unknown air preset '{}'", name))?;
        let parsed = parse_preset_args(name, preset)?;
        effective.apply_lower_precedence(&parsed);
    }
    Ok(effective)
}

/// Apply CLI/preset size and output overrides to the user config before
/// resolution so presets can provide a required size.
pub fn prepare_air_config(air: &mut UserAirConfig, args: &AirifyArgs) -> Result<()> {
    let effective = effective_cli_args(args, &air.presets)?;
    if let Some(size) = effective.size {
        air.size = Some(size);
    }
    if let Some(output) = effective.output {
        air.output = output;
    }
    Ok(())
}

fn validate_blur_mode(mode: BlurMode, radius: Option<u32>) -> Result<()> {
    match mode {
        BlurMode::Auto | BlurMode::BestEffort => {
            if radius.is_some() {
                return Err(anyhow!(
                    "--blur-radius requires --blur-mode fallback or force (got {})",
                    mode.as_str()
                ));
            }
        }
        BlurMode::Fallback => match radius {
            Some(0) | None => {
                return Err(anyhow!(
                    "--blur-mode fallback requires --blur-radius greater than 0"
                ));
            }
            Some(_) => {}
        },
        BlurMode::Force => {
            if radius.is_none() {
                return Err(anyhow!("--blur-mode force requires --blur-radius"));
            }
        }
    }
    Ok(())
}

fn resolve_gen_theme_rect(source: &RgbaImage, spec: &str) -> Result<Option<Rect>> {
    let spec = spec.trim();
    if spec.eq_ignore_ascii_case("no") {
        return Ok(None);
    }
    if spec.is_empty() {
        return Err(anyhow!(
            "Invalid --gen-theme value: expected 'no', '<percent>%', or 'x=...,y=...,w=...,h=...'"
        ));
    }
    let area_spec = if spec.contains('=') {
        parse_dimension_spec(spec).map_err(|err| {
            anyhow!(
                "Invalid --gen-theme area '{}' (expected 'no', '<percent>%', or 'x=...,y=...,w=...,h=...'): {}",
                spec,
                err
            )
        })?
    } else {
        let Some(percent_str) = spec.strip_suffix('%') else {
            return Err(anyhow!(
                "Invalid --gen-theme area '{}' (expected 'no', '<percent>%', or 'x=...,y=...,w=...,h=...')",
                spec
            ));
        };
        let percent: f32 = percent_str
            .trim()
            .parse()
            .map_err(|_| anyhow!("Invalid --gen-theme percentage '{}'", spec))?;
        if !percent.is_finite() || percent <= 0.0 || percent > 100.0 {
            return Err(anyhow!(
                "--gen-theme percentage must be greater than 0 and at most 100 (got '{}')",
                spec
            ));
        }
        let offset = (100.0 - percent) / 2.0;
        format!("{offset}%,{offset}%,{percent}%,{percent}%")
    };
    let rect = Rect::from_percentage_str(&area_spec, source.width(), source.height()).ok_or_else(
        || {
            anyhow!(
                "Invalid --gen-theme area '{}' (expected 'no', '<percent>%', or 'x=...,y=...,w=...,h=...')",
                spec
            )
        },
    )?;
    let x = rect.x.max(0);
    let y = rect.y.max(0);
    if rect.width == 0
        || rect.height == 0
        || x >= source.width() as i32
        || y >= source.height() as i32
    {
        return Err(anyhow!(
            "gen-theme area '{}' is empty or outside the image",
            spec
        ));
    }
    let width = rect.width.min(source.width() - x as u32);
    let height = rect.height.min(source.height() - y as u32);
    Ok(Some(Rect {
        x,
        y,
        width,
        height,
    }))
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
    let (image, blur_rect) = scale_blur_img_rect_radius_region(source, rect, radius, 1.5, feather)?;
    let offset_x = (rect.x - blur_rect.x) as u32;
    let offset_y = (rect.y - blur_rect.y) as u32;
    let evaluation_crop =
        image::imageops::crop_imm(&image, offset_x, offset_y, rect.width, rect.height).to_image();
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
    let effective = effective_cli_args(&args, &resolved.presets)?;
    let size = match &effective.size {
        Some(value) => value
            .parse::<Resolution>()
            .map_err(|_| anyhow!("Invalid size format: '{}'", value))?,
        None => resolved.size,
    };
    let output = effective
        .output
        .clone()
        .unwrap_or_else(|| resolved.output.clone());
    let areas = if effective.area.is_empty() {
        resolved.areas.clone()
    } else {
        effective.area.clone()
    };
    let text_contrast = match effective.text_contrast {
        Some(ratio) => validate_wcag_contrast(ratio).map_err(|message| anyhow!(message))?,
        None => resolved.text_contrast,
    };
    let text_color = effective.text_color.unwrap_or(TextColorArg::Tonal);
    let blur_mode = effective
        .blur_mode
        .or(resolved.blur_mode)
        .unwrap_or_default();
    let blur_radius = effective.blur_radius.or(resolved.blur_radius);
    validate_blur_mode(blur_mode, blur_radius)?;
    let manual_feather_width = effective.feather_width.or(resolved.feather_width);

    let resize_start = Instant::now();
    let source = core_image::resize_img_fill_fast(&args.input, size.width, size.height)
        .with_context(|| format!("Failed to resize input image: {}", args.input))?;
    if debug {
        eprintln!("[airify] decode+resize took {:?}", resize_start.elapsed());
    }
    let mut wallpaper = source.clone();

    let explicit_preset_name = args.preset.as_deref();

    // Legacy flag remains accepted for old scripts but no longer gates pixels.
    let _ = effective.entropy_threshold;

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
            text_color: text_color.into_text_color(),
        };
        let before_report = evaluate_contrast_with_options(&section, &contrast_options);

        let mut applied_candidate: Option<BlurCandidate> = None;
        let mut blur_applied = false;
        let mut effective_blur_radius = 0_u32;
        let blur_reason;
        let report;

        let make_candidate = |radius: u32| -> Result<BlurCandidate> {
            let feather = manual_feather_width
                .unwrap_or_else(|| auto_feather_width(rect.width, rect.height, radius));
            blur_candidate(&source, rect, radius, feather, &contrast_options)
        };

        match blur_mode {
            BlurMode::Force => {
                let radius = blur_radius.expect("validated force blur radius");
                if radius == 0 {
                    blur_reason = "manual_disabled";
                    report = before_report;
                } else if rect.width <= 1 || rect.height <= 1 {
                    blur_reason = "no_candidate";
                    report = before_report;
                } else {
                    let candidate = make_candidate(radius)?;
                    effective_blur_radius = radius;
                    report = candidate.report;
                    applied_candidate = Some(candidate);
                    blur_applied = true;
                    blur_reason = "forced";
                }
            }
            BlurMode::Auto | BlurMode::BestEffort | BlurMode::Fallback => {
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
                        let mut best_effort: Option<BlurCandidate> = None;
                        for radius in steps {
                            let candidate = make_candidate(radius)?;
                            if candidate.report.is_legible() {
                                met = Some(candidate);
                                break;
                            }
                            if blur_mode == BlurMode::BestEffort {
                                let replace = match &best_effort {
                                    Some(best) => insufficient_candidate_is_better(
                                        &candidate.report,
                                        radius,
                                        &best.report,
                                        best.radius,
                                    ),
                                    None => true,
                                };
                                if replace {
                                    best_effort = Some(candidate);
                                }
                            }
                        }
                        if let Some(candidate) = met {
                            effective_blur_radius = candidate.radius;
                            report = candidate.report;
                            applied_candidate = Some(candidate);
                            blur_applied = true;
                            blur_reason = "met_target";
                        } else if blur_mode == BlurMode::BestEffort {
                            if let Some(candidate) = best_effort {
                                effective_blur_radius = candidate.radius;
                                report = candidate.report;
                                applied_candidate = Some(candidate);
                                blur_applied = true;
                                blur_reason = "best_effort";
                            } else {
                                blur_reason = "blur_insufficient";
                                report = before_report;
                            }
                        } else if blur_mode == BlurMode::Fallback {
                            let radius = blur_radius.expect("validated fallback blur radius");
                            let candidate = make_candidate(radius)?;
                            effective_blur_radius = radius;
                            report = candidate.report;
                            applied_candidate = Some(candidate);
                            blur_applied = true;
                            blur_reason = "fallback_radius";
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
        object.insert(
            "blur_mode".to_string(),
            Value::String(blur_mode.as_str().to_string()),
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
                "prefer": text_color.as_str(),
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

    if effective.preview {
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

    // Optional Material Design theme sidecar, quantized from an area of the
    // wallpaper so it stays in harmony with the image.
    let material_theme = if let Some(spec) = &effective.gen_theme {
        match resolve_gen_theme_rect(&source, spec)? {
            None => None,
            Some(rect) => {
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
                let material_mode = effective.material_mode.as_deref().unwrap_or("dark");
                let mode = match material_mode.to_lowercase().as_str() {
                    "light" => Mode::Light,
                    _ => Mode::Dark,
                };
                let material_variant = effective
                    .material_variant
                    .as_deref()
                    .unwrap_or("tonal_spot");
                let theme = generate_theme(source_color, material_variant, mode)?;
                Some(serde_json::to_value(&theme).context("Failed to serialize material theme")?)
            }
        }
    } else {
        None
    };

    let metadata = json!({
        "input": args.input,
        "size": format!("{}x{}", size.width, size.height),
        "output": output,
        "blur_mode": blur_mode.as_str(),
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
