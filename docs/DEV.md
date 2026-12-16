# Walrus Development Guide

## Project Overview

Walrus is a Rust CLI utility for color analysis and manipulation. It supports multiple commands for generating color schemes, analyzing images, and rendering templates with color data.

**Key Stack:**

- **Language**: Rust (edition 2024)
- **CLI Framework**: `clap` (derive macros for argument parsing)
- **Core Dependencies**: `serde`/`serde_json`, `image`, `palette`, `material-colors`
- **Build**: Cargo with optimized release profile (LTO, single codegen unit, strip)

---

## Architecture & Project Structure

### Directory Layout

```
src/
├── main.rs              # Entry point, command routing
├── lib.rs               # Public module exports
├── commands/            # Subcommand handlers
│   ├── mod.rs           # Module re-exports
│   ├── prioritize.rs    # ✅ NEW: Prioritize command (354 lines, 15 unit tests)
│   ├── avg_color.rs     # Average color extraction
│   ├── gen_material.rs  # Material Design color generation
│   ├── gen_apple.rs     # Apple color token generation
│   ├── gen_kitty.rs     # Kitty terminal config generation
│   ├── render.rs        # Template rendering with Minijinja
│   ├── airo.rs          # AIRO color system
│   ├── quantize.rs      # Image quantization
│   ├── merge.rs         # Merge operations
│   ├── print.rs         # Print/display utilities
│   └── helpers.rs       # Shared helpers
├── color/               # Color processing & conversion
│   ├── mod.rs
│   ├── hct.rs           # HCT color model
│   ├── image.rs         # Image color analysis
│   └── kitty.rs         # Kitty terminal colors
├── core/                # Core utilities & math
│   ├── mod.rs
│   ├── color.rs         # Core color structs
│   ├── dim.rs           # Dimension utilities
│   ├── file_path.rs     # Path utilities
│   ├── image.rs         # Image I/O and processing
│   ├── math.rs          # Math helpers
│   ├── os.rs            # OS-specific utilities
│   └── svg.rs           # SVG rendering
├── render/              # Template rendering system
│   ├── mod.rs
│   ├── template.rs      # Template processing
│   ├── *_filters.rs     # Minijinja custom filters
│   └── convert.rs       # Output format conversion
├── assets/              # Static assets & token definitions
│   ├── mod.rs
│   ├── apple_tokens.rs  # Apple token mappings
│   ├── walrus_config.rs # Default config structs
│   └── walrus.jsonc     # Example config
└── config.rs            # Configuration loading

tests/
├── prioritize.rs        # ✅ Integration tests for prioritize command (8 tests)
├── fixtures/            # Test data
│   └── prioritize/      # Command-specific fixtures
└── render_tests.rs      # Render integration tests

docs/
├── TASK_PRIORITIZE_MODULE_FILES.md  # Task specification
├── PRIORITIZE_DEV.md    # ✅ UPDATED: Implementation plan & notes
├── PRIORITIZE_SUMMARY.md # ✅ NEW: Quick reference guide
└── ... (other documentation)

Cargo.toml              # Dependencies and metadata (regex added, ignore removed)
Bakefile                # ✅ UPDATED: Added test() and lint() functions
```

### Module Organization

**Commands Module** — Each command is a separate module exporting:

- `Command Args` struct (usually with `Parser` derive from `clap`)
- `run_command()` or `cmd_command()` handler function returning `Result<()>`

Example pattern:

```rust
// src/commands/my_command.rs
#[derive(Parser, Debug, Clone)]
pub struct MyCommandArgs {
    /// Argument description
    pub input: PathBuf,
    #[arg(short, long)]
    pub option: String,
}

pub fn run_my_command(args: MyCommandArgs) -> Result<()> {
    // Implementation
    Ok(())
}
```

**Main Command Routing** — `src/main.rs` uses `clap` enum with subcommands:

```rust
#[derive(Subcommand)]
enum Commands {
    MyCommand(MyCommandArgs),
    // ... other commands
}

match &cli.command {
    Commands::MyCommand(args) => {
        if let Err(e) = run_my_command(args.clone()) {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
    // ... other handlers
}
```

---

## Development Conventions

### 1. Error Handling

- **Use `anyhow::Result<T>`** for most functions in commands and core logic
- **Use `anyhow::anyhow!()`** to construct error messages with context
- **Propagate with `?`** operator; let main catch and display
- **Main displays errors to stderr** and exits with code 1 on any top-level error

Example:

```rust
use anyhow::{anyhow, Result};

pub fn process_file(path: &Path) -> Result<()> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| anyhow!("Failed to read {:?}: {}", path, e))?;
    Ok(())
}
```

### 2. Config Loading

- **Default config locations** are searched first (see `config.rs`)
- **CLI `--config` flag** overrides defaults
- **Config struct** should use `serde` derive for deserialization
- **Global config** is loaded in main and passed to commands that need it

### 3. CLI Argument Parsing

- **Use `clap` derive macros** — avoid manual parsing
- **Mark required args positionally**, optional with `#[arg(...)]`
- **Defaults** are set in the struct with `#[arg(default_value = "...")]`
- **Short and long names** via `#[arg(short = 'x', long = "name")]`
- **Clone structs** for commands (easier to pass around in main routing)

### 4. Serialization & JSON

- **Use `serde_json` for JSON output** (pretty-printed by default with `.to_string_pretty()`)
- **Struct fields should use `#[derive(Serialize, Deserialize)]`**
- **Output to stdout for piping** (allow tools like `jq` to process)
- **Errors/warnings go to stderr**

### 5. File I/O & Paths

- **Use `PathBuf` and `Path`** from `std::path`
- **Canonicalize paths** when working with directory scanning
- **Unix-only features** — wrap in `#[cfg(unix)]` or `use std::os::unix::fs::PermissionsExt`
- **Atomic writes** — write to temp file, then rename to target (prevents corruption on failure)

Example:

```rust
let temp_path = output_path.with_extension("tmp");
std::fs::write(&temp_path, content)?;
std::fs::rename(&temp_path, output_path)?;
```

### 6. Async & Threading

- **Single-threaded by default** — use `sync` operations
- **Enable `async` only if needed** for I/O-bound operations
- **No tokio runtime created in main** — keep it simple unless explicitly required
- **Rayon for parallelism** if needed (already in dependencies)

### 7. Testing

- **Unit tests inline in modules** using `#[cfg(test)] mod tests`
- **Integration tests in `tests/`** directory — each test file is a separate binary
- **Test fixtures in `tests/fixtures/<command_name>/`** with sample data
- **Skip gracefully** if fixtures missing (use `eprintln!(...); return;`)

Example test structure:

```rust
#[test]
fn test_feature() {
    assert_eq!(parse_input("test"), expected);
}

mod tests {
    use super::*;
    // ... test functions
}
```

---

## Common Patterns

### Command Implementation Template

```rust
use anyhow::{anyhow, Result};
use clap::Parser;
use serde::{Deserialize, Serialize};

#[derive(Parser, Debug, Clone)]
pub struct CommandOpts {
    /// Input file
    pub input: PathBuf,

    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CommandOutput {
    pub result: String,
}

pub fn cmd_command(opts: CommandOpts) -> Result<()> {
    // Validate inputs
    if !opts.input.exists() {
        return Err(anyhow!("Input file not found: {:?}", opts.input));
    }

    // Process
    let output = CommandOutput { result: "data".to_string() };

    // Output
    let json = serde_json::to_string_pretty(&output)?;
    if let Some(output_path) = opts.output {
        std::fs::write(&output_path, &json)?;
    } else {
        println!("{}", json);
    }

    Ok(())
}
```

### Directory Walking (One Level Deep)

```rust
use std::fs;
use std::path::Path;

let wd = std::fs::canonicalize(&work_dir)?;

for entry in fs::read_dir(&wd)? {
    let entry = entry?;
    let path = entry.path();

    // Only process directories
    if !path.is_dir() {
        continue;
    }

    // List files in this directory (non-recursive)
    for sub_entry in fs::read_dir(&path)? {
        let sub_entry = sub_entry?;
        let file_path = sub_entry.path();

        if !file_path.is_file() {
            continue;
        }

        // Process file
    }
}
```

### Using `ignore` Crate for Gitignore Respect

```rust
use ignore::WalkBuilder;

let walker = WalkBuilder::new(&path)
    .hidden(!include_hidden)
    .standard_filters(true)  // Respects .gitignore
    .build();

for entry_result in walker {
    if let Ok(entry) = entry_result {
        let path = entry.path();
        // Process path
    }
}
```

---

## Build & Release

### Debug Build

```bash
cargo build
```

### Release Build (Optimized)

```bash
cargo build --release
```

**Release Profile** (from Cargo.toml):

- LTO: enabled (slower build, faster binary)
- Codegen units: 1 (slower build, better optimization)
- Strip: enabled (smaller binary)
- Panic: abort (smaller binary)

### Run Tests

```bash
cargo test                          # All tests
cargo test --lib                    # Unit tests only
cargo test --test prioritize        # Specific integration test
cargo test --lib commands::prioritize::tests  # Specific unit test module
```

### Check & Lint

```bash
cargo check                         # Fast type-checking
cargo clippy                        # Linting (install if needed)
```

---

## Key Dependencies & Their Roles

| Crate                  | Role                   | Notes                          |
| ---------------------- | ---------------------- | ------------------------------ |
| `clap`                 | CLI argument parsing   | Derive macros; feature-rich    |
| `serde` / `serde_json` | Serialization          | JSON I/O; pretty printing      |
| `anyhow`               | Error handling         | Ergonomic error propagation    |
| `image`                | Image I/O              | File formats, pixel data       |
| `palette`              | Color math             | Color space conversions        |
| `material-colors`      | Material Design colors | MCU material color algorithms  |
| `minijinja`            | Template rendering     | Jinja2-like templating         |
| `ignore`               | Gitignore handling     | Respects `.gitignore` files    |
| `regex`                | Pattern matching       | Flexible text parsing          |
| `rayon`                | Parallelism            | Data parallelism (when needed) |
| `tempfile`             | Temp file handling     | Safe temp file creation        |

---

## Git Workflow & Commits

- **Commit early and often** — atomic changes are easier to review
- **Update docs alongside code** — keep task specs and dev guides in sync
- **Test before pushing** — run `cargo test` locally
- **Use descriptive commit messages** — reference task IDs if applicable

---

## Debugging Tips

### Print Debugging

```rust
eprintln!("DEBUG: {:?}", value);  // Stderr (won't pollute stdout)
dbg!(value);                        // Macro; prints with context
```

### Backtrace on Error

```bash
RUST_BACKTRACE=1 cargo run -- command args
RUST_BACKTRACE=full cargo run -- command args  # More verbose
```

### Compile Check Without Running

```bash
cargo check
```

### See Expanded Macros

```bash
cargo expand  # Requires `cargo-expand` (cargo install cargo-expand)
```

---

## Performance Considerations

1. **Avoid unnecessary cloning** — use references when possible
2. **Pre-allocate collections** — `Vec::with_capacity()` if size is known
3. **Use `&str` over `String` for parameters** — more flexible
4. **Batch I/O operations** — one large read better than many small ones
5. **Profile before optimizing** — use `cargo flamegraph` if needed

---

## Security & Safety

- **Always validate file paths** — check canonicalization, avoid path traversal
- **Use `fs::metadata()` with error handling** — stat can fail
- **Don't trust user input** — validate paths, inputs, numeric ranges
- **Atomic writes prevent corruption** — always use temp + rename pattern
- **Drop sensitive data explicitly** — if handling passwords, use `secstr` crate

---

## Documentation Standards

### Code Comments

- **Module-level comments** — explain what and why
- **Function docstrings** — use `///` for public APIs
- **Complex logic** — comment non-obvious algorithms

### README/Docs

- **Task specs** — in `docs/TASK_*.md` for feature requests
- **Dev guides** — in `docs/DEV_*.md` for implementation details
- **User guides** — in root-level README or `docs/USER_*.md`

Example docstring:

```rust
/// Parse a filename and extract prefix and priority.
///
/// Returns `(prefix, priority)` tuple or `None` if the file doesn't match
/// the expected pattern `PREFIX{_PRIORITY}?.EXT`.
pub fn parse_filename(filename: &str, default_priority: i32) -> Option<(String, i32)> {
    // ...
}
```

---

## Future Enhancements & TODOs

- **Windows support** — add Windows path/permission handling
- **Async I/O** — if command latency becomes an issue
- **Caching** — consider caching frequently-used computations
- **Config validation** — stricter schema checking at load time
- **Plugin system** — allow external commands via WASM or dynamic libs

---

## Quick Reference: Adding a New Command

1. **Create `src/commands/new_cmd.rs`** with:

   ```rust
   #[derive(Parser, Debug, Clone)]
   pub struct NewCmdOpts { ... }

   pub fn cmd_new_cmd(opts: NewCmdOpts) -> Result<()> { ... }
   ```

2. **Add to `src/commands/mod.rs`**:

   ```rust
   pub mod new_cmd;
   ```

3. **Update `src/main.rs`**:

   ```rust
   use commands::new_cmd::{NewCmdOpts, cmd_new_cmd};

   #[derive(Subcommand)]
   enum Commands {
       // ...
       NewCmd(NewCmdOpts),
   }

   match &cli.command {
       // ...
       Commands::NewCmd(args) => {
           if let Err(e) = cmd_new_cmd(args.clone()) {
               eprintln!("Error: {e}");
               std::process::exit(1);
           }
       }
   }
   ```

4. **Add tests in `tests/new_cmd.rs`** and fixtures in `tests/fixtures/new_cmd/`

5. **Update `Cargo.toml`** if new dependencies needed

6. **Document in `docs/TASK_NEW_CMD.md`** (spec) and `docs/DEV_NEW_CMD.md` (impl notes)

---

## Useful Resources

- **Rust Book**: https://doc.rust-lang.org/book/
- **Clap Book**: https://docs.rs/clap/latest/clap/
- **Serde Docs**: https://docs.rs/serde/latest/serde/
- **Anyhow Docs**: https://docs.rs/anyhow/latest/anyhow/
- **Palette Docs**: https://docs.rs/palette/latest/palette/

---

**Last Updated**: February 28, 2026
**Walrus Version**: 0.1.0
