# Copilot Instructions for walrus (Rust)

## Project Overview

- This is a Rust CLI crate for color analysis and file prioritization
- Main entry point: [src/main.rs](src/main.rs), using clap for command parsing
- Managed with Cargo; see [Cargo.toml](Cargo.toml) for dependencies and metadata

**For comprehensive development information, see [docs/DEV.md](docs/DEV.md).**

## Architecture & Data Flow

- All source code is in [src/](src/).
- CLI is structured with clap's subcommand system; each command (e.g., avgcolor) is a separate handler.
- Data flows from CLI arguments (parsed by clap) into command-specific routines.
- Output is typically written to stdout or files (see main.rs for specifics).

## Developer Workflows

Quick reference (see [docs/DEV.md](docs/DEV.md) for detailed guides):

- **Build:** `cargo build` (debug, fast) — **AVOID `cargo build --release` — it takes several minutes**
- **Test:** `bake test` (all tests) or `cargo test`
- **Lint & Fix:** `bake lint` (autofix issues)
- **Run:** `cargo run -- <command> [options]`
- **Check:** `cargo check` for fast type-checking; `cargo clippy` for linting

## Conventions & Patterns

- Standard Rust idioms: error handling via `Result`, modular code in `src/`
- Uses `anyhow::Result` for error propagation
- Each command gets its own module in `src/commands/`
- Tests: unit tests inline in modules, integration tests in `tests/`
- See [docs/DEV.md](docs/DEV.md) for module organization, architectural patterns, and testing conventions

## Key Files

- [src/main.rs](src/main.rs) — CLI entry point and command routing
- [src/commands/](src/commands/) — Command implementations
- [Cargo.toml](Cargo.toml) — Dependencies and metadata
- [Bakefile](Bakefile) — Build scripts (test, lint, install targets)
- [docs/DEV.md](docs/DEV.md) — Comprehensive development guide
- [docs/PRIORITIZE_DEV.md](docs/PRIORITIZE_DEV.md) — Prioritize command details

## Updating This File

- Update this file if you add new workflows or integration points
- Keep it concise; refer to [docs/DEV.md](docs/DEV.md) for detailed information
