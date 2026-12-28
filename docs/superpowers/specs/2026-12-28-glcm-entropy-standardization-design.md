# Design: standardize region entropy on GLCM

## Intent

Replace Shannon histogram entropy with GLCM entropy everywhere region analysis is used. The entropy value is intended to describe how busy a wallpaper area is when text will be superimposed on it.

## Goals

- Remove the Shannon implementation in `src/commands/avg_color.rs`.
- Make `analyze_region` use GLCM entropy for `air`, `metasize`, `avg_color`, and `quantize`.
- Preserve quantization and scrim recommendation behavior.
- Add regression coverage proving that shared region analysis uses GLCM entropy.

## Non-goals

- Do not change the GLCM formula, 16 luminance levels, distance 1, horizontal and vertical averaging, or 0–100 normalization.
- Do not change CLI arguments, configuration keys, or metadata field names.
- Do not optimize unrelated code or retune thresholds without evidence.

## Constraints

- Use Rust 2024 and the existing `image` crate. Add no dependencies.
- Preserve the public `analyze_region` generic signature by generalizing the existing GLCM functions to accept `GenericImageView<Pixel = Rgba<u8>>`.
- Entropy values in metadata outside `air` will intentionally change because GLCM and Shannon measure different properties. Existing threshold values remain unchanged unless verification shows a required adjustment.

## Approaches

1. Shared GLCM migration (chosen): generalize `calculate_glcm` and `direction_stats`, use `calculate_glcm(img).entropy` in `analyze_region`, and delete the Shannon function. This standardizes every caller but changes entropy metadata and scrim decisions outside `air`.
2. Wallpaper-only migration: use GLCM only in `air` and `metasize`, leaving `avg_color` and `quantize` on Shannon. This preserves other metadata but does not remove Shannon or standardize all region analysis.
3. Keep Shannon as secondary metadata: retain the histogram calculation alongside GLCM. This preserves more information but does not satisfy the request to remove Shannon.

## Implementation notes

- In `src/commands/helpers/glcm.rs`, make `direction_stats` and `calculate_glcm` generic over `GenericImageView<Pixel = Rgba<u8>>`.
- In `src/commands/helpers/analyze.rs`, replace the Shannon call with `calculate_glcm(img).entropy`.
- In `src/commands/avg_color.rs`, delete `calculate_entropy_from_image` and its histogram code.
- Keep the existing GLCM override in `analyze_area_impl` so `air` still receives full GLCM statistics for metadata. The shared analysis will no longer calculate Shannon first.
- Add a test using checkerboard and stripe images whose Shannon values are equal but whose GLCM values differ. Assert that `analyze_region` returns the GLCM value.

## Left to the implementation plan

- Exact test placement and test commands.
- Any threshold adjustment required by the full test suite; no unrelated refactoring.
