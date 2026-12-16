//! Integration tests for the `air` command (waybar strip + swaylock full image)

#![cfg(feature = "wallpaper")]

use image::{Rgba, RgbaImage};
use walrus::commands::air::{run_air, AirArgs};
use walrus::config::{
    ResolvedAirBar, ResolvedAirConfig, ResolvedAirLockscreen, ResolvedAirRegion,
};
use walrus::core::dim::{Rect, Resolution};
use tempfile::TempDir;

fn fixture_image() -> RgbaImage {
    let mut img = RgbaImage::new(2, 2);
    for px in img.pixels_mut() {
        *px = Rgba([90, 110, 130, 255]);
    }
    img
}

fn resolved(out_dir: &std::path::Path, size: (u32, u32), bar_height: u32) -> ResolvedAirConfig {
    ResolvedAirConfig {
        mode: Some("dark".to_string()),
        output_dir: Some(out_dir.to_str().unwrap().to_string()),
        size: Resolution { width: size.0, height: size.1 },
        bar: ResolvedAirBar {
            height: bar_height,
            blur_radius: 2,
            regions: vec![ResolvedAirRegion {
                name: "left".to_string(),
                rect: Rect { x: 0, y: 0, width: size.0 / 2, height: bar_height },
                noise_intensity: 0.0,
                noise_probability: 1.0,
                noise_seed: 0,
            }],
        },
        lockscreen: ResolvedAirLockscreen {
            pixel_size: 2,
            darken_rgba: "#000000".to_string(),
            darken_alpha: 0.35,
        },
    }
}

#[test]
fn air_produces_opaque_strip_and_pixelated_lockscreen() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src.png");
    fixture_image().save(&src).unwrap();
    let out = tmp.path().join("out");

    let resolved = resolved(&out, (4, 2), 2);
    let args = AirArgs {
        input: src.to_str().unwrap().to_string(),
        output_dir: None,
        size: None,
        mode: None,
    };
    run_air(args, &resolved).unwrap();

    let strip = image::ImageReader::open(out.join("air-bar.png"))
        .unwrap()
        .decode()
        .unwrap()
        .to_rgba8();
    assert_eq!(strip.width(), 4);
    assert_eq!(strip.height(), 2);
    for px in strip.pixels() {
        assert_eq!(px[3], 255, "strip must be fully opaque");
    }

    let lock = image::ImageReader::open(out.join("air-lockscreen.png"))
        .unwrap()
        .decode()
        .unwrap()
        .to_rgba8();
    assert_eq!(lock.width(), 4);
    assert_eq!(lock.height(), 2);

    // pixelation + darkening should differ from a plain resize
    let plain = image::imageops::resize(
        &fixture_image(),
        4,
        2,
        image::imageops::FilterType::Nearest,
    );
    let differs = lock.pixels().zip(plain.pixels()).any(|(a, b)| a != b);
    assert!(differs, "lockscreen should differ from a plain resize");
}

#[test]
fn air_writes_theme_json_from_inner_80_percent() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src.png");
    let mut img = RgbaImage::new(20, 20);
    for px in img.pixels_mut() {
        *px = Rgba([90, 110, 130, 255]); // #5A6E82
    }
    img.save(&src).unwrap();
    let out = tmp.path().join("out");

    let resolved = resolved(&out, (20, 20), 4); // helper sets mode Some("dark")
    let args = AirArgs {
        input: src.to_str().unwrap().to_string(),
        output_dir: None,
        size: None,
        mode: None,
    };
    run_air(args, &resolved).unwrap();

    let theme_path = out.join("air-theme.json");
    assert!(theme_path.exists(), "air-theme.json must be written");
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&theme_path).unwrap()).unwrap();
    // quantize emits uppercase hex; compare case-insensitively
    assert_eq!(
        v["metadata"]["source_color"].as_str().unwrap().to_lowercase(),
        "#5a6e82"
    );
    assert_eq!(v["metadata"]["mode"], "dark");
    assert!(v["palette"]["primary"].as_str().is_some());
}

#[test]
fn air_theme_light_mode() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src.png");
    let mut img = RgbaImage::new(20, 20);
    for px in img.pixels_mut() {
        *px = Rgba([90, 110, 130, 255]);
    }
    img.save(&src).unwrap();
    let out = tmp.path().join("out");

    let mut resolved = resolved(&out, (20, 20), 4);
    resolved.mode = Some("light".to_string());
    let args = AirArgs {
        input: src.to_str().unwrap().to_string(),
        output_dir: None,
        size: None,
        mode: None,
    };
    run_air(args, &resolved).unwrap();

    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("air-theme.json")).unwrap())
            .unwrap();
    assert_eq!(v["metadata"]["mode"], "light");
}
