//! Integration tests for composited `air` wallpaper generation.

#![cfg(feature = "wallpaper")]

use clap::CommandFactory;
use image::{Rgba, RgbaImage};
use serde_json::Value;
use std::collections::BTreeMap;
use tempfile::TempDir;
use walrus::commands::airify::{AirifyArgs, TextColorArg, run_airify};
use walrus::commands::helpers::{
    ContrastOptions, TextColor, auto_blur_steps, blend_scrim_in_place, evaluate_contrast,
    evaluate_contrast_with_options, evaluate_text_color,
};
use walrus::config::{AirPreset, BlurMode, Noise, ResolvedAirConfig, TextHueSource};
use walrus::core::dim::{Rect, Resolution};
use walrus::core::image::scale_blur_img_rect_radius;

fn preset_map() -> BTreeMap<String, AirPreset> {
    BTreeMap::from([
        (
            "low".to_string(),
            vec![
                "--blur-mode force".to_string(),
                "--blur-radius 0".to_string(),
                "--feather-width 0".to_string(),
            ],
        ),
        (
            "medium".to_string(),
            vec![
                "--blur-mode force".to_string(),
                "--blur-radius 8".to_string(),
                "--feather-width 8".to_string(),
            ],
        ),
        (
            "high".to_string(),
            vec![
                "--blur-mode force".to_string(),
                "--blur-radius 16".to_string(),
                "--feather-width 16".to_string(),
            ],
        ),
    ])
}

fn resolved(output: &std::path::Path, size: (u32, u32), areas: Vec<String>) -> ResolvedAirConfig {
    ResolvedAirConfig {
        size: Resolution {
            width: size.0,
            height: size.1,
        },
        output: output.to_string_lossy().into_owned(),
        areas,
        blur_mode: None,
        blur_radius: None,
        noise: Noise {
            intensity: 0.0,
            probability: 0.0,
            seed: 0,
        },
        feather_width: None,
        text_contrast: 7.0,
        text_hue_source: TextHueSource::Base,
        presets: preset_map(),
    }
}

fn clear_legacy_overrides(config: &mut ResolvedAirConfig) {
    config.blur_radius = None;
    config.feather_width = None;
}

fn args(input: &std::path::Path) -> AirifyArgs {
    AirifyArgs {
        input: input.to_string_lossy().into_owned(),
        output: None,
        size: None,
        area: Vec::new(),
        gen_theme: None,
        material_variant: None,
        material_mode: None,
        entropy_threshold: None,
        blur_mode: None,
        blur_radius: None,
        feather_width: None,
        preset: None,
        text_color: None,
        text_contrast: None,
        preview: false,
    }
}

#[derive(clap::Parser)]
struct PreviewCli {
    #[command(flatten)]
    air: AirifyArgs,
}

fn read_metadata(output: &std::path::Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap()).unwrap()
}

fn varied_image() -> RgbaImage {
    let mut img = RgbaImage::new(128, 32);
    for y in 0..32 {
        for x in 0..128 {
            let value = ((x * 2 + y * 3) % 256) as u8;
            img.put_pixel(x, y, Rgba([value, value, value, 255]));
        }
    }
    img
}

fn stripe_pattern() -> RgbaImage {
    let mut img = RgbaImage::new(128, 32);
    for y in 0..32 {
        for x in 0..128 {
            let value = if (x / 16) % 2 == 0 { 20 } else { 235 };
            img.put_pixel(x, y, Rgba([value, value, value, 255]));
        }
    }
    img
}

fn band_pattern() -> RgbaImage {
    // Light background with a 16px mid-gray band whose cell means sit just
    // below the black-text threshold: the raw crop fails the target, but
    // blur pulls the band cell means up and the target is met.
    let mut img = RgbaImage::from_pixel(128, 32, Rgba([235, 235, 235, 255]));
    for y in 0..32 {
        for x in 48..64 {
            img.put_pixel(x, y, Rgba([145, 145, 145, 255]));
        }
    }
    img
}

fn sky_gradient() -> RgbaImage {
    let mut img = RgbaImage::new(128, 32);
    for y in 0..32 {
        for x in 0..128 {
            let value = (190 + (x * 40 / 127)) as u8;
            img.put_pixel(x, y, Rgba([value, value, value, 255]));
        }
    }
    img
}

fn assert_css_alpha(alpha: f64) {
    assert!((0.0..=1.0).contains(&alpha), "alpha out of range: {alpha}");
    assert!(
        (((alpha * 100.0).round() / 100.0) - alpha).abs() < 1e-4,
        "alpha is not rounded for CSS: {alpha}"
    );
}

fn assert_scrim_reaches_target(
    wallpaper: &RgbaImage,
    rect: &Value,
    polarity: &str,
    color: [u8; 3],
    alpha: f32,
) {
    let x = rect["x"].as_u64().unwrap() as u32;
    let y = rect["y"].as_u64().unwrap() as u32;
    let width = rect["width"].as_u64().unwrap() as u32;
    let height = rect["height"].as_u64().unwrap() as u32;
    let mut crop = image::imageops::crop_imm(wallpaper, x, y, width, height).to_image();
    blend_scrim_in_place(&mut crop, color, alpha);
    let report = evaluate_contrast(&crop);
    let pass_rate = match polarity {
        "light_text" => report.light_text.pass_rate,
        "dark_text" => report.dark_text.pass_rate,
        other => panic!("unknown polarity {other}"),
    };
    assert!(
        pass_rate + 1e-6 >= report.required_pass_rate,
        "{polarity} scrim alpha {alpha} only reached pass rate {pass_rate} (needed {})",
        report.required_pass_rate
    );
}

fn assert_metadata_scrims_work(wallpaper: &RgbaImage, area: &Value) {
    let rect = &area["rect"];
    assert!(!area["scrim_applied"].as_bool().unwrap());
    for (polarity, color) in [("light_text", [0, 0, 0]), ("dark_text", [255, 255, 255])] {
        let scrim = &area["scrim"][polarity];
        assert_eq!(
            scrim["color"].as_str().unwrap(),
            if polarity == "light_text" {
                "#000000"
            } else {
                "#ffffff"
            }
        );
        let alpha = scrim["alpha"].as_f64().unwrap();
        assert_css_alpha(alpha);
        assert_scrim_reaches_target(wallpaper, rect, polarity, color, alpha as f32);
    }
}

fn parse_hex_color(hex: &str) -> [u8; 3] {
    assert!(hex.starts_with('#') && hex.len() == 7, "bad hex {hex}");
    let parse = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).unwrap();
    [parse(1..3), parse(3..5), parse(5..7)]
}

fn area_crop(wallpaper: &RgbaImage, rect: &Value) -> RgbaImage {
    let x = rect["x"].as_u64().unwrap() as u32;
    let y = rect["y"].as_u64().unwrap() as u32;
    let width = rect["width"].as_u64().unwrap() as u32;
    let height = rect["height"].as_u64().unwrap() as u32;
    image::imageops::crop_imm(wallpaper, x, y, width, height).to_image()
}

fn assert_metadata_text_works(wallpaper: &RgbaImage, area: &Value) {
    let rect = &area["rect"];
    let text = &area["text"];
    let color_hex = text["foreground"].as_str().unwrap();
    let color = parse_hex_color(color_hex);
    let mode = text["mode"].as_str().unwrap();
    let reason = text["fallback_reason"].as_str();
    match mode {
        "same_hue" => {
            assert!(reason.is_none());
            assert_ne!(color, [0, 0, 0]);
            assert_ne!(color, [255, 255, 255]);
        }
        "fallback_bw" => {
            assert!([color == [0, 0, 0], color == [255, 255, 255]].contains(&true));
            assert!(matches!(
                reason,
                Some("low_seed_chroma" | "same_hue_unattainable" | "black_white_preferred")
            ));
        }
        other => panic!("unknown text mode {other}"),
    }
    let pass_rate = text["pass_rate"].as_f64().unwrap() as f32;
    assert!((0.0..=1.0).contains(&pass_rate));
    assert!(text["min_contrast"].as_f64().unwrap() > 1.0);
    assert!(matches!(
        text["hue_source"].as_str(),
        Some("base" | "primary" | "secondary" | "tertiary")
    ));

    let target = area["contrast"]["target"].as_f64().unwrap() as f32;
    assert_eq!(target, 7.0);
    let crop = area_crop(wallpaper, rect);
    let actual = evaluate_text_color(&crop, color, target);
    assert!(
        (actual.pass_rate - pass_rate).abs() < 1e-3,
        "metadata pass_rate {pass_rate} != actual {} for {color_hex}",
        actual.pass_rate
    );

    let scrim = &text["scrim"];
    let scrim_hex = scrim["background"].as_str().unwrap();
    let scrim_color = parse_hex_color(scrim_hex);
    let alpha = scrim["alpha"].as_f64().unwrap();
    assert_css_alpha(alpha);
    let mut blended = crop;
    blend_scrim_in_place(&mut blended, scrim_color, alpha as f32);
    let after = evaluate_text_color(&blended, color, target);
    assert!(
        after.pass_rate + 1e-6 >= 0.9,
        "text {} with scrim {scrim_hex}@{alpha} only reached {}",
        text["foreground"].as_str().unwrap(),
        after.pass_rate
    );
}

fn assert_metadata_text_and_scrims_work(wallpaper: &RgbaImage, area: &Value) {
    assert_metadata_scrims_work(wallpaper, area);
    assert_metadata_text_works(wallpaper, area);
}

#[test]
fn air_writes_wallpaper_and_metadata() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = RgbaImage::from_pixel(32, 32, Rgba([210, 210, 210, 255]));
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (32, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );

    run_airify(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper.dimensions(), (32, 32));
    assert_eq!(wallpaper, source);
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert_eq!(area["preset"].as_str().unwrap(), "auto");
    assert!(!area["blur_applied"].as_bool().unwrap());
    assert!(!area["processed"].as_bool().unwrap());
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 0);
    assert_eq!(area["blur_reason"].as_str().unwrap(), "already_legible");
    assert_eq!(area["feather_width"].as_u64().unwrap(), 0);
    assert!(area["base"].as_str().is_some());
    assert!(area["primary"].as_str().is_some());
    assert_eq!(area["contrast"]["target"].as_f64().unwrap(), 7.0);
    assert_eq!(area["text"]["mode"].as_str().unwrap(), "fallback_bw");
    assert_eq!(
        area["text"]["fallback_reason"].as_str().unwrap(),
        "low_seed_chroma"
    );
    assert_eq!(area["text"]["foreground"].as_str().unwrap(), "#000000");
    assert!(!area["text"]["should_use_scrim"].as_bool().unwrap());
    assert_eq!(
        area["contrast"]["required_pass_rate"].as_f64().unwrap(),
        0.9
    );
    assert_eq!(
        area["contrast"]["dark_text"]["pass_rate"].as_f64().unwrap(),
        1.0
    );
    assert_eq!(area["scrim"]["dark_text"]["alpha"].as_f64().unwrap(), 0.0);
    assert!(area["scrim"]["light_text"]["alpha"].as_f64().unwrap() > 0.0);
    assert_metadata_text_and_scrims_work(&wallpaper, area);
}

#[test]
fn air_leaves_legible_sky_untouched() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = sky_gradient();
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=sky,x=0,y=0,w=100%,h=100%".to_string()],
    );

    run_airify(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper, source);
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["sky"];
    assert!(!area["blur_applied"].as_bool().unwrap());
    assert!(!area["processed"].as_bool().unwrap());
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 0);
    assert_eq!(area["blur_reason"].as_str().unwrap(), "already_legible");
    assert!(area["contrast"]["dark_text"]["pass_rate"].as_f64().unwrap() >= 0.9);
    assert_eq!(area["scrim"]["dark_text"]["alpha"].as_f64().unwrap(), 0.0);
    assert_metadata_text_and_scrims_work(&wallpaper, area);
}

#[test]
fn air_uniform_midtone_uses_metadata_without_blur() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = RgbaImage::from_pixel(128, 32, Rgba([128, 128, 128, 255]));
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=mid,x=0,y=0,w=100%,h=100%".to_string()],
    );

    run_airify(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper, source);
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["mid"];
    assert!(!area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_reason"].as_str().unwrap(), "blur_insufficient");
    assert_eq!(area["text"]["mode"].as_str().unwrap(), "fallback_bw");
    assert!(area["text"]["should_use_scrim"].as_bool().unwrap());
    assert!(area["text"]["scrim"]["alpha"].as_f64().unwrap() > 0.0);
    assert_metadata_text_and_scrims_work(&wallpaper, area);
}

#[test]
fn air_textured_pattern_blurs_when_blur_meets_target() {
    // The band pattern fails the raw target but blur pulls the band cell
    // means above the threshold, so the blur is kept and the target is met.
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = band_pattern();
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );

    run_airify(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert!(
        wallpaper
            .pixels()
            .zip(source.pixels())
            .any(|(left, right)| left != right)
    );
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert!(area["blur_applied"].as_bool().unwrap());
    assert!(area["processed"].as_bool().unwrap());
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 2);
    assert_eq!(area["blur_reason"].as_str().unwrap(), "met_target");
    assert_eq!(area["feather_width"].as_u64().unwrap(), 4);
    assert!(area["contrast"]["dark_text"]["pass_rate"].as_f64().unwrap() >= 0.9);
    assert_metadata_text_and_scrims_work(&wallpaper, area);
}

#[test]
fn air_blur_discarded_when_it_fails_target_contrast() {
    // A stripe pattern that blur cannot fix: neither black nor white text
    // reaches 7:1 on the blurred cell means, so the blur must be discarded
    // and the area must stay pixel-identical to the source.
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = stripe_pattern();
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );

    run_airify(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper, source);
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert!(!area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_reason"].as_str().unwrap(), "blur_insufficient");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 0);
}

#[test]
fn air_best_effort_mode_keeps_best_partial_blur() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = stripe_pattern();
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut air_args = args(&input);
    air_args.blur_mode = Some(BlurMode::BestEffort);

    run_airify(air_args, &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert!(
        wallpaper
            .pixels()
            .zip(source.pixels())
            .any(|(left, right)| left != right),
        "kept blur should alter pixels"
    );
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert!(area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_mode"].as_str().unwrap(), "best_effort");
    assert_eq!(area["blur_reason"].as_str().unwrap(), "best_effort");
    assert!(area["blur_radius"].as_u64().unwrap() > 0);
    assert!(area["text"]["should_use_scrim"].as_bool().unwrap());
    assert!(area["text"]["scrim"]["alpha"].as_f64().unwrap() > 0.0);
}

#[test]
fn air_fallback_mode_uses_fixed_radius_only_after_auto_fails() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = stripe_pattern();
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut air_args = args(&input);
    air_args.blur_mode = Some(BlurMode::Fallback);
    air_args.blur_radius = Some(6);

    run_airify(air_args, &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert!(
        wallpaper
            .pixels()
            .zip(source.pixels())
            .any(|(left, right)| left != right),
        "fallback radius should be applied and kept"
    );
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert_eq!(area["blur_mode"].as_str().unwrap(), "fallback");
    assert_eq!(area["blur_reason"].as_str().unwrap(), "fallback_radius");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 6);
    assert_eq!(area["feather_width"].as_u64().unwrap(), 12);
    assert!(area["blur_applied"].as_bool().unwrap());
}

#[test]
fn air_fallback_mode_keeps_meeting_auto_candidate_over_fallback() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    band_pattern().save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut air_args = args(&input);
    air_args.blur_mode = Some(BlurMode::Fallback);
    air_args.blur_radius = Some(12);

    run_airify(air_args, &config).unwrap();

    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert_eq!(area["blur_reason"].as_str().unwrap(), "met_target");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 2);
    assert_eq!(area["feather_width"].as_u64().unwrap(), 4);
}

#[test]
fn air_fallback_mode_leaves_already_legible_area_untouched() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = sky_gradient();
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=sky,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut air_args = args(&input);
    air_args.blur_mode = Some(BlurMode::Fallback);
    air_args.blur_radius = Some(8);

    run_airify(air_args, &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper, source);
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["sky"];
    assert!(!area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_reason"].as_str().unwrap(), "already_legible");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 0);
}

#[test]
fn air_blur_mode_rejects_invalid_radius_combinations() {
    let tmp = TempDir::new().unwrap();
    let output = tmp.path().join("wallpaper.png");
    let config = resolved(&output, (32, 32), Vec::new());
    let cases = [
        (BlurMode::Auto, Some(4), "--blur-radius requires"),
        (BlurMode::BestEffort, Some(4), "--blur-radius requires"),
        (BlurMode::Fallback, None, "fallback requires"),
        (BlurMode::Fallback, Some(0), "fallback requires"),
        (BlurMode::Force, None, "force requires"),
    ];
    for (mode, radius, expected) in cases {
        let mut air_args = args(std::path::Path::new("input.png"));
        air_args.blur_mode = Some(mode);
        air_args.blur_radius = radius;
        let err = run_airify(air_args, &config).unwrap_err().to_string();
        assert!(
            err.contains(expected),
            "mode {mode:?} radius {radius:?}: unexpected error {err:?}"
        );
    }
}

#[test]
fn air_text_color_black_white_skips_tonal_text() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = RgbaImage::from_pixel(128, 32, Rgba([205, 222, 240, 255]));
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=sky,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut air_args = args(&input);
    air_args.text_color = Some(TextColorArg::BlackWhite);

    run_airify(air_args, &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["sky"];
    assert_eq!(area["text"]["mode"].as_str().unwrap(), "fallback_bw");
    assert_eq!(
        area["text"]["fallback_reason"].as_str().unwrap(),
        "black_white_preferred"
    );
    assert_eq!(area["text"]["prefer"].as_str().unwrap(), "black_white");
    assert!(matches!(
        area["text"]["foreground"].as_str(),
        Some("#000000" | "#FFFFFF")
    ));
    assert_metadata_text_and_scrims_work(&wallpaper, area);
}

#[test]
fn air_new_flags_parse_from_cli() {
    let cli = <PreviewCli as clap::Parser>::try_parse_from([
        "walrus",
        "input.png",
        "--blur-mode",
        "best_effort",
        "--text-color",
        "black_white",
        "--text-contrast",
        "4.5",
    ])
    .unwrap();
    assert_eq!(cli.air.blur_mode, Some(BlurMode::BestEffort));
    assert_eq!(cli.air.text_color, Some(TextColorArg::BlackWhite));
    assert_eq!(cli.air.text_contrast, Some(4.5));
    assert!(
        <PreviewCli as clap::Parser>::try_parse_from([
            "walrus",
            "input.png",
            "--blur-keep-insufficient",
        ])
        .is_err(),
        "removed --blur-keep-insufficient flag must not parse"
    );
}

#[test]
fn air_cli_groups_options_and_documents_wcag_contrast() {
    let mut command = <PreviewCli as CommandFactory>::command();
    let help = command.render_long_help().to_string();
    assert!(help.contains("Wallpaper options:"));
    assert!(help.contains("Blur options:"));
    assert!(help.contains("Text options:"));
    assert!(help.contains("Material theme options:"));
    assert!(help.contains("Diagnostics:"));
    assert!(help.contains("--text-color <TEXT_COLOR>"));
    assert!(help.contains("--text-contrast <WCAG_RATIO>"));
    assert!(help.contains("--blur-mode <BLUR_MODE>"));
    assert!(help.contains("automatic blur steps; discard blur if the contrast target is not met"));
    assert!(help.contains(
        "automatic steps first; if none meets the target, apply --blur-radius and keep it"
    ));
    assert!(help.contains("skip automatic steps; always apply and keep --blur-radius"));
    assert!(help.contains(
        "automatic steps first; if none meets the target, keep the best failed candidate"
    ));
    assert!(help.contains("WCAG"));
    assert!(!help.contains("--scrim-text"));
    assert!(!help.contains("--blur-keep-insufficient"));
}

#[test]
fn air_text_contrast_cli_overrides_config() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = RgbaImage::from_pixel(128, 32, Rgba([205, 222, 240, 255]));
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=sky,x=0,y=0,w=100%,h=100%".to_string()],
    );
    assert_eq!(config.text_contrast, 7.0);
    let mut air_args = args(&input);
    air_args.text_contrast = Some(4.5);

    run_airify(air_args, &config).unwrap();

    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["sky"];
    assert_eq!(area["contrast"]["target"].as_f64().unwrap(), 4.5);
    let foreground = parse_hex_color(area["text"]["foreground"].as_str().unwrap());
    let crop = area_crop(&image::open(&output).unwrap().to_rgba8(), &area["rect"]);
    let actual = evaluate_text_color(&crop, foreground, 4.5);
    assert!(actual.pass_rate + 1e-6 >= 0.9);
}

#[test]
fn air_text_contrast_rejects_invalid_wcag_ratio() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    RgbaImage::from_pixel(32, 32, Rgba([205, 222, 240, 255]))
        .save(&input)
        .unwrap();
    let config = resolved(
        &output,
        (32, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut air_args = args(&input);
    air_args.text_contrast = Some(22.0);
    let err = run_airify(air_args, &config).unwrap_err();
    assert!(err.to_string().contains("WCAG"), "unexpected error: {err}");
    assert!(
        <PreviewCli as clap::Parser>::try_parse_from([
            "walrus",
            "input.png",
            "--text-contrast",
            "0.5",
        ])
        .is_err()
    );
}

#[test]
fn air_metadata_built_from_single_pass_not_final_wallpaper() {
    // Blur is kept (band cell means pulled above the threshold), then noise
    // is applied to the composited crop, so final wallpaper pixels differ
    // from the pure blurred crop. Metadata must come from the single
    // raw-or-blurred crop report, not a re-crop of the noisy final pixels.
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = band_pattern();
    source.save(&input).unwrap();
    let mut config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    config.noise = Noise {
        intensity: 0.1,
        probability: 0.5,
        seed: 1,
    };

    run_airify(args(&input), &config).unwrap();

    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert!(area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_reason"].as_str().unwrap(), "met_target");
    let radius = area["blur_radius"].as_u64().unwrap() as u32;
    assert!(auto_blur_steps(128, 32).contains(&radius));

    // Expected report: the pure blurred crop (noise excluded).
    let rect = Rect {
        x: 0,
        y: 0,
        width: 128,
        height: 32,
    };
    let blurred = scale_blur_img_rect_radius(&source, rect, radius, 1.5).unwrap();
    let report = evaluate_contrast_with_options(
        &blurred,
        &ContrastOptions {
            target_contrast: 7.0,
            hue_seed: None,
            text_color: TextColor::Tonal,
        },
    );
    let expected = (report.text.min_contrast as f64 * 100.0).round() / 100.0;
    let reported = area["text"]["min_contrast"].as_f64().unwrap();
    assert!(
        (reported - expected).abs() < 0.01,
        "metadata min_contrast {reported} should match the single-pass blurred report {expected}"
    );
}

#[test]
fn air_recommends_hue_preserving_text_at_aaa_contrast() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = RgbaImage::from_pixel(128, 32, Rgba([205, 222, 240, 255]));
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=sky,x=0,y=0,w=100%,h=100%".to_string()],
    );

    run_airify(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper, source);
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["sky"];
    assert_eq!(area["text"]["mode"].as_str().unwrap(), "same_hue");
    assert_eq!(area["text"]["fallback_reason"], Value::Null);
    assert_eq!(area["text"]["hue_source"].as_str().unwrap(), "base");
    assert!(area["text"]["pass_rate"].as_f64().unwrap() >= 0.9);
    assert!(area["text"]["min_contrast"].as_f64().unwrap() >= 7.0);

    let seed = walrus::color::hct::parse_color(area["base"].as_str().unwrap()).unwrap();
    let text = parse_hex_color(area["text"]["foreground"].as_str().unwrap());
    let actual = walrus::color::hct::from_rgba(text[0], text[1], text[2], 255);
    let mut drift = (actual.hue() - seed.hue()) % 360.0;
    if drift > 180.0 {
        drift -= 360.0;
    } else if drift < -180.0 {
        drift += 360.0;
    }
    assert!(drift.abs() <= 5.0 + 1e-3, "hue drift {drift}");
    assert!(actual.chroma() >= 8.0);
    assert_metadata_text_and_scrims_work(&wallpaper, area);
}

#[test]
fn air_falls_back_to_bw_when_same_hue_cannot_reach_target() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = RgbaImage::from_pixel(128, 32, Rgba([110, 140, 170, 255]));
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=mid,x=0,y=0,w=100%,h=100%".to_string()],
    );

    run_airify(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["mid"];
    assert_eq!(area["text"]["mode"].as_str().unwrap(), "fallback_bw");
    assert_eq!(
        area["text"]["fallback_reason"].as_str().unwrap(),
        "same_hue_unattainable"
    );
    assert!(matches!(
        area["text"]["foreground"].as_str(),
        Some("#000000" | "#FFFFFF")
    ));
    assert!(area["text"]["scrim"]["alpha"].as_f64().unwrap() > 0.0);
    assert_metadata_text_and_scrims_work(&wallpaper, area);
}

#[test]
fn air_text_config_and_seed_source_are_reflected_in_metadata() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let mut source = RgbaImage::new(128, 32);
    for y in 0..32 {
        for x in 0..128 {
            let rgb = if x < 96 {
                [205, 222, 240]
            } else {
                [140, 180, 220]
            };
            source.put_pixel(x, y, Rgba([rgb[0], rgb[1], rgb[2], 255]));
        }
    }
    source.save(&input).unwrap();
    let mut config = resolved(
        &output,
        (128, 32),
        vec!["name=sky,x=0,y=0,w=100%,h=100%".to_string()],
    );
    config.text_contrast = 4.5;
    config.text_hue_source = TextHueSource::Primary;

    run_airify(args(&input), &config).unwrap();

    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["sky"];
    assert_eq!(area["contrast"]["target"].as_f64().unwrap(), 4.5);
    assert_eq!(area["text"]["hue_source"].as_str().unwrap(), "primary");
    assert_eq!(area["text"]["mode"].as_str().unwrap(), "same_hue");
    let seed = walrus::color::hct::parse_color(area["primary"].as_str().unwrap()).unwrap();
    let text = parse_hex_color(area["text"]["foreground"].as_str().unwrap());
    let actual = walrus::color::hct::from_rgba(text[0], text[1], text[2], 255);
    let mut drift = (actual.hue() - seed.hue()) % 360.0;
    if drift > 180.0 {
        drift -= 360.0;
    } else if drift < -180.0 {
        drift += 360.0;
    }
    assert!(drift.abs() <= 5.0 + 1e-3, "hue drift {drift}");
}

#[test]
fn air_hidden_entropy_threshold_does_not_gate_pixels() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = band_pattern();
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut air_args = args(&input);
    air_args.entropy_threshold = Some(1000.0);

    run_airify(air_args, &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert!(area["blur_applied"].as_bool().unwrap());
    assert!(
        wallpaper
            .pixels()
            .zip(source.pixels())
            .any(|(left, right)| left != right)
    );
}

#[test]
fn air_force_blur_radius_is_true_final_pixels_and_zero_disables() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    band_pattern().save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );

    let mut manual = args(&input);
    manual.blur_mode = Some(BlurMode::Force);
    manual.blur_radius = Some(4);
    manual.feather_width = Some(3);
    run_airify(manual, &config).unwrap();
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert!(area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_mode"].as_str().unwrap(), "force");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 4);
    assert_eq!(area["blur_reason"].as_str().unwrap(), "forced");
    assert_eq!(area["feather_width"].as_u64().unwrap(), 3);

    let disabled_output = tmp.path().join("disabled.png");
    let disabled_config = resolved(
        &disabled_output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut disabled = args(&input);
    disabled.blur_mode = Some(BlurMode::Force);
    disabled.blur_radius = Some(0);
    run_airify(disabled, &disabled_config).unwrap();
    let wallpaper = image::open(&disabled_output).unwrap().to_rgba8();
    assert_eq!(wallpaper, band_pattern());
    let metadata = read_metadata(&disabled_output);
    let area = &metadata["areas"]["top"];
    assert!(!area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 0);
    assert_eq!(area["blur_reason"].as_str().unwrap(), "manual_disabled");
}

#[test]
fn air_cli_knobs_override_config() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    band_pattern().save(&input).unwrap();
    let mut config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    config.blur_mode = Some(BlurMode::Force);
    config.blur_radius = Some(0);
    config.feather_width = Some(0);
    let mut air_args = args(&input);
    air_args.blur_radius = Some(2);
    air_args.feather_width = Some(2);

    run_airify(air_args, &config).unwrap();

    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert_eq!(area["preset"].as_str().unwrap(), "auto");
    assert!(area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 2);
    assert_eq!(area["feather_width"].as_u64().unwrap(), 2);
}

#[test]
fn air_explicit_preset_applies_manual_values() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    sky_gradient().save(&input).unwrap();
    let mut config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    clear_legacy_overrides(&mut config);
    let mut air_args = args(&input);
    air_args.preset = Some("high".to_string());

    run_airify(air_args, &config).unwrap();

    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert_eq!(area["preset"].as_str().unwrap(), "high");
    assert!(area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 16);
    assert_eq!(area["feather_width"].as_u64().unwrap(), 16);
    assert_eq!(area["blur_reason"].as_str().unwrap(), "forced");
}

#[test]
fn air_explicit_low_preset_disables_automatic_blur() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = stripe_pattern();
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut air_args = args(&input);
    air_args.preset = Some("low".to_string());

    run_airify(air_args, &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper, source);
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert_eq!(area["preset"].as_str().unwrap(), "low");
    assert!(!area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_reason"].as_str().unwrap(), "manual_disabled");
}

#[test]
fn air_automatic_preset_is_recorded_as_auto() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    varied_image().save(&input).unwrap();
    let mut config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    clear_legacy_overrides(&mut config);

    run_airify(args(&input), &config).unwrap();

    let metadata = read_metadata(&output);
    assert_eq!(metadata["areas"]["top"]["preset"].as_str().unwrap(), "auto");
}

#[test]
fn air_unknown_preset_returns_error() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    varied_image().save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut air_args = args(&input);
    air_args.preset = Some("missing".to_string());

    assert!(run_airify(air_args, &config).is_err());
}

#[test]
fn air_preset_overrides_config_defaults() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    band_pattern().save(&input).unwrap();
    let user: walrus::config::UserAirConfig = serde_json::from_value(serde_json::json!({
        "size": "128x32",
        "blur_mode": "force",
        "blur_radius": 7,
        "feather_width": 9,
        "text_contrast": 5.0
    }))
    .unwrap();
    let mut config = user.resolve().unwrap();
    assert_eq!(config.blur_mode, Some(BlurMode::Force));
    assert_eq!(config.blur_radius, Some(7));
    assert_eq!(config.feather_width, Some(9));
    config.output = output.to_string_lossy().into_owned();
    config.areas = vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()];
    config.presets.insert(
        "high".to_string(),
        vec![
            "--blur-mode force".to_string(),
            "--blur-radius 16".to_string(),
            "--feather-width 16".to_string(),
            "--text-contrast 4.5".to_string(),
        ],
    );
    let mut air_args = args(&input);
    air_args.preset = Some("high".to_string());

    run_airify(air_args, &config).unwrap();

    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert_eq!(area["preset"].as_str().unwrap(), "high");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 16);
    assert_eq!(area["feather_width"].as_u64().unwrap(), 16);
    assert_eq!(area["contrast"]["target"].as_f64().unwrap(), 4.5);
    assert!(area["blur_applied"].as_bool().unwrap());
}

#[test]
fn air_composites_multiple_areas_in_order() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = band_pattern();
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (128, 32),
        vec![
            "name=first,x=0,y=0,w=128,h=32".to_string(),
            "name=second,x=0,y=0,w=16,h=16".to_string(),
        ],
    );

    run_airify(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper.dimensions(), (128, 32));
    let metadata = read_metadata(&output);
    assert!(
        metadata["areas"]["first"]["blur_applied"]
            .as_bool()
            .unwrap()
    );
    assert!(
        !metadata["areas"]["second"]["blur_applied"]
            .as_bool()
            .unwrap()
    );
    assert_eq!(
        metadata["areas"]["second"]["blur_reason"].as_str().unwrap(),
        "already_legible"
    );
    assert_metadata_text_and_scrims_work(&wallpaper, &metadata["areas"]["first"]);
}

#[test]
fn air_blur_feathers_outward_beyond_area() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = varied_image();
    source.save(&input).unwrap();
    let mut config = resolved(
        &output,
        (128, 32),
        vec!["name=mid,x=32,y=8,w=64,h=16".to_string()],
    );
    config.text_contrast = 1.0;
    let mut air_args = args(&input);
    air_args.blur_mode = Some(BlurMode::Force);
    air_args.blur_radius = Some(4);

    run_airify(air_args, &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["mid"];
    assert!(area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 4);
    assert_eq!(area["feather_width"].as_u64().unwrap(), 8);

    let changed: Vec<(u32, u32)> = wallpaper
        .enumerate_pixels()
        .filter_map(|(x, y, pixel)| (pixel != source.get_pixel(x, y)).then_some((x, y)))
        .collect();
    assert!(!changed.is_empty());
    // Blur extends outside the requested 32..96 x 8..24 area into the feather halo.
    assert!(
        changed
            .iter()
            .any(|&(x, y)| !(32..96).contains(&x) || !(8..24).contains(&y)),
        "blur did not feather beyond the area rectangle"
    );
    // Far outside the 8px feather halo remains untouched.
    assert!(
        changed
            .iter()
            .all(|&(x, y)| { (24..104).contains(&x) && (0..32).contains(&y) })
    );
}

#[test]
fn air_preset_supports_all_cli_options_and_cli_overrides() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    sky_gradient().save(&input).unwrap();
    let mut config = resolved(&output, (128, 32), Vec::new());
    config.presets.insert(
        "custom".to_string(),
        vec![
            "--area name=top,x=0,y=0,w=100%,h=100%".to_string(),
            "--blur-mode force".to_string(),
            "--blur-radius 4".to_string(),
            "--text-contrast 4.5".to_string(),
            "--text-color black_white".to_string(),
            "--gen-theme no".to_string(),
        ],
    );
    let mut air_args = args(&input);
    air_args.preset = Some("custom".to_string());

    run_airify(air_args, &config).unwrap();

    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert_eq!(area["preset"].as_str().unwrap(), "custom");
    assert_eq!(area["blur_mode"].as_str().unwrap(), "force");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 4);
    assert_eq!(area["contrast"]["target"].as_f64().unwrap(), 4.5);
    assert_eq!(area["text"]["prefer"].as_str().unwrap(), "black_white");
    assert!(metadata["material_theme"].is_null());

    let output_cli = tmp.path().join("wallpaper-cli.png");
    let output_cli_str = output_cli.to_string_lossy().into_owned();
    config.output = output_cli_str;
    let mut cli_args = args(&input);
    cli_args.preset = Some("custom".to_string());
    cli_args.blur_radius = Some(2);
    cli_args.text_contrast = Some(3.0);
    cli_args.text_color = Some(TextColorArg::Tonal);
    cli_args.gen_theme = Some("80%".to_string());

    run_airify(cli_args, &config).unwrap();

    let metadata = read_metadata(&output_cli);
    let area = &metadata["areas"]["top"];
    assert_eq!(area["blur_mode"].as_str().unwrap(), "force");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 2);
    assert_eq!(area["contrast"]["target"].as_f64().unwrap(), 3.0);
    assert_eq!(area["text"]["prefer"].as_str().unwrap(), "tonal");
    assert!(metadata["material_theme"].is_object());
}

#[test]
fn air_invalid_preset_tokens_are_reported() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    sky_gradient().save(&input).unwrap();
    let mut config = resolved(
        &output,
        (128, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    config
        .presets
        .insert("bad".to_string(), vec!["--not-an-option".to_string()]);
    let mut air_args = args(&input);
    air_args.preset = Some("bad".to_string());

    let err = run_airify(air_args.clone(), &config)
        .unwrap_err()
        .to_string();
    assert!(err.contains("Invalid air preset 'bad'"), "{err}");

    config
        .presets
        .insert("recursive".to_string(), vec!["--preset high".to_string()]);
    air_args.preset = Some("recursive".to_string());
    let err = run_airify(air_args, &config).unwrap_err().to_string();
    assert!(err.contains("cannot reference another preset"), "{err}");
}

#[test]
fn air_preset_can_supply_size_and_output_before_resolution() {
    let mut user: walrus::config::UserAirConfig = serde_json::from_value(serde_json::json!({
        "presets": {
            "small": ["--size 64x32", "--output front.png"]
        }
    }))
    .unwrap();
    let mut air_args = args(std::path::Path::new("input.png"));
    air_args.preset = Some("small".to_string());

    walrus::commands::airify::prepare_air_config(&mut user, &air_args).unwrap();
    assert_eq!(user.size.as_deref(), Some("64x32"));
    assert_eq!(user.output, "front.png");

    air_args.size = Some("128x32".to_string());
    air_args.output = Some("cli.png".to_string());
    walrus::commands::airify::prepare_air_config(&mut user, &air_args).unwrap();
    assert_eq!(user.size.as_deref(), Some("128x32"));
    assert_eq!(user.output, "cli.png");
}

#[test]
fn air_gen_theme_accepts_no_center_percent_and_explicit_area() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    sky_gradient().save(&input).unwrap();

    let run_with_spec = |name: &str, spec: &str| {
        let output = tmp.path().join(format!("{name}.png"));
        let config = resolved(
            &output,
            (128, 32),
            vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
        );
        let mut air_args = args(&input);
        air_args.gen_theme = Some(spec.to_string());
        let result = run_airify(air_args, &config);
        (result, output)
    };

    let (result, output_no) = run_with_spec("no", "no");
    result.unwrap();
    assert!(read_metadata(&output_no)["material_theme"].is_null());

    let (result, output_pct) = run_with_spec("percent", "80%");
    result.unwrap();
    let centered = read_metadata(&output_pct)["material_theme"].clone();
    assert!(centered.is_object());

    let (result, output_explicit) = run_with_spec("explicit", "x=10%,y=10%,w=80%,h=80%");
    result.unwrap();
    let explicit = read_metadata(&output_explicit)["material_theme"].clone();
    assert_eq!(centered, explicit);

    for invalid in [
        "0%",
        "101%",
        "bad",
        "10%,10%,80%,80%",
        "x=10%,y=10%,w=80%",
        "x=10%, y=10%,w=80%,h=80%",
        "name=top,x=10%,y=10%,w=80%,h=80%",
    ] {
        let (result, _) = run_with_spec("invalid", invalid);
        assert!(result.is_err(), "expected {invalid:?} to fail");
    }
}

#[test]
fn air_preview_draws_centered_glyphs() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let plain_output = tmp.path().join("plain.png");
    let preview_output = tmp.path().join("preview.png");
    let source = RgbaImage::from_pixel(32, 32, Rgba([100, 100, 100, 255]));
    source.save(&input).unwrap();
    let plain_config = resolved(
        &plain_output,
        (32, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let preview_config = resolved(
        &preview_output,
        (32, 32),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );

    run_airify(args(&input), &plain_config).unwrap();
    let mut preview_args = args(&input);
    preview_args.preview = true;
    run_airify(preview_args, &preview_config).unwrap();

    let plain = image::open(&plain_output).unwrap().to_rgba8();
    let preview = image::open(&preview_output).unwrap().to_rgba8();
    assert_eq!(plain, source);
    let changed: Vec<(u32, u32)> = preview
        .pixels()
        .zip(plain.pixels())
        .enumerate()
        .filter_map(|(index, (preview_pixel, plain_pixel))| {
            if preview_pixel != plain_pixel {
                Some(((index as u32 % 32), (index as u32 / 32)))
            } else {
                None
            }
        })
        .collect();
    assert!(!changed.is_empty());
    // All changed pixels lie inside the area rect.
    assert!(changed.iter().all(|(x, y)| *x < 32 && *y < 32));
    // The gray input is light enough to prefer white text, so visibly lighter
    // text pixels appear in the preview.
    assert!(
        changed
            .iter()
            .any(|(x, y)| preview.get_pixel(*x, *y)[0] > 150)
    );
    // The run is centered horizontally in the rect, not flush to an edge.
    let min_x = changed.iter().map(|(x, _)| *x).min().unwrap();
    let max_x = changed.iter().map(|(x, _)| *x).max().unwrap();
    let center = (min_x + max_x) as f32 / 2.0;
    assert!(
        (center - 16.0).abs() < 4.0,
        "text center {center} not near rect center 16"
    );
    assert!(
        min_x > 0 && max_x < 31,
        "text span {min_x}..{max_x} touches an edge"
    );
    // Bitmap font is 7px wide per glyph; "top" (3 glyphs + 2 spaces) spans
    // 3*7 + 2 = 23px, centered in the 32px rect => roughly x=4..27.
    assert!(
        min_x >= 3 && max_x <= 28,
        "bitmap text span {min_x}..{max_x} not centered"
    );
}

#[test]
fn air_preview_uses_recommended_text_foreground_color() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let plain_output = tmp.path().join("plain.png");
    let preview_output = tmp.path().join("preview.png");
    let source = RgbaImage::from_pixel(128, 32, Rgba([205, 222, 240, 255]));
    source.save(&input).unwrap();
    let plain_config = resolved(
        &plain_output,
        (128, 32),
        vec!["name=sky,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let preview_config = resolved(
        &preview_output,
        (128, 32),
        vec!["name=sky,x=0,y=0,w=100%,h=100%".to_string()],
    );

    run_airify(args(&input), &plain_config).unwrap();
    let mut preview_args = args(&input);
    preview_args.preview = true;
    run_airify(preview_args, &preview_config).unwrap();

    let metadata = read_metadata(&preview_output);
    let area = &metadata["areas"]["sky"];
    assert_eq!(area["text"]["mode"].as_str().unwrap(), "same_hue");
    let foreground = parse_hex_color(area["text"]["foreground"].as_str().unwrap());
    assert_ne!(foreground, [0, 0, 0]);
    assert_ne!(foreground, [255, 255, 255]);

    let plain = image::open(&plain_output).unwrap().to_rgba8();
    let preview = image::open(&preview_output).unwrap().to_rgba8();
    let changed: Vec<_> = preview
        .pixels()
        .zip(plain.pixels())
        .filter(|(preview_pixel, plain_pixel)| preview_pixel != plain_pixel)
        .map(|(preview_pixel, _)| preview_pixel.0)
        .collect();
    assert!(!changed.is_empty());
    assert!(
        changed
            .iter()
            .all(|pixel| pixel == &[foreground[0], foreground[1], foreground[2], 255]),
        "preview pixels should all use foreground {}",
        area["text"]["foreground"].as_str().unwrap()
    );
}

#[test]
fn air_preview_tiny_area_does_not_panic() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    RgbaImage::from_pixel(1, 1, Rgba([100, 100, 100, 255]))
        .save(&input)
        .unwrap();
    let config = resolved(
        &output,
        (1, 1),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );
    let mut preview_args = args(&input);
    preview_args.preview = true;

    run_airify(preview_args, &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper.dimensions(), (1, 1));
}

#[test]
fn air_preview_flag_is_accepted() {
    let cli =
        <PreviewCli as clap::Parser>::try_parse_from(["walrus", "input.png", "--preview"]).unwrap();
    assert!(cli.air.preview);
}

#[test]
fn air_legacy_entropy_flag_is_still_accepted() {
    let cli = <PreviewCli as clap::Parser>::try_parse_from([
        "walrus",
        "input.png",
        "--entropy-threshold",
        "40",
    ])
    .unwrap();
    assert_eq!(cli.air.entropy_threshold, Some(40.0));
}

#[test]
fn air_tiny_image_does_not_panic() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    RgbaImage::from_pixel(1, 1, Rgba([100, 100, 100, 255]))
        .save(&input)
        .unwrap();
    let config = resolved(
        &output,
        (1, 1),
        vec!["name=top,x=0,y=0,w=100%,h=100%".to_string()],
    );

    run_airify(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper.dimensions(), (1, 1));
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert!(!area["blur_applied"].as_bool().unwrap());
    assert!(area["contrast"]["dark_text"]["pass_rate"].is_number());
}

#[test]
fn air_preset_flag_is_accepted() {
    let cli =
        <PreviewCli as clap::Parser>::try_parse_from(["walrus", "input.png", "--preset", "high"])
            .unwrap();
    assert_eq!(cli.air.preset.as_deref(), Some("high"));
}

#[test]
#[ignore = "release-mode timing benchmark; run with --release --ignored"]
fn air_realistic_2560x1440_under_500ms() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let mut source = RgbaImage::new(2560, 1440);
    for y in 0..1440 {
        for x in 0..2560 {
            let value = (80 + (x * 120 / 2559) + (y * 30 / 1439)) as u8;
            source.put_pixel(x, y, Rgba([value, value, value, 255]));
        }
    }
    source.save(&input).unwrap();
    let config = resolved(
        &output,
        (2560, 1440),
        vec![
            "name=top_left,x=0,y=0,w=20%,h=32".to_string(),
            "name=top_center,x=30%,y=0,w=40%,h=32".to_string(),
            "name=top_right,x=80%,y=0,w=20%,h=32".to_string(),
            "name=left,x=0,y=30%,w=32,h=40%".to_string(),
        ],
    );
    let start = std::time::Instant::now();
    run_airify(args(&input), &config).unwrap();
    let elapsed = start.elapsed();
    eprintln!("air elapsed: {elapsed:?}");
    assert!(elapsed.as_millis() < 500, "air took {elapsed:?}");
}
