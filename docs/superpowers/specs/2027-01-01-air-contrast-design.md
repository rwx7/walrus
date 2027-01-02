# Design: contrast-driven `air` treatment

> **Extended:** Contrast target defaults and hue-aware text recommendations are
> now specified in [`2027-01-01-air-hue-text-design.md`](2027-01-01-air-hue-text-design.md).
> The default target is 7:1 rather than 4.5:1, `air` emits a per-area `text`
> recommendation, and blur decisions use that recommendation. The wallpaper
> treatment, no-baked-scrim rule, legacy compatibility, and shared `metasize`
> behavior described below remain in effect.

## Intent

Make `air` keep wallpapers untouched unless glyph-scale texture actually harms
bar text legibility. Blur is the exceptional fix for local texture; both
polarity scrim recommendations are metadata for Waybar when tone or contrast
needs help.

## Behavior

1. Resize the source once to the target size (`Mode::Fill` semantics, using
   `fast_image_resize`).
2. Split each area into glyph-scale cells sized from the area's thinner
   dimension (`thickness / 2`, clamped 1–32 px). For a 32 px bar this is 16 px.
3. For each cell, average sRGB and evaluate WCAG contrast against both white
   text and black text, plus the hue-preserving text recommendation. An area is
   comfortably legible when at least 90% of cells meet the configured contrast
   target (default 7:1; this spec originally used 4.5:1).
4. If either polarity is already comfortably legible, leave the area pixels
   untouched. Uniform and smooth midtone/sky areas therefore need no blur;
   scrim metadata handles the failing polarity.
5. Otherwise, simulate one modest blur candidate whose radius is tied to bar
   thickness (`thickness / 4`, clamped 1–24 px) and expressed in true final
   output pixels. Apply it only when it improves the best polarity pass rate
   by at least 5 percentage points or reduces the best required scrim alpha by
   at least 0.05.
6. Never bake a scrim into the wallpaper. `scrim_applied` stays `false`; the
   user can choose text color adaptively and add a Waybar group background
   when needed.
7. Evaluate final metadata from the final wallpaper pixels, after blur,
   feathering, and any overlapping areas.

## Metadata

Per area:

```json
{
  "blur_applied": false,
  "processed": false,
  "blur_radius": 0,
  "blur_reason": "already_legible",
  "feather_width": 0,
  "scrim_applied": false,
  "scrim": {
    "light_text": { "color": "#000000", "alpha": 0.0 },
    "dark_text": { "color": "#ffffff", "alpha": 0.0 }
  },
  "text": {
    "color": "#B8D4F0",
    "mode": "same_hue",
    "hue_source": "base",
    "pass_rate": 1.0,
    "min_contrast": 7.0,
    "fallback_reason": null,
    "scrim": { "color": "#000000", "alpha": 0.0 }
  },
  "contrast": {
    "target": 7.0,
    "required_pass_rate": 0.9,
    "glyph_scale": 16,
    "light_text": { "pass_rate": 1.0, "scrim_alpha": 0.0 },
    "dark_text": { "pass_rate": 0.0, "scrim_alpha": 0.46 }
  }
}
```

- `scrim.light_text` is the dark scrim (`#000000`) for light bar text.
- `scrim.dark_text` is the light scrim (`#ffffff`) for dark bar text.
- Alpha values are rounded up to two decimals for direct CSS use.
- `blur_radius` is the effective applied radius in final output pixels; it is
  `0` when no blur was applied. `processed` matches `blur_applied`.

## Configuration and CLI

- Automatic mode is the default and ignores the legacy entropy threshold.
- `air.text_contrast` selects the WCAG target (default `7.0`).
- `air.text_hue_source` selects the palette role used to seed hue-preserving
  text (`base` by default, or `primary`, `secondary`, `tertiary`).
- `--preset` selects a named preset from `air.presets`. Each preset is a list
  of CLI option strings (for example `["--text-contrast 12.0"]`) parsed like
  command-line options; explicit CLI options override preset values. Legacy
  object presets with `blur_radius`/`feather_width` are accepted for
  compatibility, with `entropy_threshold` ignored.
- Areas use keyed specs: `name=NAME,x=...,y=...,w=...,h=...` with no spaces;
  unknown, duplicate, or missing keys are rejected.
- `--blur-mode` selects the blur strategy: `auto` (default, discard failed
  automatic blur), `fallback` (automatic steps first, then keep
  `--blur-radius`), `force` (skip automatic steps and keep `--blur-radius`
  everywhere), or `best_effort` (keep the best failed automatic candidate).
  `--blur-radius` is rejected by `auto`/`best_effort` and required by
  `fallback`/`force`; `0` disables blur in `force`.
- `--feather-width` overrides automatic feather (default is 2x the blur radius
  when blur is applied; the feather fades outward beyond the area and is
  clipped at screen edges).
- Legacy `air.blur_radius`, `air.feather_width`, and `air.entropy_threshold`
  config fields remain accepted. `metasize` continues using the shared region
  analysis and scrim compositing unchanged.
- `--entropy-threshold` remains accepted as a hidden deprecated no-op.
