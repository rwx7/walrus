# Air Wallpaper Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace `air` with a command that writes a composited wallpaper and metadata for choosing legible Waybar text colors, and reuse the same area processing in `metasize`.

**Architecture:** Add a shared `areas` helper for parsing, analyzing, and compositing named rectangles. `air` uses it for the complete wallpaper pipeline; `metasize` uses it after its existing optional `airo` processing. `airo` itself remains unchanged.

**Tech Stack:** Rust, `image`, `imagequant`, `serde_json`, and `clap`.

**Spec:** `docs/superpowers/specs/2026-12-28-air-wallpaper-design.md`

## Global Constraints

- Add no new dependencies.
- Keep wallpaper code behind the `wallpaper` feature.
- Do not modify `src/commands/airo.rs`.
- Do not emit `air-bar.png`, `air-lockscreen.png`, or `air-theme.json`.
- Use area syntax `name=x,y,width,height`, with pixel or percentage values.
- Use entropy threshold `40` and feather width `12` as configurable defaults.
- A zero scrim alpha produces no visible scrim, even when entropy crosses the threshold.

## Review Focus

- High entropy with zero scrim alpha must not add a visible overlay; Task 1 tests `scrim_needed` and `zero_alpha_scrim_is_not_applied`.
- Empty, out-of-bounds, and tiny areas must not panic; Tasks 1 and 2 test `empty_area_returns_none` and `air_tiny_image_does_not_panic`.
- Multiple and overlapping areas must composite in configuration order; Task 2 tests `air_composites_multiple_areas_in_order`.
- Inner edges must feather while screen edges remain fully processed; Task 1 tests `feather_preserves_screen_edge`.
- Metadata must retain palette colors for the user's text-color choice; Task 2 tests `air_writes_wallpaper_and_metadata`.
- `metasize --bar` must apply the shared scrim step after `airo`; Task 3 tests `metasize_applies_threshold_scrim_and_metadata` and `metasize_bar_applies_scrim_after_airo`.

---

### Task 1: Shared area processing

**Files:**
- Create: `src/commands/helpers/areas.rs`
- Modify: `src/commands/helpers/mod.rs`

**Interfaces:**
- Consumes: `Rect`, `RgbaImage`, `analyze_region`, `scale_blur_img_rect`, `noise_in_place`, and `tint_in_place`.
- Produces:

```rust
pub struct AreaSpec {
    pub name: String,
    pub spec: String,
}

pub struct AreaAnalysis {
    pub name: String,
    pub spec: String,
    pub rect: Rect,
    pub analysis: RegionAnalysis,
}

pub struct AreaOptions {
    pub blur_radius: u32,
    pub noise_intensity: f32,
    pub noise_probability: f32,
    pub noise_seed: u64,
    pub entropy_threshold: f32,
    pub feather_width: u32,
}

pub fn parse_area_spec(input: &str) -> Result<AreaSpec>;
pub fn analyze_area(
    img: &RgbaImage,
    input: &str,
    num_colors: usize,
) -> Result<Option<AreaAnalysis>>;
pub fn scrim_needed(entropy: f32, scrim_alpha: f32, threshold: f32) -> bool;
pub fn composite_area(
    source: &RgbaImage,
    output: &mut RgbaImage,
    area: &AreaAnalysis,
    options: &AreaOptions,
) -> Result<bool>;
```

`analyze_area` returns `Ok(None)` for an empty or out-of-bounds area and an error for an invalid name or spec. `composite_area` returns whether a visible scrim was applied.

- [ ] **Step 1: Write the failing tests**

Add tests in `src/commands/helpers/areas.rs`, including:

```rust
#[test]
fn parses_metasize_area_spec() {
    let area = parse_area_spec("top=0,0,100%,30").unwrap();
    assert_eq!(area.name, "top");
    assert_eq!(area.spec, "0,0,100%,30");
}
```

Also add `scrim_needed` assertions for `(80.0, 0.0, 40.0) == false` and `(40.0, 0.2, 40.0) == true`, plus tests named `zero_alpha_scrim_is_not_applied`, `uniform_area_does_not_apply_scrim`, `high_entropy_area_applies_scrim`, `empty_area_returns_none`, `feather_preserves_screen_edge`, and `tiny_area_does_not_panic`.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test --features wallpaper areas`
Expected: FAIL because the helper and its tests do not exist yet.

- [ ] **Step 3: Implement the helper**

Implement parsing with the existing region-name rules. Resolve percentages against the image dimensions and clamp rectangles. Analyze the original crop with `analyze_region`. Composite from `source` into `output` so earlier areas do not change later area analysis. Apply blur and noise only when configured. Apply black or white scrim only when `scrim_needed` is true. Use a linear alpha mask that feathers non-screen edges and leaves screen edges fully opaque. Clamp feather width to the area dimensions.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test --features wallpaper areas`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/commands/helpers/areas.rs src/commands/helpers/mod.rs
git commit -m "add shared wallpaper area processing"
```

### Task 2: Replace `air`

**Files:**
- Modify: `src/commands/air.rs`
- Modify: `src/config.rs`
- Modify: `src/main.rs`
- Modify: `src/assets/walrus.jsonc`
- Modify: `src/assets/walrus_config.rs`
- Modify: `tests/air.rs`

**Interfaces:**
- Consumes: Task 1's `analyze_area`, `composite_area`, `AreaOptions`, and existing image resize/save functions.
- Produces:

```rust
pub struct AirArgs {
    pub input: String,
    #[arg(long)]
    pub output: Option<String>,
    #[arg(long)]
    pub size: Option<String>,
    #[arg(long)]
    pub area: Vec<String>,
}

pub struct ResolvedAirConfig {
    pub size: Resolution,
    pub output: String,
    pub areas: Vec<String>,
    pub blur_radius: u32,
    pub noise: Noise,
    pub entropy_threshold: f32,
    pub feather_width: u32,
}

pub fn run_air(args: AirArgs, resolved: &ResolvedAirConfig) -> Result<()>;
```

Replace the old `air.bar`, `air.lockscreen`, `mode`, and `output_dir` configuration with `size`, `output`, `areas`, `blur_radius`, `noise`, `entropy_threshold`, and `feather_width`. CLI values override config values when supplied.

- [ ] **Step 1: Write the failing tests**

Rewrite `tests/air.rs` around the new interface. Include `air_writes_wallpaper_and_metadata`, `air_composites_multiple_areas_in_order`, `air_high_entropy_applies_scrim`, and `air_tiny_image_does_not_panic`. The first test uses an 8×8 uniform fixture, a top area of `0,0,100%,2`, threshold `40`, and feather `0`; it asserts an 8×8 output, `areas.top.entropy == 0`, `areas.top.scrim_applied == false`, and a string palette color. The overlap test asserts that the later area's pixels win. Update the configuration tests for the new fields and embedded defaults.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test --features wallpaper --test air`
Expected: FAIL because the old command does not write the new wallpaper and metadata.

- [ ] **Step 3: Implement the replacement command**

Resize the input once with `Mode::Fill`. Analyze each configured area from that resized source with `num_colors = 4`. Composite each area into a separate output buffer using the resolved blur, noise, threshold, and feather settings. Force the final wallpaper alpha to `255`. Write the output and a sibling `.json` metadata file with a top-level `areas` object. Each area entry contains its spec, rectangle, base and UI palette colors, entropy, threshold, scrim polarity and alpha, `scrim_applied`, and feather width. Remove the old strip, lockscreen, and theme pipeline and update CLI dispatch.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test --features wallpaper --test air`
Run: `cargo test --features wallpaper config::air_tests`
Run: `cargo test --features wallpaper assets::walrus_config`
Expected: PASS for all three commands.

- [ ] **Step 5: Commit**

```bash
git add src/commands/air.rs src/config.rs src/main.rs src/assets/walrus.jsonc src/assets/walrus_config.rs tests/air.rs
git commit -m "replace air with composited wallpaper generation"
```

### Task 3: Integrate `metasize`

**Files:**
- Modify: `src/commands/metasize.rs`
- Create: `tests/metasize.rs`
- Modify: `Cargo.toml`

**Interfaces:**
- Consumes: Task 1's `analyze_area`, `composite_area`, and `AreaOptions`.
- Produces: Existing `regions` metadata plus `scrim_applied`, `entropy_threshold`, and `feather_width` for each region.

- [ ] **Step 1: Write the failing test**

Add `tests/metasize.rs` and a `[[test]]` target with `required-features = ["wallpaper"]`. Test `metasize_applies_threshold_scrim_and_metadata` with an alternating black/white fixture, an 8×8 size, and region `top=0,0,100%,4`. Assert that the output differs from a plain resize, `regions.top.scrim_applied` is true, and the metadata contains the palette and threshold. Add `metasize_bar_applies_scrim_after_airo` with `--bar` set to the same top rectangle; assert that the final output and metadata reflect the post-`airo` scrim decision.

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test --features wallpaper --test metasize`
Expected: FAIL because `metasize` currently only reports the scrim recommendation.

- [ ] **Step 3: Implement shared processing**

After the existing optional `airo` step, clone the final image into `source` and `output`. For each region, call `analyze_area(&source, &area, 32)`. If the area is valid, call `composite_area(&source, &mut output, &area, &options)` with zero blur and noise, the configured air entropy threshold, and feather width. Save `output` and build the existing metadata from the returned analysis and scrim decision. Use the shared area parser instead of duplicating region validation. This ordering ensures the `--bar` path analyzes and scrims the `airo`-processed image.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test --features wallpaper --test metasize`
Run: `cargo test --features wallpaper metasize`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/commands/metasize.rs tests/metasize.rs Cargo.toml
git commit -m "share wallpaper scrim processing with metasize"
```

### Task 4: Documentation and full verification

**Files:**
- Modify: `VALIDATION_TESTS.md`

- [ ] **Step 1: Update the `air` validation section**

Replace the old strip and lockscreen instructions with the new `--output` and repeatable `--area` usage. Document the sibling JSON metadata and the entropy threshold and feather settings.

- [ ] **Step 2: Run full verification**

Run: `cargo fmt --check`
Run: `cargo test --features wallpaper`
Run: `cargo test --features walrus-full`
Expected: PASS for all commands.

- [ ] **Step 3: Commit**

```bash
git add VALIDATION_TESTS.md
git commit -m "update air wallpaper validation docs"
```
