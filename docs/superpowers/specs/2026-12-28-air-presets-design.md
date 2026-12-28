# Design: configurable presets for `air`

## Intent

Add `--preset` to `air` for named tuning of blur radius, feather width, and entropy threshold. Presets live in the existing JSONC settings. The predefined presets are `low`, `medium`, and `high`; users can override them or add new names. When `--preset` is absent, each area's entropy selects a preset. `low` is the default and adds no blur or feathering.

## Goals

- Add `--preset <name>` and replace the earlier `high`/`highest` options with `low`, `medium`, and `high`.
- Store `air.presets` in the embedded configuration and the user's `~/.config/walrus/config.jsonc`.
- Use each preset's `blur_radius`, `feather_width`, and `entropy_threshold`.
- Keep the existing CLI knobs as explicit overrides.
- Leave `airo` and other command behavior unchanged. `metasize` may receive a compatibility-only fallback for optional legacy air fields.

## Non-goals

- Do not migrate user settings to TOML; JSONC was selected.
- Do not write or rewrite user settings at runtime.
- Do not change the shared area-processing code unless needed for preset resolution.

## Approaches

1. JSONC preset map: selected because it supports overrides and custom names through the existing config loader.
2. Rust built-ins plus overrides: rejected because adding entirely new preset names needs extra handling.
3. Separate presets file: rejected because it adds another file and precedence rules.

## Proposed configuration

```jsonc
"air": {
  "default_preset": "low",
  "presets": {
    "low": {
      "blur_radius": 0,
      "feather_width": 0,
      "entropy_threshold": 0.0
    },
    "medium": {
      "blur_radius": 12,
      "feather_width": 12,
      "entropy_threshold": 40.0
    },
    "high": {
      "blur_radius": 24,
      "feather_width": 24,
      "entropy_threshold": 80.0
    }
  }
}
```

These values are proposed defaults and are open for correction during design approval.

## Selection and precedence

- An explicit `--preset <name>` selects that preset and bypasses automatic selection.
- Without `--preset`, choose the preset with the highest `entropy_threshold` that is not above the area's entropy. If none qualifies, use `default_preset` (`low`).
- Require unique preset entropy thresholds so automatic selection is deterministic.
- The selected preset's `entropy_threshold` remains the compositing gate.
- CLI `--blur-radius`, `--feather-width`, and `--entropy-threshold` override the selected preset values.
- Keep existing top-level air fields as compatibility overrides for old JSONC files; fresh defaults come from the preset map.
- Because those legacy fields become optional, `metasize` uses the existing defaults `entropy_threshold = 40.0` and `feather_width = 12` when they are absent. This is a compatibility-only change with no behavior change.

## Testing

Extend `tests/air.rs` for explicit presets, automatic nearest-lower selection, low-entropy no-blur behavior, custom presets, CLI overrides, invalid preset names, and metadata. Run the air and full feature test suites after implementation.

## Left to the builder

- Exact serde representation and merge behavior for the preset map.
- Error messages for unknown presets and duplicate thresholds.
- Test placement and compatibility adjustments for old top-level fields, including the `metasize` fallback.
