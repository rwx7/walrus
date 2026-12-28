//! Integration tests for composited `air` wallpaper generation.

#![cfg(feature = "wallpaper")]

use image::{Rgba, RgbaImage};
use std::collections::BTreeMap;
use tempfile::TempDir;
use walrus::commands::air::{AirArgs, run_air};
use walrus::config::{AirPreset, Noise, ResolvedAirConfig};
use walrus::core::dim::Resolution;

fn preset_map() -> BTreeMap<String, AirPreset> {
    BTreeMap::from([
        (
            "low".to_string(),
            AirPreset {
                blur_radius: 0,
                feather_width: 0,
                entropy_threshold: 0.0,
            },
        ),
        (
            "medium".to_string(),
            AirPreset {
                blur_radius: 12,
                feather_width: 12,
                entropy_threshold: 40.0,
            },
        ),
        (
            "high".to_string(),
            AirPreset {
                blur_radius: 24,
                feather_width: 24,
                entropy_threshold: 80.0,
            },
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
        blur_radius: None,
        noise: Noise {
            intensity: 0.0,
            probability: 0.0,
            seed: 0,
        },
        entropy_threshold: Some(40.0),
        feather_width: None,
        default_preset: "low".to_string(),
        presets: preset_map(),
    }
}

fn clear_legacy_overrides(config: &mut ResolvedAirConfig) {
    config.blur_radius = None;
    config.entropy_threshold = None;
    config.feather_width = None;
}

fn args(input: &std::path::Path) -> AirArgs {
    AirArgs {
        input: input.to_string_lossy().into_owned(),
        output: None,
        size: None,
        area: Vec::new(),
        entropy_threshold: None,
        blur_radius: None,
        feather_width: None,
        preset: None,
        preview: false,
    }
}

#[derive(clap::Parser)]
struct PreviewCli {
    #[command(flatten)]
    air: AirArgs,
}

fn varied_image() -> RgbaImage {
    let mut img = RgbaImage::new(8, 8);
    for y in 0..8 {
        for x in 0..8 {
            let value = ((y * 8 + x) * 4) as u8;
            img.put_pixel(x, y, Rgba([value, value, value, 255]));
        }
    }
    img
}

fn striped_image() -> RgbaImage {
    let mut img = RgbaImage::new(8, 8);
    for y in 0..8 {
        for x in 0..8 {
            let value = if x < 4 { 0 } else { 255 };
            img.put_pixel(x, y, Rgba([value, value, value, 255]));
        }
    }
    img
}

#[test]
fn air_writes_wallpaper_and_metadata() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    RgbaImage::from_pixel(8, 8, Rgba([90, 110, 130, 255]))
        .save(&input)
        .unwrap();
    let config = resolved(&output, (8, 8), vec!["top=0,0,100%,2".to_string()]);

    run_air(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper.dimensions(), (8, 8));
    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    assert_eq!(metadata["areas"]["top"]["entropy"].as_f64().unwrap(), 0.0);
    assert_eq!(
        metadata["areas"]["top"]["scrim_applied"].as_bool().unwrap(),
        false
    );
    assert!(metadata["areas"]["top"]["base"].as_str().is_some());
    assert!(metadata["areas"]["top"]["primary"].as_str().is_some());
    assert_eq!(
        metadata["areas"]["top"]["glcm"]["entropy"]
            .as_f64()
            .unwrap(),
        0.0
    );
}

#[test]
fn air_composites_multiple_areas_in_order() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let mut source = RgbaImage::new(8, 8);
    for y in 0..8 {
        for x in 0..8 {
            let pixel = if x < 2 && y < 2 {
                Rgba([0, 0, 0, 255])
            } else {
                let value = (128 + (y * 8 + x) * 2) as u8;
                Rgba([value, value, value, 255])
            };
            source.put_pixel(x, y, pixel);
        }
    }
    source.save(&input).unwrap();
    let mut config = resolved(
        &output,
        (8, 8),
        vec![
            "first=0,0,100%,100%".to_string(),
            "second=0,0,25%,25%".to_string(),
        ],
    );
    config.blur_radius = Some(1);

    run_air(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper.dimensions(), (8, 8));
    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    assert_eq!(
        metadata["areas"]["first"]["scrim_applied"]
            .as_bool()
            .unwrap(),
        false
    );
    assert_eq!(
        metadata["areas"]["second"]["scrim_applied"]
            .as_bool()
            .unwrap(),
        false
    );
    assert!(metadata["areas"]["first"]["glcm"].is_object());
    assert!(metadata["areas"]["second"]["glcm"].is_object());
}

#[test]
fn air_low_entropy_preserves_source() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = striped_image();
    source.save(&input).unwrap();
    let mut config = resolved(&output, (8, 8), vec!["top=0,0,100%,100%".to_string()]);
    config.blur_radius = Some(4);

    run_air(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper, source);
    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    assert!(
        metadata["areas"]["top"]["glcm"]["entropy"]
            .as_f64()
            .unwrap()
            < 40.0
    );
    assert_eq!(
        metadata["areas"]["top"]["scrim_applied"].as_bool().unwrap(),
        false
    );
}

#[test]
fn air_high_entropy_blurs_without_scrim() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = varied_image();
    source.save(&input).unwrap();
    let mut config = resolved(&output, (8, 8), vec!["top=0,0,100%,100%".to_string()]);
    config.blur_radius = Some(1);

    run_air(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert!(wallpaper.pixels().zip(source.pixels()).any(|(a, b)| a != b));
    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    assert_eq!(
        metadata["areas"]["top"]["scrim_applied"].as_bool().unwrap(),
        false
    );
    assert!(
        metadata["areas"]["top"]["glcm"]["entropy"]
            .as_f64()
            .unwrap()
            >= 40.0
    );
    assert!(metadata["areas"]["top"]["glcm"]["contrast"].is_number());
    assert!(metadata["areas"]["top"]["glcm"]["homogeneity"].is_number());
    assert!(metadata["areas"]["top"]["glcm"]["dissimilarity"].is_number());
    assert!(metadata["areas"]["top"]["glcm"]["correlation"].is_number());
}

#[test]
fn air_cli_knobs_override_config() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    varied_image().save(&input).unwrap();
    let mut config = resolved(&output, (8, 8), vec!["top=0,0,100%,100%".to_string()]);
    config.entropy_threshold = Some(1000.0);
    let mut air_args = args(&input);
    air_args.entropy_threshold = Some(40.0);
    air_args.blur_radius = Some(1);
    air_args.feather_width = Some(2);

    run_air(air_args, &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert!(
        wallpaper
            .pixels()
            .zip(varied_image().pixels())
            .any(|(a, b)| a != b)
    );
    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    assert_eq!(
        metadata["areas"]["top"]["entropy_threshold"]
            .as_f64()
            .unwrap(),
        40.0
    );
    assert_eq!(
        metadata["areas"]["top"]["feather_width"].as_u64().unwrap(),
        2
    );
    assert_eq!(metadata["areas"]["top"]["blur_radius"].as_u64().unwrap(), 1);
    assert_eq!(
        metadata["areas"]["top"]["scrim_applied"].as_bool().unwrap(),
        false
    );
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
        vec!["top=0,0,100%,100%".to_string()],
    );
    let preview_config = resolved(
        &preview_output,
        (32, 32),
        vec!["top=0,0,100%,100%".to_string()],
    );

    run_air(args(&input), &plain_config).unwrap();
    let mut preview_args = args(&input);
    preview_args.preview = true;
    run_air(preview_args, &preview_config).unwrap();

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
    assert!(
        changed
            .iter()
            .all(|(x, y)| (4..=26).contains(x) && (12..=18).contains(y))
    );
    assert!(
        changed
            .iter()
            .any(|(x, y)| (4..=10).contains(x) && (12..=18).contains(y))
    );
    assert!(
        changed
            .iter()
            .any(|(x, y)| (12..=18).contains(x) && (12..=18).contains(y))
    );
    assert!(
        changed
            .iter()
            .any(|(x, y)| (20..=26).contains(x) && (12..=18).contains(y))
    );
    assert!(
        preview
            .pixels()
            .any(|pixel| pixel == &Rgba([255, 255, 255, 255]))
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
    let config = resolved(&output, (1, 1), vec!["top=0,0,100%,100%".to_string()]);
    let mut preview_args = args(&input);
    preview_args.preview = true;

    run_air(preview_args, &config).unwrap();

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
fn air_tiny_image_does_not_panic() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    RgbaImage::from_pixel(1, 1, Rgba([100, 100, 100, 255]))
        .save(&input)
        .unwrap();
    let config = resolved(&output, (1, 1), vec!["top=0,0,100%,100%".to_string()]);

    run_air(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper.dimensions(), (1, 1));
}

#[test]
fn air_preset_flag_is_accepted() {
    let cli =
        <PreviewCli as clap::Parser>::try_parse_from(["walrus", "input.png", "--preset", "high"])
            .unwrap();
    assert_eq!(cli.air.preset.as_deref(), Some("high"));
}

#[test]
fn air_explicit_high_preset_applies_values() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    varied_image().save(&input).unwrap();
    let mut config = resolved(&output, (8, 8), vec!["top=0,0,100%,100%".to_string()]);
    clear_legacy_overrides(&mut config);
    let mut air_args = args(&input);
    air_args.preset = Some("high".to_string());

    run_air(air_args, &config).unwrap();

    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    let area = &metadata["areas"]["top"];
    assert_eq!(area["preset"].as_str().unwrap(), "high");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 24);
    assert_eq!(area["feather_width"].as_u64().unwrap(), 24);
    assert_eq!(area["entropy_threshold"].as_f64().unwrap(), 80.0);
}

#[test]
fn air_automatic_preset_is_recorded() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    varied_image().save(&input).unwrap();
    let mut config = resolved(&output, (8, 8), vec!["top=0,0,100%,100%".to_string()]);
    clear_legacy_overrides(&mut config);

    run_air(args(&input), &config).unwrap();

    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    let area = &metadata["areas"]["top"];
    let entropy = area["entropy"].as_f64().unwrap() as f32;
    let expected = if entropy >= 80.0 {
        "high"
    } else if entropy >= 40.0 {
        "medium"
    } else {
        "low"
    };
    assert_eq!(area["preset"].as_str().unwrap(), expected);
}

#[test]
fn air_default_low_preserves_source() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = striped_image();
    source.save(&input).unwrap();
    let mut config = resolved(&output, (8, 8), vec!["top=0,0,100%,100%".to_string()]);
    clear_legacy_overrides(&mut config);

    run_air(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper, source);
    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    let area = &metadata["areas"]["top"];
    assert_eq!(area["preset"].as_str().unwrap(), "low");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 0);
    assert_eq!(area["feather_width"].as_u64().unwrap(), 0);
}

#[test]
fn air_cli_knobs_override_preset() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    varied_image().save(&input).unwrap();
    let mut config = resolved(&output, (8, 8), vec!["top=0,0,100%,100%".to_string()]);
    clear_legacy_overrides(&mut config);
    let mut air_args = args(&input);
    air_args.preset = Some("high".to_string());
    air_args.entropy_threshold = Some(40.0);
    air_args.blur_radius = Some(1);
    air_args.feather_width = Some(2);

    run_air(air_args, &config).unwrap();

    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    let area = &metadata["areas"]["top"];
    assert_eq!(area["preset"].as_str().unwrap(), "high");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 1);
    assert_eq!(area["feather_width"].as_u64().unwrap(), 2);
    assert_eq!(area["entropy_threshold"].as_f64().unwrap(), 40.0);
}

#[test]
fn air_unknown_preset_returns_error() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    varied_image().save(&input).unwrap();
    let mut config = resolved(&output, (8, 8), vec!["top=0,0,100%,100%".to_string()]);
    clear_legacy_overrides(&mut config);
    let mut air_args = args(&input);
    air_args.preset = Some("missing".to_string());

    assert!(run_air(air_args, &config).is_err());
}

#[test]
fn air_legacy_fields_override_preset() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    varied_image().save(&input).unwrap();
    let user: walrus::config::UserAirConfig = serde_json::from_value(serde_json::json!({
        "size": "8x8",
        "blur_radius": 7,
        "feather_width": 9,
        "entropy_threshold": 40.0
    }))
    .unwrap();
    let mut config = user.resolve().unwrap();
    assert_eq!(config.blur_radius, Some(7));
    assert_eq!(config.feather_width, Some(9));
    assert_eq!(config.entropy_threshold, Some(40.0));
    config.output = output.to_string_lossy().into_owned();
    config.areas = vec!["top=0,0,100%,100%".to_string()];
    let mut air_args = args(&input);
    air_args.preset = Some("high".to_string());

    run_air(air_args, &config).unwrap();

    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    let area = &metadata["areas"]["top"];
    assert_eq!(area["preset"].as_str().unwrap(), "high");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 7);
    assert_eq!(area["feather_width"].as_u64().unwrap(), 9);
    assert_eq!(area["entropy_threshold"].as_f64().unwrap(), 40.0);
}
