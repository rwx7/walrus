use serde_json::Value;

/// Return the parsed `apple.json` embedded into the binary at compile time.
/// This expects `apple.json` to be located at the crate root (same directory as Cargo.toml).
pub fn apple_tokens() -> Value {
    // Embed the file contents at compile time and parse at runtime.
    // Using `env!("CARGO_MANIFEST_DIR")` ensures correct path when included from workspace.
    let s = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/assets/apple.json"
    ));
    serde_json::from_str(s).expect("Failed to parse embedded apple.json")
}
