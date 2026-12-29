```
c = color
o = os
m = math
s = string
x = parse/query
```

Every registered filter, with the output it actually produces, is in `doc/filters.md`.
That file also lists the built-in MiniJinja filters. Agents must update it when
filters change or when building walrus, verify examples with `walrus render`, and
sync it into the project render skill with `runt sync-filters-doc`.
