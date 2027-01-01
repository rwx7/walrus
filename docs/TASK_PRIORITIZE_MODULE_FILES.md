# prioritize_files

> **Status: Removed** — The `prioritize` command and the `dotfiles` feature / `regex` dependency have been removed from walrus. This document is retained for historical reference only.

Add a command `prioritize` that reads filenames from top-level subdirectories of a directory. Its purpose is to create a list of files, assigning priorities to each based on naming conventions.

`prioritize [OPTIONS] PREFIX...`

The stdout printed JSON is an object grouped by prefix.

`{ foo: [FilePriority...], bar: [FilePriority...]}

where FilePriority is
`{ priority: int, prefix: string, filename: string, abs_dir: string, mode: string }`

Each array is sorted by priority ASC.

CLI args:

    # required prefixes to match
    PREFIX...

CLI options:

    # work directory, default "."
    -w, --wd

    # default priority for files without suffix, default 99
    -P, --default NUMBER

    # output (optional)
    -o, --output JSON_FILE

    # include hidden files optional, default FALSE
    -H, --hidden

    # include gitignore'd files, default FALSE
    -G, --gitignore

Command examples:

```sh
# Prioritize files in top-level subdirectories of current directory
prioritize --default 1000 apply config ignore

# With work directory and gitignore
prioritize -w /path/to/dir -G apply config

# Include hidden files
prioritize -H apply
```

The convention is file based with suffixed priority.

`PREFIX{_PRIORITY}?.EXT`

filename examples:

```sh
# File with no suffix is assigned DEFAULT_PRIORITY (user defined, usually 99)
apply.sh => { priority: DEFAULT_PRIORITY, prefix: "apply", filename: "apply.sh", abs_dir: DIR, mode: 0o755 }

# priority 100
apply_100.toml => { priority: 100, prefix: "apply", filename: "apply_100.sh", abs_dir: DIR, mode: 0o644 }

# priority 1
apply_001.sh => { priority: 1, prefix: "apply", filename: "apply_001.sh" abs_dir: DIR, mode: 0o755 }
```

## Questions

1. Should the priority suffix be exactly an underscore followed by digits immediately before the final dot (i.e., match the last `_<digits>` before the extension)?

   A: an underscored followed by digits immediately before the first dot.

   foo_100.bar.baz # priority is 100
   foo_100.bar # priority is 100

2. For filenames with multiple underscores (e.g., `foo_bar_10.txt`), should `prefix` be `foo_bar` and `priority` 10?

   A: YES

3. If `-P/--default` is omitted, what default priority should the command use (the doc mentions "usually 99")?

   A: 99. That should be set as a default in cap options for the user to see.

4. Sort order: should lower numeric `priority` come first (ascending)? If equal, should we sort by `prefix` then `filename`?

   A: I CHANGED requirements.

5. For `mode`, should we output the raw permission bits as an integer (for example `0o755` shown as decimal) or as an octal-formatted string like `0o755`?

   A: As a string. This will make it easier to parse since the radix is known.

6. Which filesystem objects to include: only regular files (skip directories, FIFOs, sockets)? Should we follow symlinks or use `lstat`?

   A: regular files. do not follow symlinks

7. `abs_dir`: should this be the absolute directory path containing the file (no trailing slash)?

   A: It's the abs path of parent directory containing the file (with no slash).

8. Output JSON format: pretty-printed or compact? If `-o` is provided, should the file be written atomically (write to temp + rename)?

   A: pretty printed

9. Edge cases: filenames where the base is only digits (e.g., `123.sh`) — treat `prefix` as `123` with no suffix, or consider it a priority and set `prefix` to empty?

   A: It does not have an underscore, so it is ignored.

10. Files with no extension: allowed? If so, should priority parsing still apply (digits after an underscore at end)?

    A: YES.

11. If `stat` fails when reading `mode`, what fallback value should be used in the output?

    A: 0o644

Please answer these so I can draft an implementation plan.

## Follow-up Questions

2. `PREFIX` matching: should `PREFIX` be matched exactly to the filename prefix (the part before `_PRIORITY` and the first `.`), or should it match when the file's prefix starts with the provided `PREFIX`? e.g., `apply` should match `apply_extra_10.sh`?

   A: Allow extra files. These are valid `apply_linux_20.sh` and `apply_darwin_20.sh`.

3. Hidden files: include files starting with `.` when scanning directories?

   A: Added option above.

4. Case sensitivity: should prefix matching and sorting be case-sensitive or case-insensitive?

   A: Case sensitive

5. Priority parsing: should we accept optional leading `+` or `-` signs on priorities? Should negative priorities be allowed?

   A: NO

6. Leading zeros: should `apply_001.sh` parse as integer `1` (i.e., decimal) — confirm that octal parsing is not desired for leading zero variants.

   A: Users should use leading 0 for `ls`, but not enforced.

7. Multi-extension filenames: which `.` is considered the extension
   separator — the first dot or the last dot? Current doc implies the first dot after the prefix; confirm.

   A: The first dot.

8. Concurrency / performance: for large directories, do you want parallel stat/walk operations or a simple single-threaded implementation?

   A: Inconsequential. This is meant for maybe 100 or so directories.

9. Windows compatibility: should we attempt to support Windows paths and permission semantics, or is Unix-only acceptable?

   A: Unix for now.

10. Tests: do you want unit tests for parsing logic (priority/prefix extraction) and an integration test that runs on a temporary directory tree?

    A: YES

Answering these will let me produce a precise implementation plan and list of tasks.

## Additional Clarifications

2. Matching semantics: when a `PREFIX` is provided, should we only include files whose parsed `prefix` equals the provided `PREFIX`, or should files whose parsed `prefix` starts with `PREFIX` also be included? (Doc currently indicates exact match but earlier answers hinted at accepting extras.)

   A: All files that match prefix `apply*`

3. Tie-breaking order: confirm final stable sort order for each prefix array — primary sort `priority` ASC, secondary `filename` lexicographically ASC, tertiary `abs_dir` lexicographically ASC. Is that acceptable?

   A: Yes

4. Output file behavior: when `-o/--output` is specified, should the program write atomically (write to a temp file then rename) to avoid partial files if interrupted?

   A: Yes

5. `mode` formatting: you chose a string; confirm format should be an explicit octal-prefixed string like `"0o755"` rather than a decimal string like `"493"`.

   A: Yes, octal string with prefix "0o"

6. Gitignore handling: you added `-G/--gitignore` — confirm behavior should honor `.gitignore` files from `wd` upward and exclude matching files when the flag is not set.

   A: Yes, find a crate for that.

7. Sorting case-sensitivity: you answered `Case sensitive`. Confirm filename and `prefix` comparisons use typical Rust `String` ordering (bytewise / Unicode) with case sensitivity.

   A: Yes

8. Tests: you said `YES` to tests — confirm you want unit tests for parsing and an integration test creating a temporary directory tree. Any preferred test locations (e.g., `tests/prioritize.rs` or `src/`)?

   A: `tests/fixtures/prioritize/*`

9. CLI usage examples: would you like an example showing `-H` and `-G` flags combined, and one demonstrating `--default` behavior for files without suffix?

   A: YES

10. Logging and errors: on filesystem errors (permission denied while walking), should the command fail fast with a non-zero exit code, or skip unreadable directories and log a warning to stderr and continue?

A: FAIL fast with error.

Answering these will let me prepare an implementation checklist and patch plan.

## Final Implementation Questions

2. **`-G/--gitignore` flag semantics**: you answered "Yes, find a crate for that." This means:
   - By default (`-G` NOT set): respect `.gitignore` and skip matching files
   - With `-G` set: include gitignore'd files (ignore `.gitignore`)
   - Confirm this is the intended behavior

   A: YES. We ignore files that are ignored by git by default.

3. **`mode` field type in output**: the JSON schema shows `mode: int` but the answer specifies `"0o755"` (string). Should the JSON struct have `mode: String` instead of `mode: int`?

   A: It's a string. I updated the type.

4. **Prefix matching behavior**: you answered "All files that match prefix `apply*`". This means:
   - `apply` PREFIX matches `apply.sh`, `apply_10.sh`, `apply_linux_20.sh`
   - But should it also match `apply_extra.sh`? i.e., is it prefix-starts-with or first-component-before-underscore-or-dot?
   - Clarify: does `app` match `apply.sh`? (i.e., any substring prefix)

   A: It should be `app[_\-A-Z]*`. The prefix is the first part of a snakecase, kebabcase or camelcase.

5. **Directory scan depth**: confirm the program scans only top-level subdirectories of `-w` (one level deep) and does not recurse further.

   A: YES. Single depth from the work directory.

6. **Output behavior**: the command should exit silently with only JSON output (no progress messages to stderr).

   A: YES. Almost instant and quiet.
