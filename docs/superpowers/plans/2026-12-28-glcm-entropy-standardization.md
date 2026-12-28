# GLCM Entropy Standardization Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove Shannon entropy and make every `analyze_region` caller use GLCM entropy for wallpaper busyness.

**Architecture:** Generalize the existing GLCM functions so the generic `analyze_region` API can call them directly. Replace the Shannon calculation in shared analysis and delete the old histogram function. Keep the existing full GLCM statistics path for `air` metadata.

**Tech Stack:** Rust 2024, `image`, existing GLCM implementation, Cargo tests.

**Spec:** `docs/superpowers/specs/2026-12-28-glcm-entropy-standardization-design.md`

## Global Constraints

- Use Rust 2024 and the existing `image` crate. Add no dependencies.
- Preserve the public `analyze_region` generic signature by generalizing the existing GLCM functions to accept `GenericImageView<Pixel = Rgba<u8>>`.
- Entropy values in metadata outside `air` will intentionally change because GLCM and Shannon measure different properties. Existing threshold values remain unchanged unless verification shows a required adjustment.
- Do not change the GLCM formula, 16 luminance levels, distance 1, horizontal and vertical averaging, or 0–100 normalization.
- Do not change CLI arguments, configuration keys, or metadata field names.

## Review Focus

- Checkerboard and vertical stripes have equal Shannon values but different GLCM values; the new shared-analysis test must distinguish them.
- Uniform and tiny images must retain zero GLCM entropy; use the existing `glcm_uniform_and_tiny_images` test.
- `metasize` threshold and scrim behavior must be checked by the existing `tests/metasize.rs` tests.
- `air` must retain full GLCM metadata and preset behavior; use the existing `tests/air.rs` tests.
- Every caller must compile with the generalized GLCM interface; run the full feature suite.

---

### Task 1: Standardize shared region entropy on GLCM

**Files:**
- Modify: `src/commands/helpers/analyze.rs`
- Modify: `src/commands/helpers/glcm.rs`
- Modify: `src/commands/avg_color.rs`
- Test: `src/commands/helpers/analyze.rs`

**Interfaces:**
- Consumes: existing `analyze_region`, `RegionAnalysis`, and `calculate_glcm`.
- Produces: generic `direction_stats<I>` and `calculate_glcm<I>` over `GenericImageView<Pixel = Rgba<u8>>`; `analyze_region<I>` keeps its current signature but returns GLCM entropy. `calculate_entropy_from_image` is removed.

- [ ] **Step 1: Write the failing test**

Add a `#[cfg(test)] mod tests` module to `src/commands/helpers/analyze.rs` with `analyze_region_uses_glcm_entropy`. Use the same 8×8 black-and-white checkerboard and vertical stripe fixtures as `glcm_distinguishes_spatial_texture`. Call `analyze_region(&stripes, 4)` and assert its `entropy` equals `calculate_glcm(&stripes).entropy`. Also assert that the stripe GLCM entropy is greater than the checkerboard GLCM entropy.

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test --lib --features wallpaper analyze_region_uses_glcm_entropy`
Expected: FAIL on the entropy assertion because the current shared analysis still returns Shannon entropy. It must not fail to compile.

- [ ] **Step 3: Implement the shared GLCM migration**

In `src/commands/helpers/glcm.rs`, make `direction_stats` and `calculate_glcm` generic over `GenericImageView<Pixel = Rgba<u8>>` without changing their calculations. In `src/commands/helpers/analyze.rs`, import `super::glcm::calculate_glcm` and replace the Shannon call with `let entropy = calculate_glcm(img).entropy;`. In `src/commands/avg_color.rs`, delete `calculate_entropy_from_image` and its histogram implementation. Leave `analyze_area_impl` and its full GLCM metadata override unchanged.

- [ ] **Step 4: Run the focused tests to verify they pass**

Run: `cargo test --lib --features wallpaper analyze_region_uses_glcm_entropy`
Expected: PASS.
Run: `cargo test --lib --features wallpaper glcm`
Expected: PASS, including uniform, tiny, known-value, and spatial-texture tests.

- [ ] **Step 5: Run full verification**

Run: `cargo test --features walrus-full`
Expected: PASS. This covers `tests/metasize.rs` and `tests/air.rs` and compiles every caller.
Run: `cargo fmt --check`
Expected: PASS.
Run: `rg -n 'calculate_entropy_from_image|Rec\. 709|histogram\[l as usize\]' src`
Expected: no matches for the removed Shannon implementation.

- [ ] **Step 6: Commit**

```bash
git add -- src/commands/helpers/analyze.rs src/commands/helpers/glcm.rs src/commands/avg_color.rs
git commit -m "standardize region entropy on GLCM" -- src/commands/helpers/analyze.rs src/commands/helpers/glcm.rs src/commands/avg_color.rs
```
