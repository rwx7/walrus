# metasize — Implementation Specification

This document is the authoritative spec for the `metasize` CLI subcommand, resolved through design iterations.

## High-level Goal

- Resizes an input wallpaper (`--crop WxH`, using fit semantics)
- Optionally applies `airo` effects (reuse existing `airo` command in-process)
- Analyzes named regions: runs quantize and entropy calculations
- Writes a resized wallpaper (`--output-wallpaper`) and metadata JSON (`--output-meta`)

## CLI Surface

```bash
walrus metasize \
  --crop 2560x1440 \
  --airo-bar 0,0,100%,24 \
  --region top_left=0,0,100%,24 \
  --region main=10%,10%,80%,80% \
  --quality 85 \
  --output-wallpaper /path/to/wallpaper.jpg \
  --output-meta /path/to/wallpaper.json \
  INPUT.jpg
```

---

## Implementation Specification

### 1. Command Structure

**File to add:** `src/commands/metasize.rs`

**Function signature:**

```rust
pub fn run_metasize(args: MetasizeArgs) -> anyhow::Result<()>
```

**Registration:**

- Add to `src/commands/mod.rs`: `pub mod metasize;`
- Add subcommand in `src/main.rs` clap enum.

---

### 2. CLI Arguments (clap)

Define `MetasizeArgs` struct with:

| Flag                        | Type             | Required | Description                                                                        |
| --------------------------- | ---------------- | -------- | ---------------------------------------------------------------------------------- |
| `input`                     | `String`         | Yes      | Input image path (positional)                                                      |
| `--crop <WxH>`              | `String`         | Yes      | Final image dimensions (fit semantics, e.g., `2560x1440`)                          |
| `--airo-bar <x,y,w,h>`      | `Option<String>` | No       | Airo bar rectangle (maps to `AiroArgs.bar`; size derived from `--crop` at runtime) |
| `--region <name=x,y,w,h>`   | `Vec<String>`    | No       | Named region spec (repeatable; optional, default creates `main=0,0,100%,100%`)     |
| `--quality <0-100>`         | `Option<u8>`     | No       | JPEG quality (default 80)                                                          |
| `--output-wallpaper <PATH>` | `String`         | Yes      | Output wallpaper path                                                              |
| `--output-meta <PATH>`      | `String`         | Yes      | Output metadata JSON path                                                          |

**Notes:**

- Region names must be valid Rust identifiers (start with letter, followed by alnum/underscore).
- If no `--region` provided, create default: `main=0,0,100%,100%`.
- `--airo-bar` is optional; if not provided, skip airo processing.
- Output files overwrite existing files without prompting.

---

### 3. Region Spec Parsing

Each `--region` argument is: `name=x,y,w,h`

**Rules:**

- `x,y,w,h` can be pixels (e.g., `100`) or percentages (e.g., `45%`).
- Percentages are relative to final crop dimensions.
- Name must be a valid Rust identifier (regex: start with `[a-zA-Z]`, followed by `[a-zA-Z0-9_]*`).
- Fail on duplicate names.
- Use `crate::core::dim::Rect::from_percentage_str(&spec, img_w, img_h)` to resolve percentages.

---

### 4. Image Processing Flow

1. **Parse crop:** Call `crate::core::dim::Resolution::from_str(&crop_arg)`. Error if invalid.

2. **Load input image:** Read from disk (support JPEG, PNG).

3. **Resize:** Call `crate::core::image::resize(&input_path, &tmp_resized_path, w, h)`:
   - Implements "fit" (maintain aspect ratio, centered).
   - Returns RGBA image saved as temporary PNG.

4. **Optional airo effects:** If `--airo-bar` provided:
   - Load config: `crate::config::load_config_default()`.
   - Construct `crate::commands::airo::AiroArgs`:
     - Set `bar` from `--airo-bar`.
     - Derive `size` from final crop dimensions at runtime.
     - Set `config: Some(loaded_config)`.
   - Call `crate::commands::airo::run_airo(airo_args)`.
   - Use output file for region analysis; else use resized image.

5. **For each region:**
   - Resolve name and spec to pixel `Rect` using final image dimensions.
   - Clamp to image bounds; if width or height becomes 0, log warning via `eprintln!` and skip.
   - Extract subimage → `image::RgbaImage`.
   - Call `crate::commands::helpers::quantize_image_n(&section, 4)` → `QuantizeResult` with `base`, `primary`, `secondary`, `palette`, `counts`.
   - Convert to luma, call `crate::commands::avg_color::calculate_entropy(&luma_data)` → f32.
   - **On quantize error:** print error and exit (not a fallback case).
   - Build `RegionResult` JSON object.

6. **Write outputs:**
   - `--output-wallpaper`: save resized/processed image (RGBA, format by extension, JPEG with `--quality`).
   - `--output-meta`: write pretty-printed metadata JSON.

---

### 5. Metadata JSON Schema

**Top-level object:**

```json
{
  "input": "~/Pictures/wallpaper.jpg",
  "crop": "2560x1440",
  "output": "~/wallpaper_processed.jpg",
  "regions": {
    "region_name": { ... }
  }
}
```

**Per-region object (`RegionResult`):**

```json
{
  "spec": "0,0,100%,24",
  "rect": { "x": 0, "y": 0, "width": 2560, "height": 24 },
  "dominant": "#112233",
  "primary": "#445566",
  "secondary": "#778899",
  "entropy": 12.5,
  "quantize": {
    "palette": ["#112233", "#445566", "#778899", "..."],
    "counts": [123, 45, 67, ...]
  }
}
```

**Serialization:**

- Pretty-printed JSON (2-space indentation).
- All paths tildified (replace `$HOME` with `~`; if unavailable or path outside home, use absolute path).

---

### 6. Temporary Files

- Store intermediate images in `std::env::temp_dir()` with pattern: `walrus_metasize_{pid}_{counter}.png`.
- Leave temp files on disk (for debugging).
- Final outputs overwrite existing files.

---

### 7. Error Handling

**Fail fast on:**

- Invalid `--crop` spec.
- Invalid region spec (malformed `name=x,y,w,h`).
- Duplicate region names.
- Region names not valid Rust identifiers.
- File I/O errors.
- Quantize failures (print error → exit).

**Per-region warnings (log via `eprintln!`, continue):**

- Region rect resolves to zero width/height.

---

### 8. Logging

Use `eprintln!` for step logs:

- "Resizing image to {crop}..."
- "Applying airo effects..."
- "Processing region: {name}..."
- "Writing output wallpaper..."
- "Writing metadata..."

---

### 9. Internal Helper Functions

Add to `src/commands/metasize.rs`:

- `fn parse_region_arg(arg: &str) -> anyhow::Result<(String, String)>` — parse `name=spec`, validate name.
- `fn resolve_rect_from_spec(spec: &str, img_w: u32, img_h: u32) -> anyhow::Result<Rect>` — call `Rect::from_percentage_str`.

Add to `src/core/file_path.rs`:

- `pub fn tildify(path: &Path) -> String` — replace `$HOME` with `~` or return absolute path.

---

### 10. Tests

**Unit tests** (in `src/commands/metasize.rs`):

- `test_parse_region_arg_valid` — parse `"top_left=0,0,50%,100%"` → (name, spec).
- `test_parse_region_arg_invalid_name` — reject names with hyphens/spaces.
- `test_resolve_rect_from_spec` — resolve percentages correctly.

**Integration test** (new file `tests/metasize_integration.rs`):

- Create fixture: `tests/fixtures/wallpaper_small.png` (256×256 synthetic).
- Run `run_metasize` with minimal args: `--crop 256x256 --output-wallpaper /tmp/out.png --output-meta /tmp/out.json input.png`.
- Assert output files exist, JSON is parseable, contains keys: `input`, `crop`, `output`, `regions.main.dominant` (hex).

---

## Implementation Notes

- Use `anyhow::Result<()>` for error propagation.
- No parallelism (sequential region processing).
- `airo` is applied in-process (not spawned as external process).
- Theme generation is out-of-band (metadata JSON only, no theme output from this command).
- All paths in metadata are tildified.
