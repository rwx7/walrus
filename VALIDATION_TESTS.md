# Custom Deserializer Validation Tests

This document demonstrates the **fail-fast validation** implemented via custom serde deserializers in `src/config.rs`.

## Test Results

### ✅ Valid Size Formats (Accepted)

- `"1366x768"` → Passes validation, resolves to `Resolution`
- `"1920x1080"` → Passes validation, resolves to `Resolution`
- Any format: `"WIDTHxHEIGHT"` where WIDTH and HEIGHT are non-negative integers

### ❌ Invalid Size Formats (Rejected at Deserialization)

- `"invalid_size"` → **Error**: `Invalid size format 'invalid_size' (expected 'WIDTHxHEIGHT', e.g. '1366x768') for key `airo.size``

### ✅ Valid Bar Formats (Accepted)

- `"0,0,100%,24"` → Passes validation, resolves to `Bar { x: 0, y: 0, width: BarDim::Percent(100), height: 24 }`
- `"10,20,50%,30"` → Passes validation with percentage width
- Any format: `"X,Y,WIDTH[%],HEIGHT"` where X, Y, HEIGHT are integers and WIDTH is integer or percentage

### ❌ Invalid Bar Formats (Rejected at Deserialization)

- `"invalid,bar,format"` → **Error**: `Invalid bar format 'invalid,bar,format' (expected 'X,Y,WIDTH,HEIGHT' with optional %, e.g., '0,0,100%,24') for key `airo.bar``
- `"0,0"` → Too few components (needs 4)
- `"a,b,c,d"` → Non-numeric values

## Implementation Details

Custom deserializers located in [src/config.rs](src/config.rs):

### `mod size_serde`

- Validates format: `WIDTH x HEIGHT`
- Ensures both are non-negative integers
- Rejects malformed strings immediately during JSON parsing
- Error includes expected format hint and example

### `mod bar_serde`

- Validates format: `X , Y , WIDTH[%] , HEIGHT`
- Accepts percentage notation: `100%`, `50%`, etc.
- Ensures X, Y, HEIGHT are non-negative integers
- Rejects malformed strings immediately during JSON parsing
- Error includes expected format hint and example

## Attaching Validation to Config Fields

```rust
#[derive(Deserialize, Debug)]
pub struct UserAiroConfig {
    #[serde(default, with = "size_serde")]
    pub size: Option<String>,

    #[serde(default, with = "bar_serde")]
    pub bar: Option<String>,

    // ... other fields
}
```

## Failure Behavior

- **When**: Config JSON is parsed (during `config.load()`)
- **Result**: Process exits with error message, never enters rendering pipeline
- **Error Chain**: serde deserializer error → wrapped in `anyhow::Result` → printed to stderr
- **Example**: `Error loading config: Invalid size format ... for key `airo.size``

## Key Principles

1. **Fail-Fast**: Validation happens at deserialization, not downstream
2. **Clear Errors**: Each validator includes format hints and examples
3. **Idiomatic Rust**: Uses serde's `#[serde(with = "module")]` pattern (equivalent to Go's Marshal/Unmarshal)
4. **Type Safety**: Concrete types (`Resolution`, `Bar`) only exist after successful validation

## Testing Custom Deserializers

Run validation tests:

```bash
# Valid size format
cargo run -- airo image.jpg output.jpg --config <(echo '{...,"size":"1920x1080",...}')

# Invalid size format (fails at config load)
cargo run -- airo image.jpg output.jpg --config <(echo '{...,"size":"invalid",...}')

# Valid bar with percentage
cargo run -- airo image.jpg output.jpg --config <(echo '{...,"bar":"10,20,50%,30",...}')

# Invalid bar format (fails at config load)
cargo run -- airo image.jpg output.jpg --config <(echo '{...,"bar":"invalid",...}')
```

All validation errors occur before the rendering pipeline starts, preventing invalid configurations from reaching downstream code.

## `air` command (composited wallpaper)

- Config key: `air.size` — required (or `--size WxH`). Example error: `Air size must be specified (e.g. '1920x1080')`
- Config key: `air.output` — output wallpaper path (default `wallpaper.png`); `--output` overrides it
- Config key: `air.areas` — named area specs; repeat `--area name=x,y,width,height` to override them. Coordinates and dimensions accept pixels or percentages
- Config keys: `air.blur_radius`, `air.noise`, `air.entropy_threshold` (default 40), and `air.feather_width` (default 12)
- CLI overrides: `--entropy-threshold`, `--blur-radius`, and `--feather-width` override the config for one invocation
- `air` uses 16-level, distance-1 horizontal and vertical GLCM entropy. Low-entropy areas preserve the source pixels; high-entropy areas receive blur and feathering
- Metadata includes the existing palette plus a `glcm` object with `entropy`, `contrast`, `homogeneity`, `dissimilarity`, and `correlation`, and includes `blur_radius`
- `air` scrim values are recommendations only; `scrim_applied` is false for `air`
- Optional `--add-text` draws centered alternating `x` and 1px-outline circle glyphs in black or white for visual inspection. It uses direct pixel drawing and no font package; the normal Runt task does not enable it
- Smoke run: `cargo run --release --features wallpaper -- air image.png --size 1920x1080 --output /tmp/wallpaper.png --area top=0,0,100%,30 --area left=0,0,30,100% --entropy-threshold 40 --blur-radius 12 --feather-width 32`
  → writes `/tmp/wallpaper.png` and sibling `/tmp/wallpaper.json` with GLCM metadata
