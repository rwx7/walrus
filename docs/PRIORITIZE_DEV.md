# Implementation Plan: `prioritize` Command

> **Status: Removed** — The `prioritize` command and the `dotfiles` feature / `regex` dependency have been removed from walrus. This document is retained for historical reference only.

## Overview

Implement a new CLI command `prioritize` for the walrus project that scans top-level subdirectories, identifies files by naming convention, assigns priorities, and outputs a JSON object grouped by prefix.

**Status**: ✅ Complete and optimized

## Architecture

### Core Modules

1. **`src/commands/prioritize.rs`** — Main command handler
2. **Tests**:
   - Unit tests (15+) in `src/commands/prioritize.rs` for parsing logic
   - Integration tests (8) in `tests/prioritize.rs` using fixtures in `tests/fixtures/prioritize/*`

### Data Structures

```rust
#[derive(Serialize, Deserialize)]
struct FilePriority {
    priority: i32,
    prefix: String,
    filename: String,
    abs_dir: String,
    mode: String,  // e.g., "0o100755"
}

// Output type
type PrioritizeOutput = HashMap<String, Vec<FilePriority>>;
```

## Module: `src/commands/prioritize.rs`

### Public Interface

- `pub fn cmd_prioritize(opts: PrioritizeOpts) -> Result<()>`

### CLI Options

```rust
#[derive(Parser)]
pub struct PrioritizeOpts {
    /// Required prefixes to match
    pub prefixes: Vec<String>,

    /// Work directory (default: current directory)
    #[arg(short = 'w', long = "wd", default_value = ".")]
    pub wd: PathBuf,

    /// Default priority for files without suffix (default: 99)
    #[arg(short = 'P', long = "default", default_value = "99")]
    pub default_priority: i32,

    /// Priority separator character: '_' or '-' (default: '_')
    #[arg(short = 's', long = "priority-separator", default_value = "_")]
    pub priority_separator: String,

    /// Output JSON file (optional; if absent, print to stdout)
    #[arg(short = 'o', long = "output")]
    pub output: Option<PathBuf>,
}
```

**Note**: Hidden files and gitignore logic removed (v2 optimization). All files are now processed, including hidden ones (e.g., `.apply.sh`).

### Key Algorithms

#### Filename Parsing

- **Pattern**: `PREFIX{SEPARATOR PRIORITY}?.EXT`
  - Split on first `.` to get base and extension
  - On base, match last `SEPARATOR<digits>` pattern via regex: `SEP(\d+)$`
  - If matched, extract digits as priority (i32, decimal)
  - Everything before the separator is prefix
  - If no separator+digits, use `opts.default_priority`
  - Separator can be `_` or `-` (configurable via `-s` flag)

- **Examples** (with default separator `_` or `-s '-'`):
  - `apply.sh` → prefix=`apply`, priority=99 (default)
  - `apply_100.sh` → prefix=`apply`, priority=100
  - `apply_001.sh` → prefix=`apply`, priority=1
  - `apply_linux_20.sh` → prefix=`apply_linux`, priority=20
  - `_apply-10.sh` (with `-s '-'`) → prefix=`_apply`, priority=10
  - `.apply.sh` → prefix=`.apply`, priority=99 (hidden files now included)
  - `123.sh` (all digits) → ignored (ambiguous)

#### Prefix Matching

- Match using pattern: exact prefix or PREFIX followed by `_`, `-`, or uppercase letter
- i.e., `apply` matches `apply.sh`, `apply_10.sh`, `apply_linux_20.sh`, `apply_extra.sh`
- Case-sensitive

#### File Collection

1. Walk top-level subdirectories of `opts.wd` (one depth only)
2. For each subdir: list files (don't recurse)
3. Skip:
   - Directories, symlinks, special files
4. Parse each filename; keep only files matching a provided PREFIX
5. Call `fs::metadata(file_path)` to get file mode
6. On stat error, use fallback mode `0o644`

#### Sorting

For each PREFIX group:

1. Sort by `priority` ascending
2. Then by `filename` lexicographically
3. Then by `abs_dir` lexicographically

#### Mode Formatting

- Get mode from `metadata.permissions().mode()` (Unix only)
- Format as octal string: `format!("0o{:o}", mode)` (includes file type bits)
- Result: `"0o100755"` (regular file + rwxr-xr-x permissions)
- Fallback on error: `"0o644"`

#### Output

- Create `HashMap<String, Vec<FilePriority>>` grouped by prefix
- Serialize to pretty-printed JSON
- If `-o` provided: write to temp file, then atomic rename
- Otherwise: print JSON to stdout (allows piping to `jq`)
- All errors go to stderr
