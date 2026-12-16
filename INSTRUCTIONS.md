# INSTRUCTIONS.md

## Overview

This project is a Rust CLI tool for color analysis and manipulation. It supports color themes and schemes, and can validate color data against a JSON Schema.

## Usage

### Building

```sh
cargo build --release
```

Feature-gated builds (`default` = render, merge, print; the pixel stack is only built with `wallpaper`):

```sh
# + airo, metasize, avg-color, quantize, gen-material, gen-kitty, gen-apple (image, libblur, resvg, imagequant)
cargo build --release --no-default-features --features wallpaper
# + prioritize (regex only)
cargo build --release --no-default-features --features dotfiles
cargo build --release --features walrus-full   # everything
```

### Running

```sh
cargo run -- <command> [options]
```

Example for avgcolor:

```sh
cargo run -- avgcolor --input <image_path> --area <name,x,y,w,h>
```

Example for merge:

```sh
# Merge two sources into a template and print to stdout
cargo run -- merge a=file.json b=yamlstr:'{}' '{A: $a, B: $b}'

# Merge and write to output.json
cargo run -- merge --output output.json a=file.json b=yamlstr:'{}' '{A: $a, B: $b}'
```

### Testing

```sh
cargo test
```

## Color Schemes

- Supports Base24 and custom color themes.
- Color data can be provided in JSON or YAML format.
- For YAML files, add a `$schema` key at the top to enable JSON Schema validation in VS Code.

Example YAML:

```yaml
$schema: ./artifacts/homebase_schema.json
base00: "#181818"
base01: "#282828"
# ...more colors...
```

## JSON Schema Validation

- The schema is located at `artifacts/homebase_schema.json`.
- Data files should conform to this schema for validation and autocompletion in editors.

## Contributing

- Add new commands in `src/commands/`.
- Update documentation and schema as needed.
- Follow Rust best practices and use `anyhow::Result` for error handling.

## Resources

- [Cargo.toml](Cargo.toml): Project dependencies and metadata.
- [src/main.rs](src/main.rs): Main entry point.
- [artifacts/homebase_schema.json](artifacts/homebase_schema.json): JSON Schema for color data.
