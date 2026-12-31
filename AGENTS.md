# Agent instructions

## Render filter docs

`doc/filters.md` is the contact point for agents writing walrus templates:
it documents both the built-in MiniJinja filters and the custom filters in
`src/render/`.

Whenever you change render filters, or build/release walrus after changes:
1. Update `doc/filters.md` from `src/render/*.rs` and verify examples with
   `walrus render`.
2. Run `runt sync-filters-doc` to copy it to
   `.agents/skills/walrus-render/references/filters.md` (`binstall` also runs
   this).
