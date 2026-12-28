# Air GLCM reuse design

## Intent

Avoid computing GLCM twice for each `air` area while keeping the shared analysis logic DRY and preserving the public `analyze_region` API.

## Goals

- Compute GLCM once in `analyze_area_impl` when `use_glcm` is true.
- Reuse that result for both the area's entropy and its full `GlcmStats` metadata.
- Keep quantization and scrim calculation in one shared implementation.
- Leave other callers and existing entropy behavior unchanged.

## Non-goals

- Do not change CLI arguments, configuration keys, metadata field names, thresholds, or the GLCM formula.
- Do not add dependencies or a cache.

## Constraints

- Rust 2024 and the existing `image` crate.
- Preserve the generic public `analyze_region` signature.
- Preserve full GLCM statistics for `air` and GLCM entropy for every `analyze_region` caller.

## Approaches

- **Private entropy helper (chosen):** add an internal helper that accepts precomputed entropy. `analyze_region` computes GLCM and delegates to it; `analyze_area_impl` computes GLCM once and delegates with that entropy. This is the smallest change that avoids duplicate work without changing the public API.
- **Return GLCM stats:** add GLCM statistics to `RegionAnalysis` and reuse them in the area path. This also avoids duplicate work but changes a shared result type and more callers.
- **Area-specific analysis:** bypass shared analysis for `air`. This duplicates quantization and scrim logic and is rejected.

## Implementation and verification

Add the private helper in `src/commands/helpers/analyze.rs`, update `src/commands/helpers/areas.rs`, and add or update focused tests. Verify the existing GLCM and `air` tests, the full feature suite, formatting, and that no Shannon implementation remains.
