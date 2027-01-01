# Design: hue-preserving text recommendations for `air`

## Intent

Bar text should keep the hue of the wallpaper area's dominant color while
adjusting tone/contrast to meet a stricter small-text WCAG target. `air` should
recommend a concrete text color per area, with pure black/white as a fallback
when the hue-preserving candidate cannot meet the target.

This builds on `2027-01-01-air-contrast-design.md`. The wallpaper treatment
(optional contrast-driven blur, no baked scrims) stays the same; the contrast
engine gains a hue-aware text solver and the metadata exposes its result.

## Goals

- Preserve the hue of a chosen palette color while changing tone (and chroma
  only as required by the color gamut) to achieve contrast.
- Default to a 7:1 WCAG target for normal/small text (Waybar text is 13px).
- Fall back to high-contrast `#000000` or `#FFFFFF` when no valid same-hue
  candidate meets the target pass rate.
- Emit scrim metadata that is actually valid for the recommended text color,
  not only for pure black/white text.
- Base blur decisions on whether the recommended text is legible, not on a
  fixed black/white polarity.
- Keep `air` under the existing 500 ms budget and leave `metasize` behavior
  untouched.

## Non-goals

- Baking text colors or scrims into the wallpaper.
- Shifting hue for readability (including the yellow/lime hue shift in
  `contrast_color_readable`).
- Consuming a theme accent color from the theme pipeline; the hue seed comes
  from the area palette already computed by `air`.
- Changing `metasize`, `airo`, or the legacy `air` blur/feather preset system.

## Key decisions

### Contrast target

- Add an `air.text_contrast` config value, default `7.0`, validated to
  `[1.0, 21.0]`.
- Replace the previous fixed `4.5` target for all `air` contrast calculations
  (natural pass rate, fallback choice, scrim alpha, blur materiality).
- Keep `REQUIRED_PASS_RATE = 0.90`: the target must be met on at least 90% of
  glyph-scale cells.
- Keep existing glyph-scale cell construction and area blur radius/feather
  rules unchanged.

### Hue seed

- Add `air.text_hue_source` with values `base` (default), `primary`,
  `secondary`, `tertiary`. It selects which quantized area color supplies the
  preferred hue.
- Compute the area palette once from the original resized crop (as today) and
  fix the selected seed color for before-blur, after-blur, and final wallpaper
  evaluations. Blur or overlapping areas must not silently change the text hue.
- Parse the seed color into HCT and preserve its hue. Tone may vary across the
  full range; chroma may be clamped only as required by the HCT/sRGB gamut.
- A seed is usable only if its HCT chroma is at least `MIN_HUE_CHROMA = 8.0`.
  Near-neutral seeds have unstable hue and go directly to black/white
  fallback with `fallback_reason = "low_seed_chroma"`.

### Same-hue candidate generation

For each tone candidate, convert HCT to final 8-bit sRGB and evaluate the
actual emitted color. Do not evaluate theoretical HCT values that may change
during gamut mapping/rounding.

1. For tones `1..=99`, keep the seed hue and seed chroma (clamped to gamut),
   convert to sRGB bytes, and convert back to HCT to validate the emitted
   color:
   - hue drift from the seed must be `<= MAX_HUE_DRIFT = 5.0` degrees;
   - emitted chroma must remain `>= MIN_HUE_CHROMA`.
   Candidates failing either check are invalid (tone 0/100 collapse to neutral
   and are naturally rejected by the chroma check).
2. Compute the candidate's WCAG relative luminance from the emitted bytes and
   evaluate contrast against every glyph-scale cell's average background
   luminance.
3. Keep candidates whose pass rate meets `REQUIRED_PASS_RATE` at
   `text_contrast`.
4. Among qualifying candidates, choose the one with the smallest tone distance
   from the seed (`abs(candidate_tone - seed_tone)`). Ties prefer higher pass
   rate, then lower required scrim alpha.
   This applies the smallest tonal change that satisfies the requirement rather
   than forcing maximum contrast.

If no candidate qualifies, use the black/white fallback.

### Black/white fallback

When no same-hue candidate qualifies, choose between `#000000` and `#FFFFFF`
by higher target pass rate; tie-break by lower required scrim alpha, then by
preferring the polarity with better contrast against the area's average
background luminance.

The recommendation records:

- `mode = "fallback_bw"`;
- `fallback_reason = "low_seed_chroma"` or `"same_hue_unattainable"`.

If neither black nor white reaches the required pass rate (for example, a
uniform midtone background where 7:1 is impossible without a scrim), keep the
better black/white recommendation, report its real pass rate, and let scrim
metadata cover the deficit. Blur may still be considered using the existing
materiality thresholds.

### Scrim recommendation for the chosen text

Existing `scrim.light_text` / `scrim.dark_text` metadata remains for explicit
white/black text consumers, evaluated at `text_contrast`.

Add a scrim recommendation tied to the chosen text color:

- If the recommended text is dark (`relative_luminance < 0.179`), use a white
  (`#FFFFFF`) scrim; otherwise use black (`#000000`).
- For each cell, solve the minimum scrim alpha that gives `text_contrast`
  between the blended cell and the chosen text color.
- Take the alpha at the `REQUIRED_PASS_RATE` quantile, round up to two
  decimals, and validate after rounding.
- Scrims are still recommendations only; `scrim_applied` stays `false`.

This guarantees that using `text.color` with `text.scrim` (as a Waybar group
background) actually reaches the target over the area.

### Blur decisions

- `ContrastReport::is_legible()` becomes: the recommended text (same-hue or
  fallback) meets `REQUIRED_PASS_RATE`. A legible black/white fallback also
  means the area does not need blur.
- Before/after blur simulations use the same `ContrastOptions` (target and
  fixed hue seed) so results are comparable.
- `blur_materially_improves()` compares the before/after recommended text:
  pass-rate improvement `>= 0.05` or recommended scrim alpha reduction
  `>= 0.05`, unchanged thresholds.
- A blurred candidate may change the recommendation from fallback to same-hue
  (or vice versa); that is a valid outcome and is reflected in final metadata.
- Manual `--blur-radius`, `--feather-width`, and `--preset` behavior is
  unchanged.

## API changes

### Contrast engine (`src/commands/helpers/contrast.rs`)

- Replace the single fixed target with options:
  - `ContrastOptions { target_contrast: f32, hue_seed: Option<Hct> }`.
  - Keep a convenience `evaluate_contrast(img)` using default `7.0` and no
    hue seed (for tests/callers that only need polarity metrics), plus
    `evaluate_contrast_with_options(img, &options)`.
- Add `TextMode` (`SameHue`, `FallbackBw`) and `TextRecommendation`:
  - emitted hex color;
  - mode and hue source;
  - `pass_rate`;
  - achieved contrast at the required-pass-rate boundary;
  - `fallback_reason: Option<&'static str>`;
  - its scrim `{ color, alpha }`.
- Add hue candidate search and post-rounding WCAG validation helpers.
- Generalize scrim solving to accept arbitrary text RGB and scrim RGB rather
  than assuming pure black/white text.
- Update `ContrastReport` to carry `text: TextRecommendation`; retain
  `light_text`/`dark_text` polarity metrics at the configured target.
- Keep `blend_scrim_in_place` for tests/validation.

### `air` command (`src/commands/air.rs`)

- Quantize the original area crop before evaluating contrast so the
  `text_hue_source` seed is available. Resolve the seed once per area and reuse
  it for all evaluations.
- Pass `text_contrast` and seed hue into before/after blur evaluation and final
  metadata evaluation.
- Keep final evaluation on the final wallpaper pixels (after blur, feather,
  noise, and overlaps), as today.

### Configuration (`src/config.rs`, `src/assets/walrus.jsonc`)

- Add to `UserAirConfig` and `ResolvedAirConfig`:
  - `text_contrast: f32` with default `7.0`;
  - `text_hue_source: TextHueSource` with default `base`.
- Unknown values for `text_hue_source` are a config error; out-of-range
  `text_contrast` is a resolve error.
- Missing fields in existing user configs take the defaults.
- Update embedded config assertions and config tests.
- Presets continue to hold only `blur_radius` and `feather_width`.

## Metadata contract

Per area, additions are marked with comments (`//` is illustrative, not valid
JSON):

```json
{
  "base": "#3A5066",
  "text": {
    "color": "#B8D4F0",
    "mode": "same_hue",
    "hue_source": "base",
    "pass_rate": 0.9453,
    "min_contrast": 7.08,
    "fallback_reason": null,
    "scrim": {
      "color": "#000000",
      "alpha": 0.0
    }
  },
  "scrim": {
    "light_text": { "color": "#000000", "alpha": 0.0 },
    "dark_text": { "color": "#FFFFFF", "alpha": 0.42 }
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

Field definitions:

- `text.color`: final emitted sRGB hex, either hue-preserving or `#000000`/
  `#FFFFFF` fallback.
- `text.mode`: `"same_hue"` or `"fallback_bw"`.
- `text.hue_source`: resolved source role (`base`, `primary`, `secondary`,
  `tertiary`).
- `text.pass_rate`: fraction of glyph cells meeting target contrast against
  the emitted `text.color`, rounded to four decimals.
- `text.min_contrast`: WCAG contrast at the required pass-rate boundary (the
  contrast achieved on the worst cell within the required passing quantile),
  rounded to two decimals. When `pass_rate >= required_pass_rate`, this is
  `>= target`.
- `text.fallback_reason`: `null` for same-hue, otherwise
  `"low_seed_chroma"` or `"same_hue_unattainable"`.
- `text.scrim.color` / `alpha`: recommended scrim for `text.color`; alpha
  rounded up to two decimals and validated after rounding.
- Legacy `scrim.light_text` / `scrim.dark_text` and
  `contrast.light_text` / `contrast.dark_text` remain, now solved at
  `text_contrast`.
- Alpha values remain CSS-ready two-decimal values; all existing area fields
  (`rect`, palette, `blur_applied`, `processed`, `blur_radius`,
  `blur_reason`, `feather_width`, `quantize`, `scrim_applied`, etc.) remain.

## Consumer contract

Waybar templates should use `areas.<name>.text.color` directly for text and
`areas.<name>.text.scrim` only when a group background/scrim is needed. They
must not re-derive a text color from `base` with color filters or use removed
`entropy` fields. Updating templates in the dotfiles repository is a separate
change; this spec defines the metadata they can rely on.

## Edge cases

- Tiny/1x1 areas: no same-hue candidate qualifies for 7:1 unless contrast
  actually passes; fallback and metadata still serialize without panicking.
- Seed parse failure or low chroma: fallback black/white with a recorded reason.
- 8-bit rounding: all candidate qualification and final validation use emitted
  sRGB bytes, not idealized HCT values.
- Cells with mixed dark/light content: no single text color may qualify; fall
  back to black/white and use scrim metadata and optional blur normally.
- Areas with `blur_applied = false`: text recommendation and fast path are
  still emitted; pixels remain untouched.
- `metasize` and existing `areas.rs` behavior remain unchanged.

## Validation and performance

Tests to add/update:

- Unit tests for tone search: same-hue color meets `>= 7:1` on `>= 90%` of
  cells after hex rounding; hue stays within tolerance; returned scrim brings
  failing cells to target.
- Fallback tests: midtone uniform background, mixed dark/light cells, and
  low-chroma seed produce `fallback_bw` with the expected reason and correct
  black/white choice.
- Integration `tests/air.rs` assertions:
  - metadata has `text` with valid schema and `contrast.target == 7.0`;
  - emitted `.text.color` actually passes target on the final wallpaper
    pixels on at least 90% of cells (or is the documented fallback);
  - `.text.scrim` applied to final wallpaper pixels reaches target;
  - legible same-hue areas remain pixel-identical; blur only occurs when it
    materially improves the recommended outcome;
  - config defaults/overrides and legacy configs without the new fields.
- Existing `metasize`, `airo`, presets, preview, multi-area, and legacy
  `--entropy-threshold` tests continue to pass.
- Release-mode performance test remains under 500 ms. Tone search adds at most
  99 candidate evaluations per glyph cell per area and no image resizing or
  extra quantization; expected overhead is well under a millisecond per area.

## Documentation updates

- Update `docs/AIRO_DEV.md` with `text` metadata and the new config fields.
- Update `2027-01-01-air-contrast-design.md` metadata/config sections or add a
  pointer noting that this spec extends them.
