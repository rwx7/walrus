COMMENT <FILE>BENCHMARKS.md</FILE> - <DESC>What the benchmarks cover and how to interpret results</DESC>
COMMENT <VERS>VERSION: 1.0.0</VERS>
COMMENT <WCTX>Explain benchmark coverage, intent, and interpretation for contributors</WCTX>
COMMENT <CLOG>Initial benchmark overview and guidance</CLOG>

# Benchmarks

This repo uses Criterion benchmarks (see benches/benchmarks.rs) to track performance of the library's hot paths. They are performance regression checks, not correctness tests. Run them with cargo bench.

## What the benches cover

Each group corresponds to a logical subsystem in benches/benchmarks.rs:

- HCT conversions: ARGB to HCT, HCT to ARGB, direct HCT construction from (hue, chroma, tone), and a round-trip. Includes multiple hues and chroma or tone cases.
- Scheme generation: all scheme variants plus a light and dark pair creation (common use case).
- Palette operations: TonalPalette creation, tone lookup cached vs uncached, Material tone set generation, full 0-100 tone sweep, and CorePalette creation.
- Quantization (Celebi): performance vs pixel count (100, 1,000, 10,000) and vs max_colors. Pixels are deterministic synthetic data.
- Contrast calculations: ratio checks, lighter and darker (clamped and unclamped), WCAG-style checks, and finding a compliant foreground.
- End-to-end workflows: ARGB to HCT to scheme to palette access; building light and dark themes; image to quantize to scheme (simplified input).
- Blend: harmonize and HCT or CAM16 blend operations.

## How to interpret results

- Criterion reports time per iteration for each benchmark. Lower is better.
- Some benches set throughput (Throughput::Elements), so Criterion also reports elements per second for those. This is meaningful only for those specific benches.
- Many operations are fast enough to show nanosecond-scale timings. That is normal in Rust for simple computations. Focus on relative changes rather than absolute values.

## What counts as reasonable

There are no fixed absolute targets in this repo. Reasonable means:

- Results are stable on your machine from run to run (small variance).
- Relative ordering makes sense: cached tone lookups should beat uncached; larger quantization inputs should cost more; end-to-end workflows should be slower than micro-ops.
- Regressions are judged by percent change vs a local baseline, not by any global number.

If you care about performance, treat these numbers as signals and track them over time, not as hard SLOs.

COMMENT <FILE>BENCHMARKS.md</FILE> - <DESC>What the benchmarks cover and how to interpret results</DESC>
COMMENT <VERS>END OF VERSION: 1.0.0</VERS>
