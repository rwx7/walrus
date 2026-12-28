//! Integration tests for composited `air` wallpaper generation.

#![cfg(feature = "wallpaper")]

use image::{Rgba, RgbaImage};
use tempfile::TempDir;
use walrus::commands::air::{AirArgs, run_air};
use walrus::config::{Noise, ResolvedAirConfig};
use walrus::core::dim::Resolution;

fn resolved(output: &std::path::Path, size: (u32, u32), areas: Vec<String>) -> ResolvedAirConfig {
    ResolvedAirConfig {
        size: Resolution {
            width: size.0,
            height: size.1,
        },
        output: output.to_string_lossy().into_owned(),
        areas,
        blur_radius: 0,
        noise: Noise {
            intensity: 0.0,
            probability: 0.0,
            seed: 0,
        },
        entropy_threshold: 40.0,
        feather_width: 0,
    }
}

fn args(input: &std::path::Path) -> AirArgs {
    AirArgs {
        input: input.to_string_lossy().into_owned(),
        output: None,
        size: None,
        area: Vec::new(),
    }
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
    let config = resolved(
        &output,
        (8, 8),
        vec![
            "first=0,0,100%,100%".to_string(),
            "second=0,0,25%,25%".to_string(),
        ],
    );

    run_air(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper.get_pixel(0, 0), source.get_pixel(0, 0));
    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    assert_eq!(
        metadata["areas"]["first"]["scrim_applied"]
            .as_bool()
            .unwrap(),
        true
    );
    assert_eq!(
        metadata["areas"]["second"]["scrim_applied"]
            .as_bool()
            .unwrap(),
        false
    );
}

#[test]
fn air_high_entropy_applies_scrim() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = varied_image();
    source.save(&input).unwrap();
    let config = resolved(&output, (8, 8), vec!["top=0,0,100%,100%".to_string()]);

    run_air(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert!(wallpaper.pixels().zip(source.pixels()).any(|(a, b)| a != b));
    let metadata: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.with_extension("json")).unwrap())
            .unwrap();
    assert_eq!(
        metadata["areas"]["top"]["scrim_applied"].as_bool().unwrap(),
        true
    );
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
