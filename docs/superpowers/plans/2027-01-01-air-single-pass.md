# Air Single-Pass Blur Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rewrite `run_air` so blur is kept only when the blurred crop meets the target contrast; remove the final-wallpaper re-evaluation pass; build sidecar metadata from the single raw-or-blurred crop report.

**Architecture:** Single-pass per-area flow in `src/commands/air.rs`: evaluate raw contrast → if not legible, blur once → evaluate blurred → keep blur only if it passes target; otherwise discard blur and keep original pixels. Metadata is built from that single report. No second contrast pass over final wallpaper pixels.

**Tech Stack:** Rust 2024, `image`, `minijinja`, `serde_json`, Cargo tests, `runt`.

**Spec:** `docs/superpowers/specs/2027-01-01-air-single-pass-design.md` — the plan argues from the spec; the spec travels with it. Executors read both.

## Global Constraints

- Feature-gated behind `--features wallpaper` (no change to gating).
- No new dependencies, no new config keys, no CLI flag changes.
- `blur_reason` values: `already_legible`, `manual_disabled`, `no_candidate`, `met_target`, `blur_insufficient`.
- `scrim_applied` stays `false`; scrim remains advisory metadata.
- Commit messages: lowercase imperative, matching existing history.
- Verification baseline: `cargo test --features wallpaper` passes before changes; must pass after.
- Do not touch `docs/superpowers/` plan or spec files.

## Review Focus

- Blur discarded when it fails target: area stays pixel-identical to source, `blur_applied: false`, `blur_reason: "blur_insufficient"`.
- Blur kept when it meets target: `blur_applied: true`, `blur_reason: "met_target"`.
- Metadata built from single pass; no final-wallpaper re-evaluation fields asserted.
- Legacy `--entropy-threshold` remains a hidden no-op.
- Existing `metasize`, `airo`, presets, preview, multi-area tests continue to pass.

---

## File Structure

| File | Action | Responsibility |
|------|--------|----------------|
| `src/commands/air.rs` | Modify | Rewrite per-area loop: single-pass blur decision, remove final-wallpaper re-eval, build metadata from single report |
| `tests/air.rs` | Modify | Update `blur_reason` expectations (`texture_improved` → `met_target`, `no_material_improvement` → `blur_insufficient`), add blur-discarded test, remove final-pass assertions |
| `src/commands/helpers/contrast.rs` | No change | `evaluate_contrast_with_options`, `recommend_text`, `required_scrim_alpha` unchanged; call sites in `air.rs` simplified |

---

### Task 1: Rewrite the per-area blur decision loop in `air.rs`

**Files:**
- Modify: `src/commands/air.rs`

**Interfaces:**
- Consumes: `evaluate_contrast_with_options(&img, &options)`, `scale_blur_img_rect_radius(&source, rect, radius, 1.5)`, `auto_blur_radius`, `auto_feather_width`, `apply_noise_if_configured`, `composite_rect`
- Produces: none (modifies `run_air` body in place)

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn air_blur_discarded_when_it_fails_target_contrast() {
    // A stripe pattern that blur cannot fix: mid-gray stripes where neither
    // black nor white text reaches 7:1 even after blur.
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = stripe_pattern();
    source.save(&input).unwrap();
    let config = resolved(&output, (128, 32), vec!["top=0,0,100%,100%".to_string()]);

    run_air(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    // Blur discarded → pixels identical to source.
    assert_eq!(wallpaper, source);
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["top"];
    assert!(!area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_reason"].as_str().unwrap(), "blur_insufficient");
    assert_eq!(area["blur_radius"].as_u64().unwrap(), 0);
}
```

Run: `cargo test --features wallpaper air_blur_discarded_when_it_fails_target_contrast`
Expected: FAIL — `blur_reason` is currently `no_material_improvement` or `texture_improved`, not `blur_insufficient`; or pixels change.

- [ ] **Step 2: Rewrite the blur decision in `run_air`**

Replace the `blur_materially_improves(&before_report, &after_report)` branch with a direct target check:

```rust
if after_report.text.pass_rate + CONTRAST_EPSILON >= required_pass_rate {
    processed_crop = Some(blurred);
    blur_applied = true;
    effective_blur_radius = radius;
    blur_reason = "met_target";
} else {
    blur_reason = "blur_insufficient";
    // processed_crop stays None → original pixels used below
}
```

When `blur_applied` is false, the original `source` pixels remain in `wallpaper` (no composite). The `processed_crop` variable is only used when `blur_applied` is true.

- [ ] **Step 3: Run test to verify it passes**

Run: `cargo test --features wallpaper air_blur_discarded_when_it_fails_target_contrast`
Expected: PASS

- [ ] **Step 4: Commit**

```bash
git add src/commands/air.rs tests/air.rs
git commit -m "keep air blur only when it meets target contrast"
```

---

### Task 2: Remove the final-wallpaper re-evaluation pass and build metadata from the single report

**Files:**
- Modify: `src/commands/air.rs`

**Interfaces:**
- Consumes: the single `ContrastReport` from the raw-or-blurred crop (already in scope as `before_report` or `after_report`)
- Produces: `area_metadata` map built from that single report

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn air_metadata_built_from_single_pass_not_final_wallpaper() {
    // A legible sky gradient: no blur, pixels untouched, metadata from raw crop.
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.png");
    let output = tmp.path().join("wallpaper.png");
    let source = sky_gradient();
    source.save(&input).unwrap();
    let config = resolved(&output, (128, 32), vec!["sky=0,0,100%,100%".to_string()]);

    run_air(args(&input), &config).unwrap();

    let wallpaper = image::open(&output).unwrap().to_rgba8();
    assert_eq!(wallpaper, source);
    let metadata = read_metadata(&output);
    let area = &metadata["areas"]["sky"];
    assert!(!area["blur_applied"].as_bool().unwrap());
    assert_eq!(area["blur_reason"].as_str().unwrap(), "already_legible");
    // pass_rate comes from the raw crop, not a re-crop of final pixels
    assert!(area["contrast"]["light_text"]["pass_rate"].as_f64().unwrap() >= 0.9);
}
```

Run: `cargo test --features wallpaper air_metadata_built_from_single_pass_not_final_wallpaper`
Expected: FAIL — current code re-crops from final wallpaper and may report different values.

- [ ] **Step 2: Remove the second metadata pass**

Delete the block in `run_air` that re-crops from `wallpaper` and calls `evaluate_contrast_with_options` again. Build `area_metadata` directly from the single report already computed during the blur decision (reuse `before_report` for the no-blur path, `after_report` for the blur path).

The metadata fields (`text`, `contrast`, `scrim`, `quantize`, `blur_applied`, `blur_radius`, `blur_reason`, `feather_width`, `preset`) are all populated from that single report.

- [ ] **Step 3: Run test to verify it passes**

Run: `cargo test --features wallpaper air_metadata_built_from_single_pass_not_final_wallpaper`
Expected: PASS

- [ ] **Step 4: Commit**

```bash
git add src/commands/air.rs
git commit -m "build air metadata from single contrast pass"
```

---

### Task 3: Update remaining `tests/air.rs` assertions for new `blur_reason` values

**Files:**
- Modify: `tests/air.rs`

**Interfaces:**
- Consumes: the updated `run_air` from Task 1 and Task 2
- Produces: none

- [ ] **Step 1: Update `blur_reason` assertions across tests**

Change these expectations in existing tests:
- `texture_improved` → `met_target`
- `no_material_improvement` → `blur_insufficient`

Specifically:
- `air_textured_pattern_blurs_when_it_improves_contrast`: `blur_reason` becomes `met_target`
- `air_uniform_midtone_uses_metadata_without_blur`: `blur_reason` becomes `blur_insufficient`

- [ ] **Step 2: Run the full test suite**

Run: `cargo test --features wallpaper`
Expected: all tests pass

- [ ] **Step 3: Commit**

```bash
git add tests/air.rs
git commit -m "update air test blur_reason expectations for single-pass"
```

---

### Task 4: Verify full suite, clippy, and finalize

**Files:**
- Modify: none (verification only)

**Interfaces:**
- Consumes: none
- Produces: none

- [ ] **Step 1: Run the full test suite**

Run: `cargo test --features wallpaper`
Expected: all tests pass, no regressions

- [ ] **Step 2: Run clippy**

Run: `cargo clippy --features wallpaper`
Expected: no new warnings beyond pre-existing ones

- [ ] **Step 3: Commit**

```bash
git commit -m "verify air single-pass changes with tests and clippy"
```
(only if there are uncommitted changes from verification)

---

## Self-Review

**Spec coverage:** Every requirement in `docs/superpowers/specs/2027-01-01-air-single-pass-design.md` maps to a task:
- Blur kept iff meets target → Task 1
- No final-wallpaper re-eval → Task 2
- Metadata from single report → Task 2
- `blur_reason` values → Tasks 1 and 3
- Hue-preserving text retained → unchanged code, verified by existing tests
- Scrim advisory (`scrim_applied: false`) → unchanged code
- Zero runtime image processing → architectural property, verified by metadata-only consumer contract

**Step scan:** Each step lets the implementer write exactly one reasonable thing (test assertions, code replacement, or verification command). No step carries more than that.

**Type consistency:** No type or signature changes — `evaluate_contrast_with_options`, `recommend_text`, `required_scrim_alpha` all keep existing signatures. Only call sites and `blur_reason` string literals change.

**Review Focus:** Each of the five review focus items has a corresponding test:
- Blur discarded → Task 1 test `air_blur_discarded_when_it_fails_target_contrast`
- Blur kept → Task 1 (same test covers both via `met_target` path)
- Single-pass metadata → Task 2 test `air_metadata_built_from_single_pass_not_final_wallpaper`
- Legacy entropy threshold → existing test `air_hidden_entropy_threshold_does_not_gate_pixels` (unchanged)
- Other tests pass → Task 4 full suite

**Proportion:** Plan is ~200 lines; spec is ~180 lines. Code blocks are minimal (one test per task, one code snippet). This is a plan, not a transcript.

---

## Execution Handoff

Plan complete and saved to `docs/superpowers/plans/2027-01-01-air-single-pass.md`. Please review the plan. Does it capture what you want?

Which execution approach would you prefer?

- **Subagent-driven** — A fresh subagent implements each task and a fresh reviewer checks it before the next one starts, then a whole-branch review at the end. Most thorough; costs a fresh context per task and per review.
- **Native** — I implement every task myself in this session, the way this harness runs work, then one fresh reviewer on the most capable model checks the whole branch. Cheapest and fastest; no independent review until the end.

For this plan I recommend **Native**, because the four tasks are tightly coupled through `run_air` in a single file, there are only four tasks, and a shipped mistake in `blur_reason` or metadata is caught immediately by the full test suite in Task 4.
