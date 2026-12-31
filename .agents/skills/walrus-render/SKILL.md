---
name: walrus-render
description: >
  Write and run walrus render MiniJinja templates in $DOTFILES. Use when
  creating or editing *.j2 templates, adding a +apply.toml [render] entry, or
  debugging walrus render output and filters.
---

# walrus render

`walrus render` renders MiniJinja templates with walrus's custom filters.

Read `references/filters.md` for every built-in MiniJinja filter/test and every
custom walrus `c_`, `x_`, `s_`, `m_`, `o_`, and `iif` filter. That reference is
updated by an agent when walrus is built; do not guess filter names.

## Command

```sh
walrus render TEMPLATE                         # stdout
walrus render OUTPUT=TEMPLATE                  # write file
walrus render "str::Hello {{ name }}!"         # literal template
walrus render [--trust-path PATH]... OUT=T ... # options before templates
```

Rendered bytes are exact: trailing newlines are kept and output is not
auto-escaped. `{% include %}` and `{% extends %}` resolve from the template
file's directory.

## In the dotfiles repo

- Homebase renders `.j2` files through
  `walrus render --trust-path $HB_REPO_DIR TARGET=SOURCE` (from `homebase.toml`).
- In a module, list templates in `+apply.toml`:

```toml
[render]
"config/config.jsonc" = "config/config.jsonc.j2"
```

- Edit the `.j2`, test with `walrus render`, then apply the module with
  `homebase apply <module>`.
- Existing templates are the best style reference: `waybar/config/style.css.j2`,
  `rofi/config/config.rasi.j2`, `fuzzel/config/fuzzel.ini.j2`,
  `swayidle/config/swaylock_config.j2`.

## Data and trust

Typical theme load:

```jinja
{% set theme = "$DOTFILES/colortheme/combined.json" | x_parse %}
{% set custom = theme.custom %}
{{ custom.ui.window | c_raw_hexa }}
```

- `x_parse` reads JSON/JSONC/YAML/TOML files and inline `yamlstr::...`. Inline
  YAML is always allowed. Files must be under a path passed with `--trust-path`
  (homebase passes `$HB_REPO_DIR`) or configured in `trusted_paths`. Relative
  file paths resolve from the process cwd, not the template directory.
- `x_query("$.path")` filters a parsed value with JSONPath; it returns a list.
- `o_env`, `o_expand`, `o_tildify`, and `o_relhome` handle environment and paths.
- Unparseable colors pass through `c_` filters unchanged, so `transparent` and
  missing values are safe. Bad color arguments still fail the render.
