# Filter and function reference for `walrus render`

Reference for the MiniJinja built-ins and the custom filters `walrus render`
registers. Implementation of the custom filters lives in `src/render/`.

Keep this file current whenever filters change: verify examples with
`walrus render`, update this file, then run `runt sync-filters-doc` to copy it to
`.agents/skills/walrus-render/references/filters.md`.

## Rendering basics

- `walrus render TEMPLATE` writes the rendered bytes to stdout.
- `walrus render OUTPUT=TEMPLATE` writes the rendered bytes to `OUTPUT`.
- `walrus render "str::Hello {{ name }}!"` renders a literal template string.
- Several `OUTPUT=TEMPLATE` or `TEMPLATE` arguments can be passed in one command.
- Options must come before the templates (`walrus render --trust-path PATH TEMPLATE`).
- The template is read as-is and trailing newlines are preserved. Output is not
  auto-escaped, even for `.json.j2` or `.html.j2` names.
- `{% include "x.j2" %}` and `{% extends "base.j2" %}` resolve relative to the
  template file's directory.

## MiniJinja built-in filters

MiniJinja 2.14 runs with its default features plus `json`, `multi_template`, and
`loader`. `urlencode` is not enabled in this build.

Strings:

- `upper`, `lower`, `title`, `capitalize` — `{{ 'hello world' | title }}` → `Hello World`
- `trim(chars?)`, `replace(old, new, count?)` — `{{ '  hi  ' | trim }}` → `hi`
- `split(sep?, maxsplits?)`, `lines` — `{{ 'a,b,c' | split(',') | list }}` → `["a", "b", "c"]`
- `join(sep?)` — `{{ ['a', 'b'] | join('-') }}` → `a-b`
- `indent(width?, first?, blank?)` — indent multi-line text
- `format` — `{{ '%s=%d' | format('n', 3) }}` → `n=3`
- `safe` marks output safe; `escape` / `e` escapes HTML
- `string`, `bool` — convert to string or boolean
- `length` / `count` — `{{ 'hello' | length }}` → `5`

Numbers and values:

- `abs`, `round(precision?)`, `int`, `float` — `{{ 3.14159 | round(2) }}` → `3.14`
- `default(other, boolean?)` / `d` — `{{ missing | default('x') }}` → `x`
- `attr(name)` — attribute lookup on an object
- `pprint` — debug representation

Lists and mappings:

- `first`, `last`, `min`, `max`, `sum` — `{{ [1, 2, 3] | sum }}` → `6`
- `list`, `reverse`, `sort(kwargs...)`, `unique(kwargs...)`
- `batch(size, fill?)`, `slice(slices, fill?)`, `zip(other...)`, `chain(other...)`
- `dictsort`, `items` — `{{ {'b': 2, 'a': 1} | dictsort }}` → `[["a", 1], ["b", 2]]`
- `map`, `select`, `reject`, `selectattr`, `rejectattr`, `groupby`
  — `{{ [1, 2, 3, 4] | select('even') | list }}` → `[2, 4]`
- `tojson` — `{{ {'a': 1} | tojson }}` → `{"a":1}`

Built-in tests and globals (not filters, but commonly used with them):

- Tests: `defined`, `undefined`, `none`, `boolean`, `number`, `integer` / `int`,
  `float`, `string`, `sequence`, `iterable`, `mapping`, `odd`, `even`,
  `divisibleby(n)`, `lower`, `upper`, `startingwith(s)`, `endingwith(s)`,
  `sameas`, `in`, `eq` / `==`, `ne` / `!=`, `lt` / `<`, `le` / `<=`, `gt` / `>`,
  `ge` / `>=`, `true`, `false`, `filter`, `test`, `safe` / `escaped`.
- Globals: `range(...)`, `dict(...)`, `namespace(...)`, `debug(...)`.

## Custom walrus filters

Prefixes: `c_` color, `x_` parse/query, `s_` string, `m_` math/easing, `o_` OS
paths and environment, and `iif` for inline conditionals. Filters registered with
`register_filter_and_function!` work both as `value | name(args)` and as
`name(value, args...)`; the list below marks those that are also functions.

### Color filters (`c_`)

Implementation: `src/render/hct_filters.rs`.

How values move:

- A color is a packed ARGB `u32` (`mcu_material_color::Hct`). Transformation
  filters take a color and return a color, so a chain reads left to right and only
  the last filter's output matters: `{{ bg | c_set_tone(30) | c_hexa }}`.
- Input is any CSS color string (`#112233`, `rgb(10,20,30)`, `navy`) or any
  integer, read directly as an ARGB value: `{{ 42 | c_hex }}` → `#00002A00`.
- **A value that does not parse is echoed unchanged** and the command still exits
  0: `{{ 'notacolor' | c_hex }}` → `notacolor`,
  `{{ 'zzz' | c_set_tone(30) | c_hex }}` → `zzz`. This is deliberate so templates
  can pipe `transparent` and unset variables through `c_hex`.
- A missing or non-numeric *argument* is an error, not a silent default:
  `{{ '#FF0000' | c_set_alpha }}` fails, as does an alpha written as a string
  (`c_set_alpha('0.5')`) or outside 0.0–1.0. The `min_contrast` argument of
  `c_contrast_text` and `c_contrast_color` is the exception: missing or non-numeric
  falls back to 4.5.
- A float `…` in an example means digits were cut, not estimated.

Formatting:

- `c_hex(color) -> "#RRGGBB"`, alpha suffix only when not opaque — `{{ '#4285F4' | c_hex }}` → `#4285F4`
- `c_raw_hex(color) -> "RRGGBB[AA]"` (no `#`) — `{{ '#4285F4' | c_raw_hex }}` → `4285F4`
- `c_hex6(color) -> "#RRGGBB"` (alpha dropped) — `{{ 'rgba(66,133,244,0.5)' | c_hex6 }}` → `#4285F4`
- `c_hexa(color) -> "#RRGGBBAA"` (alpha always) — `{{ 'rgba(66,133,244,0.5)' | c_hexa }}` → `#4285F480`
- `c_raw_hex6(color) -> "RRGGBB"` — `{{ '#4285F4' | c_raw_hex6 }}` → `4285F4`
- `c_raw_hexa(color) -> "RRGGBBAA"` — `{{ '#4285F4' | c_raw_hexa }}` → `4285F4FF`
- `c_rgba(color) -> "rgba(r, g, b, a)"` — `{{ '#4285F4' | c_rgba }}` → `rgba(66, 133, 244, 1.00)`
- `c_format(color, pattern)`, with `${r}` `${g}` `${b}` `${a}` (bytes) and `${h}` `${c}` `${t}` (hue/chroma/tone) — `{{ '#4285F4' | c_format('${h}/${c}/${t}') }}` → `265.98/62.27/56.55`
- `c_to_rgba_dict(color) -> {a, b, g, r}` floats 0.0–1.0, keys sorted — `{{ '#4285F4' | c_to_rgba_dict }}` → `{"a": 1.0, "b": 0.9568627450980393, "g": 0.5215686274509804, "r": 0.25882352941176473}`
- `c_to_rgba255_dict(color) -> {a, b, g, r}` integers 0–255 — `{{ '#4285F4' | c_to_rgba255_dict }}` → `{"a": 255, "b": 244, "g": 133, "r": 66}`

Tone, alpha, mixing:

- `c_tone(color) -> number` 0–100 — `{{ '#4285F4' | c_tone }}` → `56.55…`
- `c_set_tone(color, tone) -> color`, tone required, out-of-range clamps — `{{ '#4285F4' | c_set_tone(30) | c_hex }}` → `#004494`
- `c_adjust_tone(color, delta) -> color`, delta required, result clamps to 0–100 — `{{ '#4285F4' | c_adjust_tone(10) | c_hex }}` → `#6FA1FF`
- `c_set_alpha(color, alpha) -> color`, alpha required, must be 0.0–1.0 (outside is an error), byte rounds — `{{ '#4285F4' | c_set_alpha(0.5) | c_hexa }}` → `#4285F480`
- `c_set_alpha_trunc(color, alpha) -> color`, same range check, truncates the alpha byte instead of rounding (`0.9` → `E5`, not `E6`) — `{{ '#f2dde7' | c_set_alpha_trunc(0.9) | c_hexa }}` → `#F2DDE7E5`
- `c_mix(color, other, percent) -> color`, perceptual — `{{ '#FF0000' | c_mix('#0000FF', 0.5) | c_hex }}` → `#B500B3`
- `c_nearest(color, candidates | list) -> color | none` — `{{ '#FF0000' | c_nearest('#0000FF', '#00FF00', '#FF0100') | c_hex }}` → `#FF0100`

Contrast and readability:

- `c_contrast_text(color, min_contrast = 4.5) -> color`, black/white then tone-adjusted, so the result can be an off-black — `{{ '#488A9B' | c_contrast_text(4.5) | c_hex }}` → `#191919`
- `c_hc_text(color) -> color`, pure black or white only — `{{ '#488A9B' | c_hc_text | c_hex }}` → `#000000`
- `c_contrast_color(color, [fg], min_contrast = 4.5) -> color`, keeps hue, adjusts chroma and tone — `{{ '#488A9B' | c_contrast_color(4.5) | c_hex }}` → `#021C21`
- `c_contrast_tone(color, ratio) -> color`, adjusts only tone to reach `ratio` contrast against the input color, keeping hue and chroma and making the result opaque — `{{ '#1b1017' | c_contrast_tone(2) | c_hex }}` → `#52434B`
- `c_wcag_contrast(color, other) -> number` 1.0–21.0 — `{{ '#488A9B' | c_wcag_contrast('#FFFFFF') }}` → `3.90…`
- `c_is_dark(color) -> bool` (true below WCAG luminance 0.179, not tone 50); filter and function — `{{ '#808080' | c_is_dark }}` → `false` (tone 53.6, luminance 0.216)
- `c_is_light(color) -> bool` (its exact opposite); filter and function — `{{ '#808080' | c_is_light }}` → `true`

### Context filters (`x_`)

Implementation: `src/render/context_filters.rs`.

- `x_parse(spec) -> parsed value` — parse JSON, JSONC, YAML, TOML, or inline YAML.
  - Inline YAML is always allowed and needs no trust: `{{ "yamlstr::{name: 'Rusty'}" | x_parse }}`.
  - File specs: `PATH` infers format from extension, or use `json::PATH`,
    `jsonc::PATH`, `yaml::PATH`, `yml::PATH`, `toml::PATH`. A query can be applied
    without a second filter: `FORMAT:.QUERY::PATH` (for example
    `json:.a.b::/tmp/file.json`).
  - File-backed specs must be inside a path trusted by `--trust-path PATH` or the
    `trusted_paths` config list. `~` and `$VARS` are expanded before the check.
    Relative paths resolve against the process working directory, not the template
    directory. `x_parse` rejects non-string input.
- `x_query(path) -> list of matches` — run a JSONPath expression over a value using
  `serde_json_path`. The path must start with `$` or use dotted/bracket notation
  (`.` / `[` or `a.b` / `a['b']`); a bare key like `'500'` is an error. Always
  returns a list, even for one match:
  `{{ (data | x_query("$.a['500']"))[0] }}` or
  `{{ (data | x_query("$..['500']"))[0] }}`.

### String filters (`s_`)

Implementation: `src/render/string_filters.rs`. Case conversions operate on the
whole string unless noted.

Case and whitespace:

- `s_kebab` — `{{ 'HelloWorld' | s_kebab }}` → `hello-world`
- `s_snake` — `{{ 'HelloWorld' | s_snake }}` → `hello_world`
- `s_shouty_snake` — `{{ 'HelloWorld' | s_shouty_snake }}` → `HELLO_WORLD`
- `s_shouty_kebab` — `{{ 'hello world' | s_shouty_kebab }}` → `HELLO-WORLD`
- `s_pascal` — `{{ 'hello world' | s_pascal }}` → `HelloWorld`
- `s_camel` — `{{ 'hello world' | s_camel }}` → `helloWorld`
- `s_train` — `{{ 'hello world' | s_train }}` → `Hello-World`
- `s_title` — `{{ 'hello world' | s_title }}` → `Hello World`
- `s_trim`, `s_ltrim`, `s_rtrim` — trim both/left/right whitespace

Other string operations:

- `s_center(width?, fill?)` — errors on empty input; fill defaults to space —
  `{{ 'hi' | s_center(5, '*') }}` → `*hi**`
- `s_reverse` — `{{ 'hello' | s_reverse }}` → `olleh`
- `s_repeat(count?)` — errors on empty input; count defaults to 1 —
  `{{ 'ha' | s_repeat(3) }}` → `hahaha`
- `s_contains(sub)`, `s_starts_with(sub)`, `s_ends_with(sub)` — filter and
  function; `{{ s_starts_with('hello', 'he') }}` → `true`

### Math and easing filters (`m_`)

Implementation: `src/render/math_filters.rs`. Numeric arguments must be numbers;
conversion failures are errors.

- `m_add(b)`, `m_sub(b)`, `m_mul(b)`, `m_div(b)` — filter and function;
  `{{ 3 | m_add(2) }}` → `5.0`
- `m_int` — round to nearest integer; filter and function;
  `{{ 3.7 | m_int }}` → `4`
- `m_clamp(min, max)` — filter and function; `{{ 15 | m_clamp(0, 10) }}` → `10.0`
- `m_ease(curve, min?, max?)` — filter only; `t` input in 0–1, `min`/`max`
  default to 0/1
- `m_ease_100(curve, min?, max?)` — same with 0–100 scale (default 0–100)
- `m_ease_1000(curve, min?, max?)` — same with 0–1000 scale (default 0–1000)

`curve` is either a named easing string or a 4-element array of cubic-bezier
control points `[p1x, p1y, p2x, p2y]`. Named curves: `linear`, `ease`,
`ease_in_{quad,cubic,quart,quint,sine,expo,circ,back}`,
`ease_out_{quad,cubic,quart,quint,sine,expo,circ,back}`,
`ease_in_out_{quad,cubic,quart,quint,sine,expo,circ,back}`.
Example: `{{ 0.5 | m_ease('ease_in_cubic') }}` → `0.14526836143551825`.

### OS filters (`o_`)

Implementation: `src/render/os_filters.rs`.

- `o_expand` — expand `~` and environment variables in a string —
  `{{ '~/foo' | o_expand }}` → `/home/<user>/foo`
- `o_env(key)` — environment variable value; missing variable returns `""`
- `o_tildify(path)` — replace a path under `$HOME` with `~/...` (works even when
  the path does not exist); paths outside `$HOME` are returned unchanged
- `o_relhome(path)` — path relative to `$HOME`; `$HOME` itself becomes `.`; paths
  outside `$HOME` are returned unchanged. Check path-boundary safe (not a string
  prefix match).

### Conditional (`iif`)

Implementation: `src/render/lang_filters.rs`.

- `iif(truthy, truth_any, false_any)` — returns `truth_any` when truthy, else
  `false_any`. Also works as a filter because the piped value becomes the first
  argument: `{{ 'hi' | iif('yes', 'no') }}` → `yes`,
  `{{ iif(true, 'yes', 'no') }}` → `yes`.

## Example

```jinja
{% set bg = regions.top_middle.base %}
{{ bg | c_set_alpha(0.9) | c_hexa }}        {# translucent background #}
{{ bg | c_contrast_text(4.5) | c_hex }}     {# text that meets WCAG AA on it #}
```
