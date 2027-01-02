# Design: single-pass blur with target-contrast gating for `air`

## Intent

`walrus air` produces a wallpaper from an existing image by smudging (blurring)
predefined rectangular areas so text overlaid by a transparent waybar is
legible. All image processing happens once at wallpaper set-time; the waybar
reads sidecar JSON metadata at runtime and performs zero image processing.

This design streamlines the current `air` so that:

- Blur is kept **only if** the blurred crop meets the target contrast. If blur
  does not bring the area up to target, the original pixels are kept and the
  blur is discarded (`blur_reason: "blur_insufficient"`).
- The final-wallpaper re-evaluation pass is removed. Metadata is built from
  the single raw-or-blurred crop report, not from a re-crop of the composited
  wallpaper.
- Hue-preserving text is retained (dark green text on light green areas).
- Scrim metadata remains advisory (`scrim_applied: false`) for waybar override.

## Goals

- One-time wallpaper processing at set-time; no per-frame image processing in
  the waybar.
- Blur is kept iff `blurred_report.text.pass_rate + EPSILON >= required_pass_rate`
  (0.90). Otherwise original pixels are preserved.
- Hue-preserving text color when a qualifying HCT candidate exists; black/white
  fallback otherwise.
- Sidecar metadata contains `text.color`, `text.scrim.alpha`, `blur_applied`,
  `blur_radius`, `feather_width`, and related fields for waybar consumption.
- `scrim_applied` is always `false` — scrim is advisory metadata, not painted
  into the wallpaper.

## Non-goals

- No backdrop-filter or compositor runtime blur.
- No re-evaluation of final composited wallpaper pixels (removes the second
  metadata pass).
- No replacement of k-means with plain mean color (k-means is needed for clean
  hue seeds).
- No dynamic wallpaper regeneration when the waybar moves or resizes.

## Anti-goals

- Blur applied to an area where the blurred result still fails the contrast
  target.
- Waybar required to load or process image data at runtime.
- Hue text discarded in favor of black/white only.

## Constraints

- Feature-gated behind `--features wallpaper`.
- Area specs support `%` units and are clamped to image bounds.
- Contrast target is user-configurable (`text_contrast`, default 7.0, range
  1.0–21.0).
- Hue seed source is user-configurable (`text_hue_source`:
  base/primary/secondary/tertiary).
- Multiple areas composite in order; later areas over earlier ones.
- Feathering fades the blur outward beyond the area boundary and respects
  screen edges (no feather bleed at image boundaries).
- Output alpha forced to 255 on all pixels.

## Approaches considered

| Approach | Description | Trade-off |
|----------|-------------|-----------|
| **A: Single-pass blur with target gating (recommended)** | Evaluate raw crop → if not legible, blur once → evaluate blurred → keep blur only if it meets target; otherwise keep original pixels. Single metadata pass. | Slightly more code than fixed-blur, but honors "discard blur if it doesn't meet target." |
| B: Fixed blur always | Blur every non-legible area unconditionally; never verify the blurred result passes. | Simpler, but violates the core requirement. |
| C: No blur, scrim only | No wallpaper pixel changes; metadata only. Waybar draws scrim rect. | No smudging effect; user wants blur once at set-time. |
| D: Mean-luminance text only | Drop hue-preserving text and k-means; average luminance → black or white. | Cannot produce dark green on light green. |

## Key decisions

### Blur decision rule

1. Evaluate contrast on the raw crop.
2. If already legible → `blur_applied: false`, `blur_reason: "already_legible"`, original pixels.
3. If not legible → blur once with manual or auto radius, evaluate the blurred crop.
4. If blurred meets target → `blur_applied: true`, `blur_reason: "met_target"`, blurred pixels.
5. If blurred does **not** meet target → `blur_applied: false`,
   `blur_reason: "blur_insufficient"`, original pixels (blur discarded).

### No final-wallpaper re-evaluation

Metadata is built from the single raw-or-blurred crop report. No re-crop of the
composited wallpaper, no second contrast pass over final pixels.

### Text color

Hue-preserving HCT candidate search (tone 1–99, hue drift ≤ 5.0°, chroma ≥ 8.0).
Fallback to black/white with `fallback_reason` (`same_hue_unattainable` or
`low_seed_chroma`).

### Scrim

Analytic binary search for minimum alpha reaching target contrast for 90% of
glyph cells. Rounded up to 2 decimals. Written to metadata; `scrim_applied:
false`.

### Blur radius

Manual override (CLI/config/preset) or `auto_blur_radius(rect.width,
rect.height)` heuristic.

### Feather

Manual override or `auto_feather_width`; applied only when blur is kept.

## API changes

### `air` command (`src/commands/air.rs`)

Rewrite the per-area loop:

- Remove the final-wallpaper re-crop and second contrast pass.
- Implement the single-pass decide-blur-then-compose flow above.
- Keep `composite_rect`, feathering, noise, preview, and wallpaper save
  unchanged.
- Keep writing sidecar JSON metadata from the single report.

### Contrast engine (`src/commands/helpers/contrast.rs`)

No signature changes. `evaluate_contrast_with_options`, `recommend_text`,
`required_scrim_alpha`, and `blur_materially_improves` are retained. Call sites
in `air.rs` are simplified: `blur_materially_improves` is replaced by a direct
"does blurred pass target?" check.

### Configuration (`src/config.rs`)

No changes. `UserAirConfig`/`ResolvedAirConfig` already support
`text_contrast`, `text_hue_source`, `blur_radius`, `feather_width`, and
presets.

## Metadata contract

Per area, unchanged fields plus simplified blur reasoning:

```json
{
  "blur_applied": false,
  "processed": false,
  "blur_radius": 0,
  "blur_reason": "blur_insufficient",
  "feather_width": 0,
  "scrim_applied": false,
  "text": {
    "color": "#006400",
    "mode": "same_hue",
    "hue_source": "base",
    "pass_rate": 0.9453,
    "min_contrast": 7.08,
    "fallback_reason": null,
    "scrim": { "color": "#000000", "alpha": 0.0 }
  },
  "contrast": {
    "target": 7.0,
    "required_pass_rate": 0.9,
    "glyph_scale": 16,
    "light_text": { "pass_rate": 0.78, "scrim_alpha": 0.0 },
    "dark_text": { "pass_rate": 0.22, "scrim_alpha": 0.42 }
  }
}
```

`blur_mode` values: `auto`, `fallback`, `force`, `best_effort`.
`blur_reason` values: `already_legible`, `manual_disabled`, `no_candidate`,
`met_target`, `forced`, `fallback_radius`, `best_effort`, `blur_insufficient`.

## Consumer contract

Waybar templates use `areas.<name>.text.color` directly for text and
`areas.<name>.text.scrim` only when a group background/scrim is needed. Zero
image processing at runtime.

## Edge cases

- Tiny/1x1 areas: no blur candidate; original pixels kept, metadata still
  serializes without panicking.
- Blur insufficient: original pixels kept, `blur_applied: false`,
  `blur_reason: "blur_insufficient"`.
- Manual `--blur-radius 0`: blur disabled, `blur_reason: "manual_disabled"`.
- Legacy `--entropy-threshold`: accepted as hidden no-op, no effect on pixels.

## Validation and performance

Tests to add/update in `tests/air.rs`:

- Blur rejected when it fails target: area stays pixel-identical to source,
  `blur_applied: false`, `blur_reason: "blur_insufficient"`.
- Blur kept when it meets target: `blur_applied: true`, `blur_reason:
  "met_target"`.
- Metadata built from single pass: no expectations on final-wallpaper
  re-evaluation fields.
- Config defaults/overrides and legacy configs continue to pass.
- Existing metasize, airo, presets, preview, multi-area, and legacy
  `--entropy-threshold` tests continue to pass.
- Release-mode performance test remains under 500 ms.

## Documentation updates

- Update `docs/AIRO_DEV.md` if `blur_reason` values or metadata contract
  change in user-facing ways.
- This spec extends `2027-01-01-air-contrast-design.md` and
  `2027-01-01-air-hue-text-design.md`; no changes to those docs required.

## Approval

This design covers the approach and decisions. If you approve it, the next step
is the implementation plan (superpowers:writing-plans). Say so, or tell me what
to change.
