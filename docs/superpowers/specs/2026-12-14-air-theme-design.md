# Design: `air` one-shot theme generation

## Intent

`air` currently produces two image artifacts (`air-bar.png`, `air-lockscreen.png`).
Deriving a color theme today requires manual chaining: `avgcolor` → extract hex →
`gen-material`. The user wants one `air` run to produce all three outputs.

## Goals

- One `air` invocation writes bar PNG, lockscreen PNG, and `air-theme.json` to `output_dir`.
- Theme source color = average/dominant color of the inner 80% of the resized image
  (centered crop, 10% margin each side), analyzed at target resolution.
- Theme JSON has the exact same shape `gen-material` emits (`metadata` + `palette`),
  so downstream `render`/`merge` consumers see one structure.
- Theme scheme (dark/light) follows the existing `air.mode` knob.

## Non-goals

- No config surface for the theme yet (inner-80% and `tonal_spot` variant hardcoded;
  `[air.theme]` config is a later change if wanted).
- `avgcolor` / `gen-material` commands stay untouched.
- No entropy/scrim output from the theme step.
- No piping of the theme into waybar/swaylock config (that's `render`/`merge` territory).

## Decisions (approved)

- **Source region:** inner 80% centered crop of the already-resized image
  (option 1, user-approved). Analyze at target res — matches `metasize` precedent
  (metasize resizes to target first, then analyzes). No extra downscale step.
- **Approach:** in-process reuse — call `analyze_region` + `ThemeBuilder` directly.
  Rejected: shelling out to `walrus avgcolor`/`gen-material` binaries (self-invocation
  path issues, slower, pointless behind the same `wallpaper` feature).
- **Failure behavior:** if analysis or theme build fails, warn on stderr, skip
  `air-theme.json`, still write both PNGs. The image artifacts must not die over theme.
- **Serialization:** reuse `gen_material`'s `Theme`, `ColorPalette`, `scheme_to_palette`,
  `output_json` — make them `pub` (or lift to a shared module) rather than duplicate.

## Pipeline change (in `run_air`, `src/commands/air.rs`)

After the existing resize step:

1. Compute inner-80% rect on the resized image:
   `x = w/10, y = h/10, w' = 8*w/10, h' = 8*h/10` (integer math, clamp ≥ 1px).
2. Crop, `analyze_region(&crop, 4)` → `quantize.base` hex.
3. `hex_to_argb` → `ThemeBuilder::with_source(hex).variant(TonalSpot)` → build.
4. Select scheme by `air.mode` (dark/light).
5. Serialize via gen-material's `Theme`/`output_json` → write `<output_dir>/air-theme.json`.
6. `WALRUS_DEBUG` timing phase for the theme step, matching existing `air_phase!` macro.

## Constraints

- Everything stays behind the `wallpaper` feature (already true for all three pieces).
- No new dependencies.
- `mcu-material-color` is vendored in `third_party/` — `ThemeBuilder` API is available there.

## Left to the builder

- Exact signatures for the lifted/`pub`-ified gen_material helpers.
- Whether `hex_to_argb` stays private in `gen_material` or moves to a shared spot.
- Test placement (extend `tests/air.rs`).

## Testing

- Extend `tests/air.rs`: theme file exists in output dir, palette keys present,
  `metadata.source_color` is a valid hex, mode matches `air.mode`.
- Failure path: theme build error → PNGs still written, warning on stderr.