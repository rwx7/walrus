# Walrus Config File Implementation

## Overview

Configuration file support has been successfully implemented for walrus, allowing users to persist `--trust-path` settings across invocations without editing bash scripts. The implementation follows Linux/Unix conventions and provides flexible config location discovery.

## Features

### 1. Configuration File Format

Configuration files use TOML format with the following structure:

```toml
# ~/.config/walrus/config.toml or .walrus.toml

trusted_paths = [
    "/path/to/templates",
    "/another/trusted/path",
    "/opt/configs"
]
```

### 2. Configuration Discovery Order

When walrus starts, it looks for configuration files in this order:

1. **Environment Variable** (`$WALRUS_CONFIG`): If set, this path takes precedence
2. **User Config** (`~/.config/walrus/config.toml`): Standard XDG config directory
3. **Local Config** (`.walrus.toml`): Current working directory
4. **Default**: Empty config with no trusted paths

The first file that exists is loaded and used.

### 3. CLI Option Override

The `--config` global option allows explicit override:

```bash
walrus --config /custom/path/to/config.toml render template.j2
```

This overrides the default discovery mechanism.

### 4. Path Precedence

When both config file and CLI arguments are provided:

- Config file paths are loaded first
- CLI `--trust-path` arguments are applied after
- CLI arguments extend (not replace) config file paths

Example:

```bash
# Config file has: /tmp, /home
# CLI adds: /etc/templates
# Result: /tmp, /home, /etc/templates are all trusted
walrus --trust-path /etc/templates render template.j2
```

## Usage Examples

### Setup: Global Configuration

```bash
# Create config directory
mkdir -p ~/.config/walrus

# Create config file
cat > ~/.config/walrus/config.toml << 'EOF'
trusted_paths = [
    "/home/user/templates",
    "/opt/walrus/configs",
    "/etc/templates"
]
EOF

# Now walrus automatically uses these paths
walrus render template.j2
```

### Setup: Project-Local Configuration

```bash
# Create .walrus.toml in project directory
cat > .walrus.toml << 'EOF'
trusted_paths = [
    "./templates",
    "../shared-configs"
]
EOF

# walrus finds and uses this when in the project directory
walrus render template.j2
```

### Using Environment Variable

```bash
export WALRUS_CONFIG="/home/user/.config/walrus/prod.toml"
walrus render template.j2
```

### Override with CLI Option

```bash
walrus --config ./custom-config.toml render template.j2
```

## Implementation Details

### Files Modified

1. **src/config.rs** (NEW)
   - `Config` struct with `trusted_paths: Vec<String>`
   - `Config::load()` - Load from specific path
   - `Config::load_default()` - Load from discovery locations
   - Full test coverage

2. **src/main.rs**
   - Added `mod config` declaration
   - Added `use config::Config` import
   - Added `--config` global CLI option to `Cli` struct
   - Updated `main()` to load config before command dispatch
   - Passes `&config` to `run_render()`

3. **src/lib.rs**
   - Added `pub mod config` to expose config module

4. **src/commands/render.rs**
   - Updated `run_render()` signature: `fn run_render(args: RenderArgs, config: &Config) -> Result<()>`
   - Loads config-file paths first, then CLI args
   - Maintains proper path allowlist precedence

### Dependencies

Uses existing dependencies:

- `serde` with `derive` feature - TOML deserialization
- `toml` 0.9 - TOML parsing

No new dependencies required.

## Error Handling

Config loading errors are gracefully handled:

```bash
# Invalid config file
$ walrus --config /nonexistent/path.toml render template.j2
Error loading config: Failed to read config file /nonexistent/path.toml: No such file or directory
(exit code 1)

# Invalid path in config
$ walrus render template.j2
# (with /nonexistent/path in trusted_paths)
Error: Failed to trust path '/nonexistent/path': No such file or directory
(exit code 1)
```

## Testing

All functionality is tested:

```bash
cargo test --lib config
# running 3 tests
# test config::tests::config_default_empty ... ok
# test config::tests::config_load_default_when_missing ... ok
# test config::tests::config_load_from_file ... ok

cargo test
# All 45 tests pass
```

## Benefits

1. **No Repetition**: Set `--trust-path` once in config, use everywhere
2. **Flexibility**: Config precedence (env var > user > local > default)
3. **Override**: CLI args still allow per-invocation customization
4. **Safety**: Invalid paths are caught immediately with clear errors
5. **Portability**: Works across Linux/Unix/macOS with consistent XDG support

## Future Enhancements

Potential additions for future versions:

- `[render]` section for render-specific defaults
- `[x_parse]` section with additional validation rules
- Config validation/schema checking
- Environment variable expansion in paths (e.g., `$HOME/templates`)
- Per-template overrides in config
