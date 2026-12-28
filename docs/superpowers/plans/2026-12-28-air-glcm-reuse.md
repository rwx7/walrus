# Air GLCM Reuse Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Compute GLCM once for each `air` area while preserving the public analysis API and shared quantization and scrim logic.

**Architecture:** Add a crate-private helper that accepts precomputed entropy. The existing `analyze_region` computes GLCM and delegates to that helper; `analyze_area_impl` computes GLCM once and supplies its entropy when full statistics are requested.

**Tech Stack:** Rust 2024, `image`, existing GLCM implementation, Cargo tests.

**Spec:** `docs/superpowers/specs/2026-12-28-air-glcm-reuse-design.md`

## Global Constraints

- Use Rust 2024 and the existing `image` crate. Add no dependencies or cache.
- Preserve the generic public `analyze_region` signature.
- Preserve full GLCM statistics for `air` and GLCM entropy for every `analyze_region` caller.
- Do not change CLI arguments, configuration keys, metadata field names, thresholds, or the GLCM formula.

## Review Focus

- `air` must reuse the supplied entropy and retain full GLCM statistics; covered by the helper test and existing `tests/air.rs` tests.
- Non-GLCM callers must still compute GLCM entropy; covered by `analyze_region_uses_glcm_entropy`.
- Uniform and tiny images must retain zero GLCM entropy; covered by `glcm_uniform_and_tiny_images`.
- Quantization and scrim behavior must remain unchanged; covered by existing `tests/metasize.rs` and `tests/air.rs` tests.
- Every caller must compile with the crate-private helper; covered by the full feature suite.

---

### Task 1: Reuse GLCM entropy in area analysis

**Files:**
- Modify: `src/commands/helpers/analyze.rs`
- Modify: `src/commands/helpers/areas.rs`
- Test: `src/commands/helpers/analyze.rs`

**Interfaces:**
- Consumes: existing `analyze_region`, `calculate_glcm`, and `RegionAnalysis`.
- Produces: `pub(crate) fn analyze_region_with_entropy<I>(img: &I, num_colors: usize, entropy: f32) -> Result<RegionAnalysis>` with `I: GenericImageView<Pixel = image::Rgba<u8>>`; the public `analyze_region` signature remains unchanged.

- [ ] **Step 1: Write the failing test**

Add `analyze_region_with_entropy_uses_supplied_entropy` to the existing test module in `src/commands/helpers/analyze.rs`, importing the helper with `use super::analyze_region_with_entropy;`:

```rust
#[test]
fn analyze_region_with_entropy_uses_supplied_entropy() {
    let img = RgbaImage::from_pixel(2, 2, Rgba([100, 100, 100, 255]));
    let analysis = analyze_region_with_entropy(&img, 4, 123.0).unwrap();
    assert_eq!(analysis.entropy, 123.0);
}
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test --lib --features wallpaper analyze_region_with_entropy_uses_supplied_entropy`
Expected: FAIL because `analyze_region_with_entropy` does not exist yet.

- [ ] **Step 3: Implement the private helper and refactor `analyze_region`**

In `src/commands/helpers/analyze.rs`, add the interface above. Move the existing quantization and scrim code into the helper and return `RegionAnalysis` with the supplied `entropy`. Make `analyze_region` compute `calculate_glcm(img).entropy` and delegate to the helper.

- [ ] **Step 4: Reuse GLCM in `analyze_area_impl`**

In `src/commands/helpers/areas.rs`, compute `glcm` once before analysis when `use_glcm` is true. Call `analyze_region_with_entropy` with `stats.entropy` for that case, and call the existing `analyze_region` otherwise. Store the computed stats in `AreaAnalysis.glcm`; remove the second `calculate_glcm` call and the redundant entropy overwrite.

- [ ] **Step 5: Run focused tests**

Run: `cargo test --lib --features wallpaper analyze_region_with_entropy_uses_supplied_entropy`
Expected: PASS.
Run: `cargo test --lib --features wallpaper glcm`
Expected: PASS.
Run: `cargo test --test air --features wallpaper`
Expected: PASS.

- [ ] **Step 6: Run full verification**

Run: `cargo test --features walrus-full`
Expected: PASS.
Run: `cargo fmt --check`
Expected: PASS.
Run: `rg -n -i 'shannon|calculate_entropy_from_image|histogram\[l as usize\]' src`
Expected: no matches.

- [ ] **Step 7: Commit**

```bash
git add -- src/commands/helpers/analyze.rs src/commands/helpers/areas.rs
git commit -m "reuse GLCM stats in air analysis" -- src/commands/helpers/analyze.rs src/commands/helpers/areas.rs
```
