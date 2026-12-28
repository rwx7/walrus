//! Integration tests for shared `metasize` area processing.

#![cfg(feature = "wallpaper")]

use image::{Rgba, RgbaImage};
use tempfile::TempDir;
use walrus::commands::airo::{AiroArgs, run_airo};
use walrus::commands::helpers::{analyze_area, scrim_needed};
use walrus::commands::metasize::{MetasizeArgs, run_metasize};
use walrus::config::Config;
use walrus::core::image::ImageSource;

fn config() -> Config {
    let mut value = walrus::assets::walrus_config::walrus_config().clone();
    value["air"]["entropy_threshold"] = serde_json::json!(10.0);
    value["air"]["feather_width"] = serde_json::json!(0);
    value["airo"]["bands"] = serde_json::json!([]);
    serde_json::from_value(value).unwrap()
}

fn args(input: &std::path::Path, output: &std::path::Path, bar: &str) -> MetasizeArgs {
    MetasizeArgs {
        input: input.to_string_lossy().into_owned(),
        size: "8x8".to_string(),
        bar: bar.to_string(),
        output_blurred: String::new(),
        output_bar: String::new(),
        region: vec!["top=0,0,100%,4".to_string()],
        quality: None,
        output: output.to_string_lossy().into_owned(),
        lockscreen_output: None,
    }
}

fn alternating_image() -> RgbaImage {
    let mut img = RgbaImage::new(8, 8);
    for y in 0..8 {
        for x in 0..8 {
            let value = if (x + y) % 2 == 0 { 0 } else { 255 };
            img.put_pixel(x, y, Rgba([value, value, value, 255]));
        }
    }
    img
}

#[test]
fn metasize_applies_threshold_scrim_and_metadata() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = alternating_image();
    source.save(&input).unwrap();

    run_metasize(args(&input, &output, ""), &config()).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert!(wallpaper.pixels().zip(source.pixels()).any(|(a, b)| a != b));
    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    assert_eq!(
        metadata["regions"]["top"]["scrim_applied"]
            .as_bool()
            .unwrap(),
        true
    );
    assert_eq!(
        metadata["regions"]["top"]["entropy_threshold"]
            .as_f64()
            .unwrap(),
        10.0
    );
    assert!(metadata["regions"]["top"]["quantize"]["palette"].is_array());
}

#[test]
fn metasize_bar_applies_scrim_after_airo() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    alternating_image().save(&input).unwrap();
    let config = config();

    run_metasize(args(&input, &output, "0,0,100%,4"), &config).unwrap();

    let expected_output = tmp.path().join("expected.png");
    run_airo(
        AiroArgs {
            input: input.to_string_lossy().into_owned(),
            output: expected_output.to_string_lossy().into_owned(),
            mode: "dark".to_string(),
            size: "8x8".to_string(),
            bar: "0,0,100%,4".to_string(),
            output_blurred: String::new(),
            output_bar: String::new(),
            config: Some(config.airo.clone()),
        },
        Some(ImageSource::RgbaImage(alternating_image())),
    )
    .unwrap();
    let expected_image = image::open(expected_output).unwrap().to_rgba8();
    let expected_area = analyze_area(&expected_image, "top=0,0,100%,4", 32)
        .unwrap()
        .unwrap();
    let expected_scrim = scrim_needed(
        expected_area.analysis.entropy,
        expected_area.analysis.scrim.alpha,
        10.0,
    );

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper.dimensions(), (8, 8));
    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    assert_eq!(
        metadata["regions"]["top"]["scrim_applied"]
            .as_bool()
            .unwrap(),
        true
    );
    assert_eq!(
        metadata["regions"]["top"]["entropy_threshold"]
            .as_f64()
            .unwrap(),
        10.0
    );
    assert!(
        (metadata["regions"]["top"]["entropy"].as_f64().unwrap()
            - expected_area.analysis.entropy as f64)
            .abs()
            < 0.001
    );
    assert_eq!(
        metadata["regions"]["top"]["scrim_applied"]
            .as_bool()
            .unwrap(),
        expected_scrim
    );
}
