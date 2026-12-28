# Design: GLCM texture analysis for `air`

## Intent

Make `air` preserve as much of the source wallpaper as possible. Low-texture areas should remain unchanged. High-texture areas should receive a smooth blur and a wider feather instead of a heavy automatic scrim.

## Goals

- Replace `air` area entropy with GLCM entropy while leaving `metasize` and `airo` behavior unchanged.
- Add `air` CLI knobs for `--entropy-threshold`, `--blur-radius`, and `--feather-width`.
- Use 16 luminance levels, distance 1, and horizontal plus vertical GLCM offsets.
- Normalize GLCM entropy to the existing 0–100 scale.
- Preserve low-entropy areas exactly; apply blur and feather only at or above the threshold.
- Keep scrim polarity and alpha as metadata recommendations for `air`; do not apply an automatic scrim in `air`.
- Expose GLCM entropy, contrast, homogeneity, dissimilarity, and correlation in `air` metadata.
- Update `air-wallpaper` in `Runtfile` to use a wider feather and the new knobs.
- Add optional `--add-text` preview drawing for visual inspection. Draw each area name as alternating `x` and 1px-outline circle glyphs, centered in the area, using black or white chosen for contrast. Use direct pixel drawing and no font package.

## Non-goals

- Do not change `metasize` entropy or scrim behavior.
- Do not modify `src/commands/airo.rs`.
- Do not add dependencies.
- Do not claim that GLCM texture statistics guarantee WCAG text legibility.
- Do not emit the old `air-bar.png`, `air-lockscreen.png`, or `air-theme.json` outputs.
- Do not add a font dependency for the preview; use built-in pixel glyphs.

## Approaches

1. Add an `air`-only GLCM analysis path and CLI overrides. This is selected because it changes the requested command without affecting other commands.
2. Replace entropy globally in `analyze_region`. This was rejected because it would change `metasize` and other callers.
3. Use WCAG contrast as the only texture decision. This was rejected for this change because it requires a known foreground color and does not measure visual complexity.

## Processing

1. Resize the source once with the existing `Mode::Fill` behavior.
2. Parse and clamp each area as before.
3. Analyze the original crop for palette and scrim recommendations.
4. Compute GLCM statistics from 16 quantized luminance levels at distance 1 in horizontal and vertical directions. Average the two directional results when both exist.
5. Replace the area's entropy used by `air` with normalized GLCM entropy.
6. If entropy is below the configured threshold, skip compositing for that area and preserve the source pixels.
7. If entropy is at or above the threshold, apply the configured blur and feather. Do not apply an automatic scrim in `air`.
8. Composite areas in configuration order.
9. If `--add-text` is set, draw each area name as alternating `x` and 1px-outline circle glyphs, centered in its rectangle. Choose black or white by comparing contrast with the area's mean luminance, and clip drawing to the image.
10. Write the wallpaper and metadata.

## CLI and metadata

`air` accepts optional `--entropy-threshold`, `--blur-radius`, and `--feather-width` values. Values not supplied use the existing configuration defaults.

Metadata retains the existing fields and adds a `glcm` object with `entropy`, `contrast`, `homogeneity`, `dissimilarity`, and `correlation`. The existing `scrim` object remains a recommendation; `scrim_applied` is false for `air`.

## Testing

Use synthetic images for uniform, smooth-gradient, checkerboard, vertical-stripe, random-noise, and tiny inputs. Test known GLCM values, low-entropy preservation, high-entropy blur, CLI overrides, metadata, preview glyph placement and color, and tiny-image safety. Run the wallpaper and full feature suites after implementation.
