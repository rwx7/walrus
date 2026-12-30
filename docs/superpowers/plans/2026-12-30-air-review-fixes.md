# Air Review Fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Clear the six findings from the 2026-12-28 air-wallpaper branch review: two dead functions, a machine-local path in a shared task, a redundant CLI override, a lint nit, and two uncommitted working-tree changes that need separating and committing.

**Architecture:** Pure cleanup. No behavior changes to `air`, `metasize`, or the config schema. Each task deletes or moves code and proves it with the existing test suite plus clippy; the only new test code is relocating region-name validation tests next to the function they cover.

**Tech Stack:** Rust 2024, `image`, Cargo tests, clippy, `runt`.

**Spec:** No design doc. The spec is the branch review, whose findings are restated in each task below. Review verdict: "fix 1, 2, 3 first, then ship."

## Global Constraints

- No new dependencies, no new config keys, no CLI or metadata field changes.
- Commit messages: lowercase imperative, matching existing history (`add air GLCM reuse plan`, `standardize region entropy on GLCM`).
- Verification baseline: `cargo test --features wallpaper` currently passes 412 tests. Clippy has pre-existing warnings on `main` (airo.rs, data.rs, render.rs, analyze.rs); a task is clean when it adds no new warnings.
- Do not touch `docs/superpowers/` plan or spec files.

## Review Focus

- Deleting `build_theme_json` must not affect `gen-material` output; `run_gen_material` builds its own `Theme` and is covered by `test_gen_material_with_custom_colors_*` tests.
- Removing the `main.rs` area copy must keep `--area` working end-to-end; no unit test covers the `main.rs` wiring, so Task 6 adds a binary smoke run that asserts the CLI area name lands in the metadata.
- `runt sync-filters-doc` must produce a byte-identical copy; Task 1 verifies with `diff`.
- The Runtfile edit must stay valid shell; Task 2 verifies with `bash -n`.
- Deleting the metasize wrapper must not drop coverage of invalid region names; Task 4 moves the assertions into `helpers/areas.rs` tests first.

---

### Task 1: Commit the pending working tree as two focused commits

The working tree holds two unrelated changes: the render filter doc expansion (with the `sync-filters-doc` Runt task and NOTES.md note) and the move of the air entropy gate from `run_air` into `composite_area` (with its test). They must land as separate commits.

**Files:**
- Modify (already changed, uncommitted): `doc/filters.md`, `NOTES.md`, `Runtfile`, `src/commands/air.rs`, `src/commands/helpers/areas.rs`

- [ ] **Step 1: Sync the filter doc into the skill reference**

Run: `runt sync-filters-doc`
Then: `diff doc/filters.md .agents/skills/walrus-render/references/filters.md`
Expected: no output (files identical).

- [ ] **Step 2: Commit the filter doc work**

```bash
git add doc/filters.md NOTES.md Runtfile
git commit -m "expand render filter reference and sync to skill"
```

Do not stage `.agents/` or `AGENTS.md`; they are untracked and out of scope.

- [ ] **Step 3: Commit the entropy gate move**

```bash
git add src/commands/air.rs src/commands/helpers/areas.rs
git commit -m "move air entropy gate into composite_area"
```

- [ ] **Step 4: Verify the suite still passes**

Run: `cargo test --features wallpaper`
Expected: all tests pass (412).

---

### Task 2: Fix the machine-local image path in the Runtfile

The committed `air-wallpaper` task hardcodes `/home/bbb/Pictures/grayish-tilles-h7n5nk37268i1.jpeg`. The repo syncs across machines, so the path must be `$HOME`-relative and overridable by argument.

**Files:**
- Modify: `Runtfile` (the `air-wallpaper` task, around line 132)

- [ ] **Step 1: Replace the hardcoded path**

Change:

```bash
local IMAGE="/home/bbb/Pictures/grayish-tilles-h7n5nk37268i1.jpeg"
```

to:

```bash
local IMAGE="${1:-$HOME/Pictures/grayish-tilles-h7n5nk37268i1.jpeg}"
```

Leave the commented-out `#local IMAGE="$HOME/Pictures/..."` line above it as-is.

- [ ] **Step 2: Verify shell syntax and no absolute home paths**

Run: `bash -n Runtfile && ! grep -n '/home/bbb' Runtfile`
Expected: exit 0, no grep output.

- [ ] **Step 3: Commit**

```bash
git add Runtfile
git commit -m "make air-wallpaper task image path portable"
```

---

### Task 3: Delete the dead `build_theme_json`

The old `air.rs` was the only non-test caller. The new `air.rs` dropped it; `run_gen_material` builds its own `Theme` inline. Clippy flags the function as never used.

**Files:**
- Modify: `src/commands/gen_material.rs` (delete the doc comment and function at lines 246-270, and the test `build_theme_json_shape_and_mode` at lines 546-561)

- [ ] **Step 1: Delete the function and its test**

Remove the `/// Build and serialize a Material theme ...` doc comment, the whole `pub fn build_theme_json` body, and the `#[test] fn build_theme_json_shape_and_mode` test. Touch nothing else in the file; `hex_to_argb`, `argb_to_hex`, `scheme_to_palette`, and `output_json` stay because `run_gen_material` uses them.

- [ ] **Step 2: Verify tests and clippy**

Run: `cargo test --features wallpaper && cargo clippy --features wallpaper --all-targets 2>&1 | grep -c "build_theme_json"`
Expected: tests pass; grep count is `0`.

- [ ] **Step 3: Commit**

```bash
git add src/commands/gen_material.rs
git commit -m "remove dead build_theme_json helper"
```

---

### Task 4: Delete the dead metasize name-validation wrapper and move its tests

Validation now lives in `helpers/areas.rs` (`is_valid_region_name`, enforced by `parse_area_spec`). The `metasize.rs` wrapper only serves its own tests. Move the assertions into `helpers/areas.rs`, where the function lives, then delete the wrapper.

**Files:**
- Modify: `src/commands/helpers/areas.rs` (add tests to the existing `mod tests`)
- Modify: `src/commands/metasize.rs` (delete the wrapper at lines 260-263 and the two name tests at lines 279-292)

- [ ] **Step 1: Add the name tests to `helpers/areas.rs`**

Append to the existing `mod tests`:

```rust
#[test]
fn valid_area_names_are_accepted() {
    assert!(is_valid_region_name("top_left"));
    assert!(is_valid_region_name("A1"));
    assert!(is_valid_region_name("a"));
    assert!(!is_valid_region_name("1start"));
    assert!(!is_valid_region_name("bad-name"));
    assert!(!is_valid_region_name("has space"));
    assert!(!is_valid_region_name(""));
}

#[test]
fn invalid_area_names_are_rejected_by_parse() {
    assert!(parse_area_spec("1start=0,0,10%,10%").is_err());
    assert!(parse_area_spec("bad-name=0,0,10%,10%").is_err());
    assert!(parse_area_spec("=0,0,10%,10%").is_err());
}
```

- [ ] **Step 2: Run the new tests**

Run: `cargo test --features wallpaper valid_area_names invalid_area_names`
Expected: both PASS.

- [ ] **Step 3: Delete the wrapper and its tests from `metasize.rs`**

Remove the `/// Validate region name ...` doc comment, the `pub fn is_valid_region_name` wrapper, `test_valid_region_names`, and `test_invalid_region_names`. Keep `test_resolve_rect_from_percentage_spec`.

- [ ] **Step 4: Verify tests and clippy**

Run: `cargo test --features wallpaper && cargo clippy --features wallpaper --all-targets 2>&1 | grep -c "is_valid_region_name"`
Expected: tests pass; grep count is `0`.

- [ ] **Step 5: Commit**

```bash
git add src/commands/helpers/areas.rs src/commands/metasize.rs
git commit -m "drop dead metasize region-name wrapper"
```

---

### Task 5: Remove the redundant area override and collapse the parent-dir check

`main.rs` copies `args.area` into the config before `resolve()`, and `run_air` independently prefers `args.area` over `resolved.areas`. The `run_air` check is the one tests exercise (`tests/air.rs` calls `run_air` directly), so keep it and delete the `main.rs` copy. Separately, clippy flags the nested `if` around `create_dir_all` in `air.rs`.

**Files:**
- Modify: `src/main.rs` (delete the `if !args.area.is_empty() { air.areas = args.area.clone(); }` block in the `Commands::Air` arm, around lines 171-173)
- Modify: `src/commands/air.rs` (lines 201-207)

- [ ] **Step 1: Delete the `main.rs` area copy**

Remove exactly this block from the `Commands::Air` arm:

```rust
if !args.area.is_empty() {
    air.areas = args.area.clone();
}
```

`run_air` already resolves areas as `args.area` when non-empty, else `resolved.areas`. Do not touch the `size` or `output` copies; those have no equivalent in `run_air`.

- [ ] **Step 2: Collapse the parent-dir check in `air.rs`**

Replace:

```rust
if let Some(parent) = output_path.parent() {
    if !parent.as_os_str().is_empty() {
        std::fs::create_dir_all(parent).with_context(|| {
            format!("Failed to create output directory: {}", parent.display())
        })?;
    }
}
```

with:

```rust
if let Some(parent) = output_path.parent().filter(|p| !p.as_os_str().is_empty()) {
    std::fs::create_dir_all(parent).with_context(|| {
        format!("Failed to create output directory: {}", parent.display())
    })?;
}
```

- [ ] **Step 3: Verify tests and clippy**

Run: `cargo test --features wallpaper && cargo clippy --features wallpaper --all-targets 2>&1 | grep -c "air.rs"`
Expected: tests pass; the only `air.rs` clippy hits are pre-existing ones, and the "can be collapsed" warning is gone.

- [ ] **Step 4: Commit**

```bash
git add src/main.rs src/commands/air.rs
git commit -m "remove redundant area override in air wiring"
```

---

### Task 6: Full verification and CLI smoke run

No unit test covers the `main.rs` → `run_air` wiring, so prove `--area` still reaches the metadata after Task 5.

**Files:** none (verification only)

- [ ] **Step 1: Full test suite**

Run: `cargo test --features wallpaper`
Expected: all tests pass (412 plus the two new name tests from Task 4).

- [ ] **Step 2: Clippy baseline**

Run: `cargo clippy --features wallpaper --all-targets 2>&1 | grep -E "never used|can be collapsed"`
Expected: no hits for `build_theme_json`, `is_valid_region_name`, or `air.rs`.

- [ ] **Step 3: Binary smoke run with `--area`**

```bash
cargo run --features wallpaper -- air /tmp/walrus-smoke.png --size 64x64 \
  --output /tmp/walrus-smoke-out/wallpaper.png \
  --area cli_area=0,0,100%,50% --entropy-threshold 0 --blur-radius 2
```

Generate `/tmp/walrus-smoke.png` first if missing (e.g. `magick -size 64x64 gradient:red-blue /tmp/walrus-smoke.png`).

Then: `grep -q '"cli_area"' /tmp/walrus-smoke-out/wallpaper.json`
Expected: exit 0 — the CLI area name lands in the metadata, proving the `main.rs` wiring still works without the deleted copy.

- [ ] **Step 4: Confirm the branch is clean**

Run: `git status --short && git log --oneline main..HEAD | head`
Expected: working tree clean (except untracked `.agents/` and `AGENTS.md`, which stay untracked); the new commits sit on top of the review branch.
