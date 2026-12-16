// <FILE>benches/benchmarks.rs</FILE> - <DESC>Performance benchmarks for material-color-utilities</DESC>
// <VERS>VERSION: 2.0.0</VERS>
// <WCTX>Comprehensive benchmark suite for performance regression testing</WCTX>
// <CLOG>Expand benchmarks to cover HCT, schemes, palettes, quantization, and contrast with throughput metrics</CLOG>

//! Performance benchmarks for Material Color Utilities.
//!
//! Run with: `cargo bench`
//!
//! Benchmarks cover the most commonly used hot paths:
//! - HCT color conversions
//! - Scheme generation
//! - Palette operations
//! - Quantization
//! - Contrast calculations

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use mcu_material_color::prelude::*;
use mcu_material_color::quantize::QuantizerCelebi;

// =============================================================================
// HCT Conversion Benchmarks
// =============================================================================

fn bench_hct_conversions(c: &mut Criterion) {
    let mut group = c.benchmark_group("hct_conversions");

    // Test colors representing different hue regions
    let test_colors: &[(&str, u32)] = &[
        ("red", 0xFFFF0000),
        ("green", 0xFF00FF00),
        ("blue", 0xFF0000FF),
        ("purple", 0xFF6750A4),
        ("teal", 0xFF03DAC5),
    ];

    // Benchmark Hct::from_int (ARGB to HCT)
    for (name, argb) in test_colors {
        group.bench_with_input(BenchmarkId::new("from_int", name), argb, |b, &argb| {
            b.iter(|| Hct::from_int(black_box(argb)))
        });
    }

    // Benchmark hct.to_int() (HCT to ARGB) - this is just field access, very fast
    let hct = Hct::from_int(0xFF6750A4);
    group.bench_function("to_int", |b| b.iter(|| black_box(&hct).to_int()));

    // Benchmark Hct::from (hue, chroma, tone) - the expensive operation
    let hct_params: &[(&str, f64, f64, f64)] = &[
        ("low_chroma", 180.0, 20.0, 50.0),
        ("mid_chroma", 180.0, 50.0, 50.0),
        ("high_chroma", 180.0, 100.0, 50.0),
        ("dark_tone", 270.0, 50.0, 20.0),
        ("light_tone", 270.0, 50.0, 80.0),
    ];

    for (name, hue, chroma, tone) in hct_params {
        group.bench_with_input(
            BenchmarkId::new("from_hct", name),
            &(*hue, *chroma, *tone),
            |b, &(h, c, t)| b.iter(|| Hct::from(black_box(h), black_box(c), black_box(t))),
        );
    }

    // Benchmark round-trip conversion
    group.bench_function("round_trip", |b| {
        let argb = 0xFF6750A4;
        b.iter(|| {
            let hct = Hct::from_int(black_box(argb));
            let new_argb = Hct::from(hct.hue(), hct.chroma(), hct.tone()).to_int();
            black_box(new_argb)
        })
    });

    group.finish();
}

// =============================================================================
// Scheme Generation Benchmarks
// =============================================================================

fn bench_scheme_generation(c: &mut Criterion) {
    let mut group = c.benchmark_group("scheme_generation");

    let source = Hct::from_int(0xFF6750A4);

    // Benchmark individual scheme variants
    group.bench_function("tonal_spot_light", |b| {
        b.iter(|| SchemeTonalSpot::new(black_box(source), false, 0.0))
    });

    group.bench_function("tonal_spot_dark", |b| {
        b.iter(|| SchemeTonalSpot::new(black_box(source), true, 0.0))
    });

    group.bench_function("monochrome", |b| {
        b.iter(|| SchemeMonochrome::new(black_box(source), false, 0.0))
    });

    group.bench_function("neutral", |b| {
        b.iter(|| SchemeNeutral::new(black_box(source), false, 0.0))
    });

    group.bench_function("vibrant", |b| {
        b.iter(|| SchemeVibrant::new(black_box(source), false, 0.0))
    });

    group.bench_function("expressive", |b| {
        b.iter(|| SchemeExpressive::new(black_box(source), false, 0.0))
    });

    group.bench_function("fidelity", |b| {
        b.iter(|| SchemeFidelity::new(black_box(source), false, 0.0))
    });

    group.bench_function("content", |b| {
        b.iter(|| SchemeContent::new(black_box(source), false, 0.0))
    });

    group.bench_function("rainbow", |b| {
        b.iter(|| SchemeRainbow::new(black_box(source), false, 0.0))
    });

    group.bench_function("fruit_salad", |b| {
        b.iter(|| SchemeFruitSalad::new(black_box(source), false, 0.0))
    });

    // Benchmark generating both light and dark schemes (common use case)
    group.bench_function("tonal_spot_both_modes", |b| {
        b.iter(|| {
            let light = SchemeTonalSpot::new(black_box(source), false, 0.0);
            let dark = SchemeTonalSpot::new(black_box(source), true, 0.0);
            (black_box(light), black_box(dark))
        })
    });

    group.finish();
}

// =============================================================================
// Palette Operations Benchmarks
// =============================================================================

fn bench_palette_operations(c: &mut Criterion) {
    let mut group = c.benchmark_group("palette_operations");

    // Benchmark TonalPalette creation
    group.bench_function("tonal_from_hue_chroma", |b| {
        b.iter(|| TonalPalette::from_hue_and_chroma(black_box(270.0), black_box(50.0)))
    });

    group.bench_function("tonal_from_int", |b| {
        b.iter(|| TonalPalette::from_int(black_box(0xFF6750A4)))
    });

    // Benchmark single tone lookup (uncached)
    group.bench_function("tone_single_uncached", |b| {
        // Create fresh palette each time to avoid cache hits
        b.iter(|| {
            let p = TonalPalette::from_hue_and_chroma(270.0, 50.0);
            p.tone(black_box(50))
        })
    });

    // Benchmark single tone lookup (cached)
    let palette = TonalPalette::from_hue_and_chroma(270.0, 50.0);
    group.bench_function("tone_single_cached", |b| {
        b.iter(|| palette.tone(black_box(50)))
    });

    // Benchmark generating all Material Design tones
    let material_tones = [0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 95, 99, 100];
    group.bench_function("tone_material_set", |b| {
        let p = TonalPalette::from_hue_and_chroma(270.0, 50.0);
        b.iter(|| {
            for &tone in &material_tones {
                black_box(p.tone(tone));
            }
        })
    });

    // Benchmark all tones 0-100
    group.throughput(Throughput::Elements(101));
    group.bench_function("tone_all_0_to_100", |b| {
        let p = TonalPalette::from_hue_and_chroma(270.0, 50.0);
        b.iter(|| {
            for tone in 0..=100 {
                black_box(p.tone(tone));
            }
        })
    });

    // Benchmark CorePalette creation
    group.bench_function("core_palette_of", |b| {
        b.iter(|| CorePalette::of(black_box(0xFF6750A4)))
    });

    group.finish();
}

// =============================================================================
// Quantization Benchmarks
// =============================================================================

fn bench_quantization(c: &mut Criterion) {
    let mut group = c.benchmark_group("quantization");

    // Generate test pixel data
    fn generate_pixels(count: usize) -> Vec<u32> {
        let mut pixels = Vec::with_capacity(count);
        // Create a realistic distribution of colors
        let base_colors: [u32; 8] = [
            0xFFFF0000, // Red
            0xFF00FF00, // Green
            0xFF0000FF, // Blue
            0xFFFFFF00, // Yellow
            0xFFFF00FF, // Magenta
            0xFF00FFFF, // Cyan
            0xFF808080, // Gray
            0xFF6750A4, // Purple
        ];

        for i in 0..count {
            // Pick a base color and add some variation
            let base = base_colors[i % base_colors.len()];
            let r = ((base >> 16) & 0xFF)
                .saturating_add((i % 20) as u32)
                .min(255);
            let g = ((base >> 8) & 0xFF)
                .saturating_add((i % 15) as u32)
                .min(255);
            let b = (base & 0xFF).saturating_add((i % 25) as u32).min(255);
            pixels.push(0xFF000000 | (r << 16) | (g << 8) | b);
        }
        pixels
    }

    // Small input (100 pixels) - typical for thumbnails
    let pixels_100 = generate_pixels(100);
    group.throughput(Throughput::Elements(100));
    group.bench_function("celebi_100_pixels", |b| {
        b.iter(|| QuantizerCelebi::quantize(black_box(&pixels_100), 128))
    });

    // Medium input (1000 pixels)
    let pixels_1000 = generate_pixels(1000);
    group.throughput(Throughput::Elements(1000));
    group.bench_function("celebi_1000_pixels", |b| {
        b.iter(|| QuantizerCelebi::quantize(black_box(&pixels_1000), 128))
    });

    // Large input (10000 pixels) - typical for downscaled images
    let pixels_10000 = generate_pixels(10000);
    group.throughput(Throughput::Elements(10000));
    group.bench_function("celebi_10000_pixels", |b| {
        b.iter(|| QuantizerCelebi::quantize(black_box(&pixels_10000), 128))
    });

    // Test effect of max_colors parameter
    let pixels_1k = generate_pixels(1000);
    for max_colors in [16, 32, 64, 128, 256] {
        group.bench_with_input(
            BenchmarkId::new("celebi_max_colors", max_colors),
            &max_colors,
            |b, &max_colors| {
                b.iter(|| QuantizerCelebi::quantize(black_box(&pixels_1k), max_colors))
            },
        );
    }

    group.finish();
}

// =============================================================================
// Contrast Calculation Benchmarks
// =============================================================================

fn bench_contrast_calculations(c: &mut Criterion) {
    let mut group = c.benchmark_group("contrast_calculations");

    // Benchmark ratio_of_tones (most common operation)
    group.bench_function("ratio_of_tones", |b| {
        b.iter(|| Contrast::ratio_of_tones(black_box(20.0), black_box(80.0)))
    });

    // Benchmark finding lighter tone for contrast
    group.bench_function("lighter", |b| {
        b.iter(|| Contrast::lighter(black_box(30.0), black_box(4.5)))
    });

    // Benchmark finding darker tone for contrast
    group.bench_function("darker", |b| {
        b.iter(|| Contrast::darker(black_box(70.0), black_box(4.5)))
    });

    // Benchmark lighter_clamped (always returns valid value)
    group.bench_function("lighter_clamped", |b| {
        b.iter(|| Contrast::lighter_clamped(black_box(30.0), black_box(4.5)))
    });

    // Benchmark darker_clamped (always returns valid value)
    group.bench_function("darker_clamped", |b| {
        b.iter(|| Contrast::darker_clamped(black_box(70.0), black_box(4.5)))
    });

    // Benchmark typical WCAG compliance check workflow
    group.bench_function("wcag_aa_check", |b| {
        b.iter(|| {
            let bg_tone = black_box(95.0);
            let fg_tone = black_box(30.0);
            let ratio = Contrast::ratio_of_tones(bg_tone, fg_tone);
            ratio >= 4.5 // WCAG AA for normal text
        })
    });

    // Benchmark finding compliant foreground for background
    group.bench_function("find_compliant_fg", |b| {
        b.iter(|| {
            let bg_tone = black_box(95.0);
            let target_ratio = black_box(4.5);
            // Try darker first, then lighter
            let darker = Contrast::darker(bg_tone, target_ratio);
            if darker >= 0.0 {
                darker
            } else {
                Contrast::lighter_clamped(bg_tone, target_ratio)
            }
        })
    });

    group.finish();
}

// =============================================================================
// End-to-End Workflow Benchmarks
// =============================================================================

fn bench_e2e_workflows(c: &mut Criterion) {
    let mut group = c.benchmark_group("e2e_workflows");

    // Typical workflow: ARGB -> HCT -> Scheme -> access palettes
    group.bench_function("argb_to_scheme_colors", |b| {
        let argb = 0xFF6750A4;
        b.iter(|| {
            let hct = Hct::from_int(black_box(argb));
            let scheme = SchemeTonalSpot::new(hct, false, 0.0);
            // Access primary palette at common tones
            let primary_40 = scheme.primary_palette.tone(40);
            let primary_80 = scheme.primary_palette.tone(80);
            (black_box(primary_40), black_box(primary_80))
        })
    });

    // Workflow: Create light and dark theme from seed
    group.bench_function("create_light_dark_theme", |b| {
        let argb = 0xFF6750A4;
        b.iter(|| {
            let hct = Hct::from_int(black_box(argb));
            let light = SchemeTonalSpot::new(hct, false, 0.0);
            let dark = SchemeTonalSpot::new(hct, true, 0.0);
            // Access key colors
            (
                light.primary_palette.tone(40),
                light.secondary_palette.tone(40),
                dark.primary_palette.tone(80),
                dark.secondary_palette.tone(80),
            )
        })
    });

    // Workflow: Quantize image and create scheme from dominant color
    let pixels = vec![0xFF6750A4; 100]; // Simplified - all same color
    group.bench_function("image_to_scheme", |b| {
        b.iter(|| {
            let quantized = QuantizerCelebi::quantize(black_box(&pixels), 128);
            // Get the most common color (in real usage, would use Score)
            let dominant = quantized.keys().next().copied().unwrap_or(0xFF6750A4);
            let hct = Hct::from_int(dominant);
            SchemeTonalSpot::new(hct, false, 0.0)
        })
    });

    group.finish();
}

// =============================================================================
// Blend Benchmarks (bonus)
// =============================================================================

fn bench_blend(c: &mut Criterion) {
    let mut group = c.benchmark_group("blend");

    group.bench_function("harmonize", |b| {
        b.iter(|| Blend::harmonize(black_box(0xFFFF0000), black_box(0xFF0000FF)))
    });

    group.bench_function("hct_hue", |b| {
        b.iter(|| Blend::hct_hue(black_box(0xFFFF0000), black_box(0xFF0000FF), black_box(0.5)))
    });

    group.bench_function("cam16_ucs", |b| {
        b.iter(|| Blend::cam16_ucs(black_box(0xFFFF0000), black_box(0xFF0000FF), black_box(0.5)))
    });

    group.finish();
}

// =============================================================================
// Benchmark Groups
// =============================================================================

criterion_group!(
    benches,
    bench_hct_conversions,
    bench_scheme_generation,
    bench_palette_operations,
    bench_quantization,
    bench_contrast_calculations,
    bench_e2e_workflows,
    bench_blend,
);

criterion_main!(benches);

// <FILE>benches/benchmarks.rs</FILE> - <DESC>Performance benchmarks for material-color-utilities</DESC>
// <VERS>END OF VERSION: 2.0.0</VERS>
