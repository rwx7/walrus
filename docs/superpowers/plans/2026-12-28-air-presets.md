# Air Presets Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add user-configurable `low`, `medium`, and `high` presets to `air`, with explicit selection and entropy-based automatic selection.

**Architecture:** Extend `UserAirConfig` and `ResolvedAirConfig` with a `BTreeMap<String, AirPreset>` and `default_preset`. Resolve the preset separately for each area in `run_air`, then apply legacy config values and CLI overrides in that order.

**Tech Stack:** Rust 2024, clap, serde, the `config` crate, `BTreeMap`, and the existing image integration tests.

**Spec:** `docs/superpowers/specs/2026-12-28-air-presets-design.md`

## File Structure

- Modify `src/config.rs`: preset types, defaults, validation, and selection methods.
- Modify `src/assets/walrus.jsonc`: embedded `default_preset` and `presets`; remove embedded legacy scalar air fields so fresh defaults use presets.
- Modify `src/assets/walrus_config.rs`: update embedded-config assertions for the preset map and optional legacy fields.
- Modify `src/commands/metasize.rs`: use the existing entropy and feather defaults when the optional legacy air fields are absent; behavior stays unchanged.
- Modify `src/commands/air.rs`: add `--preset` and resolve options per area.
- Modify `tests/air.rs`: CLI and wallpaper/metadata coverage.
- No `src/main.rs` change is needed; it already clones `AirArgs` and passes it to `run_air`.

## Global Constraints

- Use JSONC, not TOML, and do not rewrite user settings at runtime.
- Add no dependencies and do not change other command behavior. `metasize` only receives the approved compatibility fallback.
- Preserve old top-level air fields as optional legacy overrides.
- Do not stage or modify the existing `Runtfile` change.

## Review Focus

- Unknown preset names must return an error; covered by Task 2.
- Duplicate entropy thresholds must be rejected; covered by Task 1.
- Exact-threshold and below-all-threshold selection must be deterministic; covered by Task 1.
- CLI values must override preset values; covered by Task 2.
- Fresh defaults must use `low` with zero blur and feather; covered by Tasks 1 and 2.
- Legacy fields must override when present; covered by Task 3.
- `metasize` must retain entropy threshold 40 and feather width 12 when legacy fields are absent; covered by Task 1 and the full suite.

---

### Task 1: Preset config model and selection

**Files:**
- Modify: `src/config.rs`
- Modify: `src/assets/walrus.jsonc`
- Modify: `src/assets/walrus_config.rs`
- Modify: `src/commands/metasize.rs`

**Interfaces:**
- Consumes: existing `UserAirConfig`, `ResolvedAirConfig`, and `UserAirConfig::resolve()`.
- Produces:
  - `AirPreset { blur_radius: u32, feather_width: u32, entropy_threshold: f32 }`.
  - `default_air_presets() -> BTreeMap<String, AirPreset>` with `low` = 0/0/0.0, `medium` = 12/12/40.0, and `high` = 24/24/80.0.
  - `default_preset: String` defaulting to `"low"` and `presets: BTreeMap<String, AirPreset>` on both config structs.
  - Legacy `blur_radius`, `feather_width`, and `entropy_threshold` fields become `Option<u32>`, `Option<u32>`, and `Option<f32>` respectively.
  - `ResolvedAirConfig::preset_by_name(&self, name: &str) -> Result<(&str, &AirPreset)>`.
  - `ResolvedAirConfig::preset_for_entropy(&self, entropy: f32) -> Result<(&str, &AirPreset)>`.

- [ ] **Step 1: Write failing config tests**

  Add `air_preset_defaults_and_selection` and `air_preset_rejects_duplicate_thresholds` to the inline tests in `src/config.rs`. The first test deserializes a config with `size: "8x8"` and asserts:

  ```rust
  assert_eq!(resolved.preset_for_entropy(39.0).unwrap().0, "low");
  assert_eq!(resolved.preset_for_entropy(40.0).unwrap().0, "medium");
  assert_eq!(resolved.preset_for_entropy(79.0).unwrap().0, "medium");
  assert_eq!(resolved.preset_for_entropy(80.0).unwrap().0, "high");
  assert_eq!(resolved.preset_for_entropy(-1.0).unwrap().0, "low");
  ```

  Also assert that a custom preset with threshold 60 is selected at entropy 60 and that overriding `medium` changes its blur value. Add `air_user_presets_merge` to load a temporary JSONC override with `size: "8x8"` through `load_config` and verify that a user can override `medium` and add `custom`. The second test asserts that two presets with the same threshold make `resolve()` return an error.

- [ ] **Step 2: Run the tests to verify they fail**

  Run: `cargo test --lib --features wallpaper air_preset`
  Expected: FAIL because the preset fields and methods do not exist.

- [ ] **Step 3: Implement the config model and selection**

  Add the types and fields above. Update `src/assets/walrus.jsonc` with the three predefined presets and `default_preset`. Update the existing assertions in `src/config.rs` and `src/assets/walrus_config.rs` for optional legacy fields and the preset map. In `src/commands/metasize.rs`, use `config.air.entropy_threshold.unwrap_or(40.0)` and `config.air.feather_width.unwrap_or(12)` so its behavior stays unchanged. Validate that `default_preset` exists and thresholds are unique. Implement `preset_for_entropy` by choosing the greatest threshold less than or equal to the supplied entropy, falling back to `default_preset` when none qualifies. Use `f32::total_cmp` for ordering.

- [ ] **Step 4: Run the tests to verify they pass**

  Run: `cargo test --lib --features wallpaper air_preset`
  Expected: PASS.

- [ ] **Step 5: Commit**

  ```bash
  git add -- src/config.rs src/assets/walrus.jsonc src/assets/walrus_config.rs src/commands/metasize.rs
  git commit -m "add air preset config" -- src/config.rs src/assets/walrus.jsonc src/assets/walrus_config.rs src/commands/metasize.rs
  ```

### Task 2: CLI and per-area preset application

**Files:**
- Modify: `src/commands/air.rs`
- Test: `tests/air.rs`

**Interfaces:**
- Consumes: `ResolvedAirConfig::preset_by_name()` and `ResolvedAirConfig::preset_for_entropy()` from Task 1.
- Produces: `AirArgs.preset: Option<String>` with `#[arg(long)]`.
- `run_air` uses the explicit preset when `args.preset` is present and `preset_for_entropy(area.analysis.entropy)` otherwise.
- Final option precedence is CLI argument, then legacy resolved config value, then selected preset value.
- Metadata includes the selected `preset` name and the final blur, feather, and entropy threshold values.

- [ ] **Step 1: Write failing integration tests**

  Add tests for:
  - For new preset tests, set all legacy fields to `None` unless the test is specifically checking legacy overrides.
  - Parsing `--preset high` into `AirArgs.preset`.
  - Explicit `high` producing metadata `preset: "high"`, blur 24, feather 24, and entropy threshold 80 when no overrides are present.
  - Automatic selection recording the name returned by `preset_for_entropy` for the analyzed area.
  - Fresh default `low` producing zero blur and feather and preserving a low-entropy source image.
  - CLI `--blur-radius 1 --feather-width 2 --entropy-threshold 40` overriding an explicit `high` preset.
  - An unknown preset returning an error from `run_air`.

- [ ] **Step 2: Run the tests to verify they fail**

  Run: `cargo test --test air --features wallpaper`
  Expected: FAIL because `AirArgs.preset` and preset metadata are not implemented.

- [ ] **Step 3: Implement per-area preset resolution**

  Add `AirArgs.preset`. Move `AreaOptions` construction inside the area loop so each area can use its own selected preset. Apply the precedence rule above and add the `preset` metadata field. Update the `tests/air.rs::args` helper with `preset: None`, and update the `resolved` helper and existing assignments for the new `Option` legacy fields; retain `entropy_threshold: Some(40.0)` in that helper so existing low-entropy tests keep their old gate. Do not change shared area-processing code.

- [ ] **Step 4: Run the tests to verify they pass**

  Run: `cargo test --test air --features wallpaper`
  Expected: PASS.

- [ ] **Step 5: Commit**

  ```bash
  git add -- src/commands/air.rs tests/air.rs
  git commit -m "apply air presets per area" -- src/commands/air.rs tests/air.rs
  ```

### Task 3: Legacy compatibility and full verification

**Files:**
- Modify: `src/config.rs` if the compatibility test exposes a gap.
- Test: `tests/air.rs`

**Interfaces:**
- Consumes: the optional legacy fields and preset map from Task 1.
- Produces: proof that old top-level JSONC values override the selected preset while fresh defaults use the preset map.

- [ ] **Step 1: Write the legacy compatibility test**

  Add a test with `size: "8x8"` and old top-level values `blur_radius: 7`, `feather_width: 9`, and `entropy_threshold: 40`. Assert that `resolve()` preserves them as `Some(7)`, `Some(9)`, and `Some(40)`, and that `run_air` uses them ahead of the selected preset values.

- [ ] **Step 2: Run the air tests**

  Run: `cargo test --test air --features wallpaper`
  Expected: PASS. If the compatibility test fails, adjust only the legacy-field resolution in `src/config.rs` or `src/commands/air.rs`.

- [ ] **Step 3: Run the full feature suite**

  Run: `cargo test --features walrus-full`
  Expected: PASS.

- [ ] **Step 4: Check formatting**

  Run: `cargo fmt --check`
  Expected: PASS.

- [ ] **Step 5: Commit compatibility changes, if any**

  If Step 2 changed code, run:

  ```bash
  git add -- src/config.rs src/commands/air.rs tests/air.rs
  git commit -m "verify air preset compatibility" -- src/config.rs src/commands/air.rs tests/air.rs
  ```

  If no code changed, leave the working tree unchanged.
