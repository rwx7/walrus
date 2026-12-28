# Design: replace `air` with composited wallpaper generation

## Intent

Replace the current `air` command with a small wallpaper generator. One invocation resizes a source image, processes multiple Waybar areas, and writes a full wallpaper with those areas blended into it. The wallpaper can then be used with transparent Waybar instances on any edge.

`metasize` should reuse the same region analysis and scrim compositing behavior instead of only reporting entropy and scrim recommendations.

The generated metadata is also the input for choosing Waybar text colors with sufficient contrast on the transparent bars.

## Goals

- `air` writes one full-size wallpaper and one JSON metadata file.
- Metadata includes the analyzed palette and scrim values needed to choose legible Waybar text colors.
- Multiple areas are supported, including several areas on the same edge.
- Area geometry uses the `metasize` format: `name=x,y,width,height`, with pixel or percentage values.
- Each area is analyzed for entropy and scrim polarity before its visual effects are applied.
- An area whose entropy crosses a configurable threshold receives the recommended scrim.
- The processed area and scrim are composited with a feathered inner boundary so there is no hard rectangular seam.
- `metasize` shares the analysis and compositing helper.

## Non-goals

- Do not preserve the old `air-bar.png`, `air-lockscreen.png`, or `air-theme.json` outputs.
- Do not build the proposed later lockscreen pipeline in this change.
- Do not generate Waybar configuration or choose text colors automatically; the user makes that choice from the metadata.
- Do not refactor `airo` into a general multi-bar pipeline.
- Add no new dependencies.

## Approaches

1. Replace `air` and add a shared wallpaper compositing helper. This is the selected approach. It gives the requested one-command workflow and lets `metasize` reuse the same behavior without changing `airo`.
2. Preserve the old `air` outputs and add a separate wallpaper command. This was rejected because it adds another command and does not provide the requested simplified `air` workflow.
3. Generalize `airo` for multiple bars. This was rejected because it is a larger refactor and is unnecessary for the requested blur, noise, scrim, and feather behavior.

## Proposed command and configuration

A concrete CLI shape is:

```sh
walrus air INPUT.png \
  --size 2560x1440 \
  --output wallpaper.png \
  --area top=0,0,100%,30 \
  --area left=0,0,30,100%
```

This writes `wallpaper.png` and `wallpaper.json`. The exact flag names can be finalized during planning, but the area syntax should remain `name=x,y,width,height`.

Replace the old `air.bar` and `air.lockscreen` configuration with area and scrim settings. Update the embedded default configuration and configuration tests together.

## Processing

1. Load and resize the source once to the requested dimensions using the existing `Mode::Fill` behavior.
2. Resolve and clamp every area against the resized image. Warn and skip empty areas.
3. Analyze the original resized crop with the existing `analyze_region` helper. Use its normalized entropy and existing scrim polarity and alpha recommendation.
4. Apply the existing blur and noise operations to the area as needed.
5. If entropy is at or above the configured threshold, blend the recommended scrim color into the processed area. Use the recommended alpha; do not invent a different color model.
6. Composite the processed area into the full wallpaper. Feather boundaries that face the wallpaper interior. Boundaries on the screen edge remain hard. Clamp the feather width to the area dimensions.
7. Composite areas in configuration order. Later areas overwrite earlier areas where they overlap.
8. Save the wallpaper and metadata. Metadata includes each area's spec, resolved rectangle, analyzed base and UI palette colors, entropy, threshold, scrim polarity, scrim alpha, whether a scrim was applied, and feather width.

## `metasize` integration

Reuse the same area analysis and scrim compositing helper in `metasize`. Keep its existing output wallpaper and metadata outputs. Regions that cross the same entropy threshold should have the scrim applied to the output wallpaper, while metadata continues to describe the analysis. If `metasize` invokes `airo` for its existing bar option, apply the shared scrim step after that processing so both commands use consistent behavior.

## Proposed defaults and builder decisions

- Entropy threshold: 40 on the existing 0–100 scale, configurable.
- Feather width: 12 pixels, configurable and clamped to the area dimensions.
- The implementation plan should confirm whether a zero-alpha scrim recommendation suppresses the overlay or receives a minimum visible alpha. The default should avoid adding a visible scrim when the existing recommendation is zero.
- Exact CLI flag names and the location of the shared helper can be settled during planning.

## Testing

Add synthetic-image tests for:

- Multiple areas on different edges and multiple areas on one edge.
- Low-entropy areas remaining unscrimmed.
- High-entropy areas receiving the recommended scrim.
- Metadata recording the threshold and applied scrim decision.
- Feathered inner boundaries and unchanged screen-edge boundaries.
- `metasize` using the same analysis and compositing behavior.
- Existing configuration parsing after the old `air` configuration is replaced.
