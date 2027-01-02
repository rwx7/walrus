# AIRO Command Developer Guide

> **Status: Removed** — The `airo` command has been removed from walrus. Its functionality (glass-effect wallpaper generation) is superseded by `airify`. This document is retained for historical reference only.

## Overview

The AIRO command generates glass-effect wallpapers with customizable blur, shine, and gradient effects. It transforms a source image into a high-quality themed wallpaper by applying a multi-stage image processing pipeline.

**Location:** [`src/commands/airo.rs`](../src/commands/airo.rs)

## Architecture

### Command Entry Point

```rust
pub struct AiroArgs {
    pub input: String,           // Source image path
    pub output: String,          // Output image path
    pub mode: String,            // "dark" or "light" (applies mode-specific overrides)
    pub size: String,            // Target size (e.g., "2560x1440")
    pub bar: String,             // Bar rectangle (e.g., "x,y,width,height")
    pub config: Option<AiroConfig>,  // Configuration (set inline, not via CLI)
}
```

Main function: `run_airo(args)` → calls `run_airo_inner(args)` after applying mode overrides.

### Processing Pipeline

The AIRO pipeline consists of 12 sequential image processing steps executed in order:

1. **Resize** - Scale input to target resolution
   - **File inputs:** Use `resize_img()` to load and resize from disk
   - **Buffer inputs:** Use `resize_img_buffer()` for in-memory images (no temp file overhead)
2. **Blur & Tint** - Create blurred versions with color tint applied
3. **Selective Saturation Boost** - Enhance color saturation on blurred regions
4. **Band Mask Generation** - Create diagonal stripe masks with shine effect
5. **Mix Blur with Shine** - Blend blurred and original images using mask
6. **Bar Gradient** - Apply glass reflection/gloss effect
7. **Gloss & Bevel** - Add edge highlights and shadows
8. **Corner Masking** - (Currently disabled) Apply rounded corners to bar
9. **Composite Bar** - Layer processed bar onto resized background
10. **Screen Mask** - (Currently disabled) Apply rounded corners to final image
11. **Save Final** - Write output image

Each step is timed for performance profiling.

### ImageSource Abstraction

The pipeline uses `ImageSource` enum to thread images through processing steps:

```rust
pub enum ImageSource {
    File(String),           // Path to image file
    RgbaImage(RgbaImage),   // In-memory RGBA image
}
```

**Benefits:**

- Steps can work with in-memory or file-based images transparently
- Optional debug mode saves intermediate files for inspection
- All image data is explicitly passed as function arguments (no globals)
- Reduces unnecessary file I/O when not debugging
- Cleaner pipeline code: functions return `Result<ImageSource>` instead of `()`
- Easier to test: all dependencies are visible in function signatures

**Flow:**

```
step_resize(input) → step_blur_and_tint() returns (heavy_blurred, light_blurred)
  → step_selective_boost(heavy_blurred) → step_bands_mask()
  → step_mix_blur_using_mask(heavy_blurred, light_blurred, mask)
  → ... → final_image
```

Each step transforms the image and passes it to the next step. Special steps that produce multiple results (like blur) return structured results that are explicitly captured in the pipeline.

**Special Handling: Dual-Blur Pipeline**

The blur step is unique because it produces two outputs:

- `heavy_blurred`: Heavily blurred bar (used for shine/glow effect)
- `light_blurred`: Lightly blurred bar (preserver more detail, used for blending)

Both are returned as a `BlurResult` struct, then light_blurred is threaded separately to `step_mix_blur_using_mask` where it's used as the "original" for blending.

**Debug Mode:**
When `config.is_debug = true`, temporary files are saved to `~/tmp/` with naming convention:

- `010_img_resized.png` - After resize
- `030_bar_blurred.png` - Heavy-blurred bar
- `050_bar_boosted.png` - After saturation boost
- etc. (numbered sequentially)

When debug is disabled, images are kept in memory. This improves performance while maintaining the ability to inspect intermediate results when needed.

## Key Data Structures

### AiroConfig

Configuration loaded from TOML/JSON, defines all visual parameters:

```rust
pub struct AiroConfig {
    // Geometry
    pub size: Option<Resolution>,              // Output dimensions
    pub bar: Option<Rect>,                     // Bar rectangle position/size
    pub bar_corner_radius: u32,                // Corner rounding (pixels)
    pub image_corner_radius: u32,              // Image corner rounding

    // Blur effects
    pub blur: Blur,                            // Heavy/light blur parameters
    pub blur_saturation_boost: f32,            // Saturation multiplier (0-∞)
    pub band_show_min: u32,                    // Min band width for rendering
    pub bleed_multiplier: f32,                 // Extra padding for blur

    // Visual effects
    pub bands: Vec<Band>,                      // Diagonal stripe definitions
    pub diagonal_angle: f32,                   // Stripe angle in degrees
    pub diagonal_shine_factor: f32,            // Shine intensity
    pub base_opacity: f32,                     // Base layer opacity
    pub gamma: f32,                            // Gamma correction
    pub tint_rgba: String,                     // Tint color (RGBA string)
    pub saturation_level: f32,                 // Global saturation

    // Details
    pub gloss: Gloss,                          // [alpha_min, alpha_max]
    pub outline: Outline,                      // Highlight/shadow colors
    pub striations: Striations,                // Random texture lines
    pub noise: Noise,                          // Random noise parameters
    pub bar_gradient_strength: f32,            // Gradient intensity

    // Debug & Runtime
    pub is_debug: bool,                        // Whether to save intermediate temp files
    pub mode_overrides: Option<HashMap<String, Value>>,  // Per-mode JSON overrides
}
```

### Band Structure

```rust
pub struct Band {
    pub x: i32,          // X position
    pub width: u32,      // Width in pixels
    pub opacity: f32,    // Opacity 0.0-1.0
}
```

Bands are diagonal stripes rendered with gradients and optional striations (thin random lines).

### Blur Parameters

```rust
pub struct Blur {
    pub heavy_radius: u32,         // Strong blur radius (pixels)
    pub heavy_shrink_factor: u32,  // Pre-blur scaling
    pub light_radius: u32,         // Subtle blur radius
    pub light_shrink_factor: u32,  // Pre-blur scaling
    pub bleed_multiplier: f32,     // Padding expansion factor
}
```

**Two-tier blur system:**

- **Light blur:** Used for the original bar (preserves detail)
- **Heavy blur:** Used for shine/glow effect (more diffused)
- **Bleed multiplier:** Extracts larger region, applies blur, scales back to bar size

## Key Functions

### Data Structures for Steps

**BlurResult:** Return value from step_blur_and_tint contains both outputs:

```rust
struct BlurResult {
    heavy_blurred: ImageSource,  // Heavily blurred bar, used for processing
    light_blurred: RgbaImage,    // Lightly blurred bar, preserved detail (original for blending)
}
```

This structure is created because the blur step produces two important outputs that both need to be available later in the pipeline. The heavy_blurred feeds into the main pipeline, while light_blurred is stored and passed directly to step_mix_blur_using_mask for blending.

### Helper Functions

**ImageSource utilities:**

- `load_image_source(source: &ImageSource) -> Result<RgbaImage>` - Convert ImageSource to RgbaImage (loads file if needed)
- `load_dynamic_image(source: &ImageSource) -> Result<DynamicImage>` - Convert ImageSource to DynamicImage
- `save_or_memory(img: RgbaImage, name: &str, is_debug: bool) -> Result<ImageSource>` - Save to file if debug=true (returns File), otherwise return in-memory image (returns RgbaImage)
- `temp_filename(s: &str) -> String` - Generate unique temp file path, tracks all created files to prevent collisions

All image data flows through explicit parameters - no implicit file reads or globals. This makes the pipeline transparent and testable.

### Image Processing Steps

Each step takes `(is_enabled: bool, args: StepArgs)` and returns `Result<ImageSource>`, except for `step_blur_and_tint()` which returns `Result<BlurResult>`.

| Step         | Function                     | Purpose                             | Returns                        |
| ------------ | ---------------------------- | ----------------------------------- | ------------------------------ |
| Resize       | `step_resize()`              | Scale to target dimensions          | ImageSource                    |
| Blur & Tint  | `step_blur_and_tint()`       | Apply dual-tier blur + color tint   | **BlurResult** (heavy + light) |
| Saturation   | `step_selective_boost()`     | Enhance color vibrancy              | ImageSource                    |
| Band Mask    | `step_bands_mask()`          | Generate SVG diagonal stripes       | ImageSource                    |
| Mix Blur     | `step_mix_blur_using_mask()` | Blend heavy/light with mask         | ImageSource                    |
| Bar Gradient | `step_bar_gradient()`        | Apply gloss reflection              | ImageSource                    |
| Gloss Bevel  | `step_gloss_bevel()`         | Add edge highlight/shadow           | ImageSource                    |
| Corner Mask  | `step_corner_masking()`      | Apply rounded corners (disabled)    | ImageSource                    |
| Composite    | `step_composite_bar()`       | Overlay bar + noise onto background | ImageSource                    |
| Screen Mask  | `step_screen_mask()`         | Final corner rounding (disabled)    | ImageSource                    |

**Step signature patterns:**

Standard steps:

```rust
fn step_name(is_enabled: bool, args: StepArgs) -> Result<ImageSource>
```

Blur step (special dual-output):

```rust
fn step_blur_and_tint(is_enabled: bool, args: BlurArgs) -> Result<BlurResult>
```

**Example implementation (standard step):**

```rust
#[derive(Clone, Debug)]
struct MyStepArgs {
    input: ImageSource,
    config: AiroConfig,
    is_debug: bool,
}

fn step_my_effect(is_enabled: bool, args: MyStepArgs) -> Result<ImageSource> {
    if !is_enabled {
        return Ok(args.input);  // Pass through unchanged
    }

    let img = load_image_source(&args.input)?;
    // ... process image ...
    save_or_memory(processed_img, "stepname.png", args.is_debug)
}
```

**Important: No Implicit File I/O**

All functions use only the data passed as arguments. There are no hidden globals or file reads. This makes debugging easier and code more testable - you can inspect any function's data dependencies just by reading its signature.

### Band Mask Generation

```rust
fn generate_band_mask(
    bands: &[Band],
    output_file: &str,
    rect: &Rect,
    config: &AiroConfig,
) -> Result<()>
```

**Generates SVG with:**

1. Base gray layer (opacity: `base_opacity`)
2. For each band:
   - Trapezoidal polygon (diagonal due to angle)
   - Linear gradient (light→dark along diagonal)
   - Mask applied to band area only
3. Optional random striations (if `striations.enabled`)
4. Converted to PNG via `core_image::svg_to_png()`

**Key parameters:**

- `diagonal_angle`: Rotation of shine gradient
- `diagonal_shine_factor`: Multiplier for band opacity
- `gamma`: Curve applied to alpha values
- `striations.frequency`: Striations per 100px

### Edge Bevel Generation

```rust
fn generate_edge_bevel(output_file, rect, width, height, config)
```

Creates SVG with:

- **Top edge:** Top line (highlight) + bottom line (shadow)
- **Left edge:** Left line (highlight) + right line (shadow)
- **Other:** Full rectangle outline with highlight color

Uses `outline.highlight_rgba` and `outline.shadow_rgba` colors.

### Mix Blur Using Mask

```rust
fn step_mix_blur_using_mask(is_enabled: bool, args: MixBlurUsingMaskArgs) -> Result<ImageSource>

struct MixBlurUsingMaskArgs {
    blurred: ImageSource,      // Heavy blurred bar from step_blur_and_tint
    original: ImageSource,     // Light blurred bar from step_blur_and_tint
    mask: ImageSource,         // Band mask from step_bands_mask
    is_debug: bool,
}
```

**Purpose:** Blends the heavily blurred bar with the lightly blurred bar using the band mask to create a shine effect.

**How it works:**

1. Receives three explicit inputs:
   - `blurred`: Heavy-blurred bar (more diffuse)
   - `original`: Light-blurred bar (more detail preserved)
   - `mask`: Band mask with shine pattern

2. For each pixel, calculates blend factor from mask luminance
3. Blends: `output = (blurred × mask_intensity) + (original × (1 - mask_intensity))`
4. Adds subtle brightening in mask areas

**Blending formula per pixel:**

```
luminance = 0.2126*R + 0.7152*G + 0.0722*B  (Rec.709 standard)
blurred_blend = (blurred_pixel × luminance) + (original_pixel × (1 - luminance))
final = blurred_blend + (luminance × 0.08)  // Subtle brightening
```

**Data Flow in Pipeline:**

```rust
// In run_airo_inner:
let blur_result = step_blur_and_tint(true, blur_args)?;
let current = blur_result.heavy_blurred;           // → step_selective_boost
let light_blurred = ImageSource::RgbaImage(...);   // Stored for later

// ... processing steps ...

let band_mask = step_bands_mask(...)?;
let current = step_mix_blur_using_mask(true, MixBlurUsingMaskArgs {
    blurred: current,
    original: light_blurred,  // ← Explicitly passed here
    mask: band_mask,
    is_debug,
})?;
```

All three inputs are explicitly passed as function arguments. There are no implicit file reads or globals - the "original" light-blurred image is captured immediately after the blur step and threaded through to where it's needed.

### Temporary File Management

```rust
static USED_FILENAMES: OnceLock<Mutex<HashSet<String>>>;

pub fn temp_filename(s: &str) -> String
```

**Purpose:** Generate unique temporary file paths when `is_debug = true`.

**Key features:**

- Base path: `~/tmp/tmp_{name}_{number}.{ext}`
- Automatically tracks all generated filenames to prevent collisions
- Thread-safe via `Mutex`
- Only used when `config.is_debug = true`

**Important:** Even in debug mode, all image data flows through function parameters. Debug files are optional saves for inspection; they are not used to pass data between pipeline steps.

**Pipeline temporary files (debug mode only):** (in order)

```
010_img_resized.png          // After resize
030_bar_blurred.png          // Heavy-blurred bar
040_bar_orig.png             // Light-blurred bar (NOT SAVED - from memory)
050_bar_boosted.png          // After saturation boost
060_bar_bands_mask.png       // Band mask/shine
070_bar_mixed.png            // After mask blending
090_bar_with_gradient.png    // After gloss gradient
110_bar_glossed.png          // After gloss overlay
120_bar_masked.png           // After corner mask (disabled)
130_img_composited.png       // Bar composited on background
```

**Note on 040_bar_orig.png:** In current refactored code, this file is NOT saved even in debug mode. The light-blurred bar is captured in memory as part of BlurResult and passed directly through the pipeline. This eliminates the need for intermediate file I/O and the associated global state.

## Configuration & Overrides

### Mode Overrides

Configuration supports per-mode JSON overrides:

```toml
[mode_overrides.dark]
base_opacity = 0.05
diagonal_shine_factor = 1.2
blur_saturation_boost = 1.5

[mode_overrides.light]
base_opacity = 0.15
diagonal_shine_factor = 0.8
blur_saturation_boost = 1.3
```

**Runtime application:**

1. Load base config
2. Check `config.mode_overrides[args.mode]`
3. Deep merge JSON values onto config (via `apply_overrides()`)
4. Execute pipeline with merged config

## Performance Considerations

### Timing Macro

```rust
macro_rules! time {
    ($msg:expr, $code:block) => {
        let start = Instant::now();
        let result = $code;
        println!("{}: {} ms", $msg, start.elapsed().as_millis());
        result
    };
}
```

Used to profile each pipeline step. Output goes to stdout.

### Optimization Points

1. **Buffer-based resize:** `step_resize()` uses `resize_img_buffer()` for in-memory images, avoiding expensive temp file I/O
2. **Band rendering:** Skips bands narrower than `band_show_min` pixels
3. **Blur strategy:** Uses shrink+blur+scale for efficiency (vs full-res blur)
4. **Bleed padding:** Controlled via `blur.bleed_multiplier` (default ~2.0x)
5. **Striations:** Random texture lines for visual interest without heavy computation

## Color Handling

### String Encoding

Colors passed as strings (hex RGBA):

- `str_to_rgba(&str)` → `Result<Rgba<u8>>`
- `str_to_srgba(&str)` → `Result<Srgba<f32>>`

Example: `"#ff0000ff"` = red with full alpha

### Color Spaces

- **RGB:** Input/output image format
- **HSL:** Used for saturation boost (HSL palette library)
- **Luminance (Rec.709):** Mask weight calculation

## Debugging & Logging

### Print Statements

Key diagnostic logs:

```rust
println!("[airo] {step_name}: {ms} ms");  // Timing
println!("[airo.rs] mask stats: min={} max={} mean={}", ...);  // Mask analysis
println!("[airo.rs] Center pixel blend: ...");  // Pixel verification
println!("[shine] Last band opacity sample: {}", ...);  // Band rendering check
println!("[airo.rs] Generating {} global striations", ...);  // Striations count
```

### Tips for Debugging

1. **Inspect temp files:** Check `~/tmp/tmp_*` files for intermediate results
2. **Enable/disable steps:** Temporarily set `step_x(false, ...)` to isolate issues
3. **Log pixel values:** Add sampling/verification in blend functions
4. **Profile timing:** Each step is timed; look for bottlenecks
5. **Visualize masks:** Save intermediate masks to examine blending behavior

## Common Patterns

### Processing Images

```rust
let img = image::open(input_path)?;
let rgba_img = img.to_rgba8();

for (x, y, pixel) in rgba_img.enumerate_pixels() {
    let r = pixel[0] as f32 / 255.0;
    // Process normalized 0.0-1.0 values
    let adjusted = (r * factor).min(1.0);
    result.put_pixel(x, y, Rgba([
        (adjusted * 255.0) as u8,
        ...
    ]));
}

result.save(output_path)?;
```

### SVG Generation for Rendering

```rust
let mut svg = format!(r#"<svg width="{}" height="{}" ...>"#, w, h);
svg.push_str("<defs>...</defs>");
svg.push_str(/* shapes */);
svg.push_str("</svg>");

let svg_file = temp_filename("shape.svg");
std::fs::write(&svg_file, svg)?;
core_image::svg_to_png(&svg_file, output_file)?;
```

## Integration Points

### Dependencies

- **image crate:** Open/save images, pixel manipulation
- **palette:** HSL color space conversions
- **clap:** CLI argument parsing
- **anyhow/Result:** Error handling
- **rand:** Random number generation (striations)
- **serde/toml:** Configuration deserialization

### Core Module Dependencies

- `crate::core::image::` functions:
  - `open_file()` - Load PNG/JPEG
  - `resize_img(path, ...)` - Scale image from file with given mode (Fill/Fit/Center/Tile)
  - `resize_img_buffer(buffer, ...)` - Scale image from RgbaImage buffer (no temp files)
  - `scale_blur_img_rect()` - Dual-tier blur helper
  - `tint_in_place()` - Apply color tint
  - `glass_reflection()` - Gloss effect
  - `noise_in_place()` - Add noise
  - `svg_to_png()` - Render SVG to PNG
  - `svg_to_rgba_buffer()` - Render SVG to buffer

- `crate::core::color::`:
  - `str_to_rgba()` - Parse hex RGBA strings
  - `str_to_srgba()` - Parse as sRGB color

- `crate::core::dim::`:
  - `Rect` - Rectangle structure (x, y, width, height)
  - `Resolution` - Size structure (width, height)

- `crate::core::os::`:
  - `expand()` - Path expansion (~)
  - `run_cmd()` - External command execution

## Extending AIRO

### Adding a New Processing Step

1. Create struct with `ImageSource` parameters:

```rust
#[derive(Clone, Debug)]
struct MyStepArgs {
    input: ImageSource,         // Always use ImageSource, not file paths
    config: AiroConfig,
    is_debug: bool,
}
```

2. Implement step function returning `Result<ImageSource>`:

```rust
fn step_my_effect(is_enabled: bool, args: MyStepArgs) -> Result<ImageSource> {
    if !is_enabled {
        return Ok(args.input);  // Pass through unchanged
    }

    // Load image from source (file or memory)
    let mut img = load_image_source(&args.input)?;

    // Process image...

    // Return result (saves to file if debug, keeps in memory otherwise)
    save_or_memory(img, "115_my_effect.png", args.is_debug)
}
```

3. Add to pipeline in `run_airo_inner()`:

```rust
time!("Applying my effect...", {
    current = step_my_effect(
        true,  // enable
        MyStepArgs {
            input: current,
            config: config.clone(),
            is_debug,
        }
    )?;
});
```

**Key principles:**

- Use `ImageSource` for all image parameters (not String file paths)
- All function arguments must be explicit - no implicit file reads or globals
- Thread images through pipeline using the `current` variable
- Use `save_or_memory()` for conditional debug file saving
- Use `load_image_source()` to convert ImageSource to RgbaImage
- Return `Result<ImageSource>` for consistency

4. Add config parameters to `AiroConfig` if needed

5. Document in configuration files

### Adding Default Configuration Parameters

1. Add field to `AiroConfig` struct
2. Add to TOML config file with sensible defaults
3. Apply in appropriate processing step
4. Document parameter purpose and valid ranges

## Known Limitations & Workarounds

| Issue                   | Status    | Notes                                                  |
| ----------------------- | --------- | ------------------------------------------------------ |
| Corner masking disabled | By design | Currently disabled in pipeline (step disabled)         |
| Screen masking disabled | By design | Final corner rounding not applied                      |
| vips integration        | Dead code | Old code left for reference, using native Rust instead |
| Desaturate step         | Removed   | Caused dead code warnings                              |
| Extract bar step        | Removed   | Functionality refactored into blur step                |

## Testing Strategy

**No formal test file exists for airo.rs.** Testing is manual:

1. **Unit config tests:** Add to `config.rs` if needed
2. **Integration tests:** Create `tests/airo_*.rs` for end-to-end pipelines
3. **Visual validation:** Compare output images against reference
4. **Performance profiling:** Use timing macro output to detect regressions

## References

- Configuration examples: Check TOML config files in project
- Band definitions: See `config.rs` Band struct
- Related tests: `tests/` directory
- Color utilities: `src/core/color.rs`
- Image utilities: `src/core/image.rs`

## `air` command (Waybar wallpaper treatment)

`air` is a separate command from `airo` (which stays untouched). One run resizes
the source, treats named areas, writes the composited full-size wallpaper, and
writes a sidecar `.json` with per-area metadata.

- Automatic mode evaluates glyph-scale contrast per area at a configurable
  target (`air.text_contrast`, default `7.0` for small Waybar text). Areas whose
  recommended text is already legible keep their pixels untouched.
- Areas use a keyed spec with no spaces:
  `--area name=top,x=0,y=0,w=100%,h=32`. The required keys are `name`, `x`,
  `y`, `w`, and `h`; geometry values are pixels or percentages. Unknown,
  duplicate, or missing keys are errors.
- `--blur-mode` selects the blur strategy:
  - `auto` (default): try automatic blur steps; keep the first candidate that
    meets the contrast target, or discard blur if none does. Rejects
    `--blur-radius`.
  - `fallback`: try automatic steps first; if none meets the target, apply and
    keep `--blur-radius`. Requires a radius greater than 0.
  - `force`: skip automatic steps and always apply and keep `--blur-radius`,
    even for legible areas or when contrast still fails. Requires
    `--blur-radius` (`0` disables blur).
  - `best_effort`: try automatic steps; if none meets the target, keep the best
    failed automatic candidate. Rejects `--blur-radius`.
- Each area gets a `text` recommendation. `air.text_hue_source` (`base` by
  default, or `primary`/`secondary`/`tertiary`) selects the palette role whose
  hue is preserved while tone is solved to meet the target. If no same-hue
  color reaches the required 90% pass rate, `text.mode` becomes `fallback_bw`
  with `#000000`/`#FFFFFF` and a `fallback_reason`.
- Radius is in final output pixels; automatic steps scale with area thickness
  and cap at 24px. `--feather-width` defaults to `2 × blur_radius` and fades
  outward beyond the area, clipped at screen edges.
- Scrims are never baked into the wallpaper (`scrim_applied: false`).
  `text.scrim` is solved for the recommended text color. Metadata also retains
  both fixed polarities: `scrim.light_text` (dark scrim) and `scrim.dark_text`
  (light scrim). Alpha values are CSS-ready and rounded up to two decimals.
- `--preset` selects a named preset from `air.presets`. Each preset is an
  array of `airify` CLI option strings, for example
  `["--text-contrast 12.0", "--blur-mode fallback", "--blur-radius 32"]`,
  parsed like command-line options. Explicit command-line options override
  preset values.
- `--gen-theme` accepts `no`, a centered percentage such as `80%` (which uses
  `x=10%,y=10%,w=80%,h=80%`), or explicit keyed dimensions
  `x=...,y=...,w=...,h=...` (no spaces) for the Material theme sidecar. The legacy `--entropy-threshold` flag is accepted as a deprecated
  no-op.

See `docs/superpowers/specs/2027-01-01-air-hue-text-design.md` for the
hue-preserving text algorithm and metadata schema, and
`docs/superpowers/specs/2027-01-01-air-contrast-design.md` for the underlying
contrast-driven treatment. Shared area analysis and scrim compositing remain in
`src/commands/helpers/areas.rs` for `metasize`.
