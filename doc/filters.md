# Color filters (for templates)

MiniJinja filters `walrus render` registers for color work. Implementation lives in
`src/render/hct_filters.rs`.

## How values move

- A color is a packed ARGB `u32` (`mcu_material_color::Hct`). Transformation filters take
  a color and return a color, so a chain reads left to right and only the last filter's
  output matters: `{{ bg | c_set_tone(30) | c_hexa }}`.
- Input is any CSS color string (`#112233`, `rgb(10,20,30)`, `navy`) — or any integer,
  which is read directly as an ARGB value (`{{ 42 | c_hex }}` → `#00002A00`).
- **A value that does not parse is echoed unchanged** and the command still exits 0:
  `{{ 'notacolor' | c_hex }}` → `notacolor`, `{{ 'zzz' | c_set_tone(30) | c_hex }}` → `zzz`.
  This is deliberate — templates pipe `transparent` and unset variables through `c_hex`.
- A missing or non-numeric *argument* is an error, not a silent default:
  `{{ '#FF0000' | c_set_alpha }}` fails the render, and so does an alpha written as a
  string (`c_set_alpha('0.5')`) or an alpha outside 0.0–1.0. The `min_contrast` argument
  of `c_contrast_text` and `c_contrast_color` is the one exception: a missing or
  non-numeric one silently falls back to 4.5.
- A float `…` in an example below means the digits were cut, not estimated.

## Color filters

Formatting:

- `c_hex(color) -> "#RRGGBB"`, alpha suffix only when not opaque — `{{ '#4285F4' | c_hex }}` → `#4285F4`
- `c_raw_hex(color) -> "RRGGBB[AA]"` (no `#`) — `{{ '#4285F4' | c_raw_hex }}` → `4285F4`
- `c_hex6(color) -> "#RRGGBB"` (alpha dropped) — `{{ 'rgba(66,133,244,0.5)' | c_hex6 }}` → `#4285F4`
- `c_hexa(color) -> "#RRGGBBAA"` (alpha always) — `{{ 'rgba(66,133,244,0.5)' | c_hexa }}` → `#4285F480`
- `c_raw_hex6(color) -> "RRGGBB"` — `{{ '#4285F4' | c_raw_hex6 }}` → `4285F4`
- `c_raw_hexa(color) -> "RRGGBBAA"` — `{{ '#4285F4' | c_raw_hexa }}` → `4285F4FF`
- `c_rgba(color) -> "rgba(r, g, b, a)"` — `{{ '#4285F4' | c_rgba }}` → `rgba(66, 133, 244, 1.00)`
- `c_format(color, pattern) -> String`, with `${r}` `${g}` `${b}` `${a}` (bytes) and `${h}` `${c}` `${t}` (hue/chroma/tone) — `{{ '#4285F4' | c_format('${h}/${c}/${t}') }}` → `265.98/62.27/56.55`
- `c_to_rgba_dict(color) -> {a, b, g, r}` floats 0.0–1.0, keys sorted — `{{ '#4285F4' | c_to_rgba_dict }}` → `{"a": 1.0, "b": 0.9568627450980393, "g": 0.5215686274509804, "r": 0.25882352941176473}`
- `c_to_rgba255_dict(color) -> {a, b, g, r}` integers 0–255 — `{{ '#4285F4' | c_to_rgba255_dict }}` → `{"a": 255, "b": 244, "g": 133, "r": 66}`

Tone, alpha, mixing:

- `c_tone(color) -> number` 0–100 — `{{ '#4285F4' | c_tone }}` → `56.55…`
- `c_set_tone(color, tone) -> color`, tone required, out-of-range clamps — `{{ '#4285F4' | c_set_tone(30) | c_hex }}` → `#004494`
- `c_adjust_tone(color, delta) -> color`, delta required, result clamps to 0–100 — `{{ '#4285F4' | c_adjust_tone(10) | c_hex }}` → `#6FA1FF`
- `c_set_alpha(color, alpha) -> color`, alpha required, must be 0.0–1.0 (outside is an error), byte rounds — `{{ '#4285F4' | c_set_alpha(0.5) | c_hexa }}` → `#4285F480`
- `c_set_alpha_trunc(color, alpha) -> color`, same range check, byte truncates (Go `colSetAlpha` parity: `0.9` → `E5`, not `E6`) — `{{ '#f2dde7' | c_set_alpha_trunc(0.9) | c_hexa }}` → `#F2DDE7E5`
- `c_mix(color, other, percent) -> color`, perceptual — `{{ '#FF0000' | c_mix('#0000FF', 0.5) | c_hex }}` → `#B500B3`
- `c_nearest(color, candidates | list) -> color | none` — `{{ '#FF0000' | c_nearest('#0000FF', '#00FF00', '#FF0100') | c_hex }}` → `#FF0100`

Contrast and readability:

- `c_contrast_text(color, min_contrast = 4.5) -> color`, black/white then tone-adjusted, so the result can be an off-black — `{{ '#488A9B' | c_contrast_text(4.5) | c_hex }}` → `#191919`
- `c_hc_text(color) -> color`, pure black or white only — `{{ '#488A9B' | c_hc_text | c_hex }}` → `#000000`
- `c_contrast_color(color, [fg], min_contrast = 4.5) -> color`, keeps hue, adjusts chroma and tone — `{{ '#488A9B' | c_contrast_color(4.5) | c_hex }}` → `#021C21`
- `c_contrast_tone(color, ratio) -> color`, port of Go `colContrastColor`; use it to reproduce output rendered by the legacy Go templates — `{{ '#1b1017' | c_contrast_tone(2) | c_hex }}` → `#52434B`
- `c_wcag_contrast(color, other) -> number` 1.0–21.0 — `{{ '#488A9B' | c_wcag_contrast('#FFFFFF') }}` → `3.90…`
- `c_is_dark(color) -> bool` (true below WCAG luminance 0.179 — not tone 50) — `{{ '#808080' | c_is_dark }}` → `false` (tone 53.6, luminance 0.216)
- `c_is_light(color) -> bool` (its exact opposite) — `{{ '#808080' | c_is_light }}` → `true`

## Other prefixes

Registered in `src/render/`: `x_` context (`x_parse`, `x_query`; `x_parse` reads a file
only when its path is trusted via `--trust-path`), `s_` strings, `m_` math and easing,
`o_` OS paths and environment, and `iif` for inline conditionals.

## Example

```jinja
{% set bg = regions.top_middle.base %}
{{ bg | c_set_alpha(0.9) | c_hexa }}        {# translucent background #}
{{ bg | c_contrast_text(4.5) | c_hex }}     {# text that meets WCAG AA on it #}
```
