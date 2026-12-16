use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

#[test]
fn test_gen_kitty_single_file() {
    let test_file = PathBuf::from("tests/fixtures/kitty/GitHub_Dark.conf");
    assert!(
        test_file.exists(),
        "Test fixture {} not found",
        test_file.display()
    );

    // Parse the file
    let theme = walrus::color::kitty::parse_kitty_theme(&test_file)
        .expect("Failed to parse GitHub_Dark.conf");

    // Verify basic required fields are present
    assert!(!format!("{:?}", theme.background).is_empty());
    assert!(!format!("{:?}", theme.background_fg).is_empty());
    assert_eq!(theme.colors.len(), 16, "Should have 16 colors");

    // Verify ANSI colors are present
    assert!(!format!("{:?}", theme.ansi.black).is_empty());
    assert!(!format!("{:?}", theme.ansi.red).is_empty());
    assert!(!format!("{:?}", theme.ansi.white).is_empty());

    // Verify tab colors are parsed
    assert!(theme.active_tab.is_some(), "GitHub_Dark has tab colors");
    assert!(
        theme.active_tab_fg.is_some(),
        "GitHub_Dark has tab foreground"
    );
    assert!(theme.inactive_tab.is_some(), "GitHub_Dark has inactive tab");
    assert!(
        theme.inactive_tab_fg.is_some(),
        "GitHub_Dark has inactive tab foreground"
    );
}

#[test]
fn test_gen_kitty_serialize_to_json() {
    let test_file = PathBuf::from("tests/fixtures/kitty/GitHub_Dark.conf");
    let theme = walrus::color::kitty::parse_kitty_theme(&test_file)
        .expect("Failed to parse GitHub_Dark.conf");

    // Serialize to JSON
    let json = serde_json::to_string_pretty(&theme).expect("Failed to serialize");

    // Verify JSON structure
    assert!(
        json.contains("background"),
        "JSON should contain background"
    );
    assert!(
        json.contains("background_fg"),
        "JSON should contain background_fg"
    );
    assert!(json.contains("ansi"), "JSON should contain ansi");
    assert!(json.contains("colors"), "JSON should contain colors array");
    assert!(
        json.contains("active_tab"),
        "JSON should contain active_tab"
    );
    assert!(
        json.contains("inactive_tab"),
        "JSON should contain inactive_tab"
    );

    // Verify it's valid JSON
    let _: serde_json::Value = serde_json::from_str(&json).expect("JSON should be valid");
}

#[test]
fn test_gen_kitty_github_light() {
    let test_file = PathBuf::from("tests/fixtures/kitty/GitHub_Light.conf");
    if !test_file.exists() {
        eprintln!("Skipping: {} not found", test_file.display());
        return;
    }

    let theme = walrus::color::kitty::parse_kitty_theme(&test_file)
        .expect("Failed to parse GitHub_Light.conf");

    assert_eq!(theme.colors.len(), 16);
    // Tab colors may be present
    let _json = serde_json::to_string_pretty(&theme).expect("Failed to serialize");
}

#[test]
fn test_gen_kitty_directory_processing() {
    let input_dir = PathBuf::from("tests/fixtures/kitty");
    if !input_dir.exists() {
        eprintln!("Skipping: {} not found", input_dir.display());
        return;
    }

    let temp_dir = TempDir::new().expect("Failed to create temp dir");
    let output_dir = temp_dir.path();

    // Process each .conf file in the input directory
    let entries = fs::read_dir(&input_dir).expect("Failed to read directory");
    let mut processed = 0;

    for entry in entries {
        let entry = entry.expect("Failed to read entry");
        let path = entry.path();

        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("conf") {
            let theme = walrus::color::kitty::parse_kitty_theme(&path)
                .unwrap_or_else(|_| panic!("Failed to parse {:?}", path));

            let json = serde_json::to_string_pretty(&theme).expect("Failed to serialize");

            let filename = path
                .file_stem()
                .and_then(|s| s.to_str())
                .expect("Failed to extract filename");

            let output_file = output_dir.join(format!("{}.json", filename));
            fs::write(&output_file, json).expect("Failed to write output file");

            assert!(output_file.exists(), "Output file should be created");
            processed += 1;
        }
    }

    assert!(processed > 0, "Should have processed at least one file");

    // Verify output files exist
    let output_entries = fs::read_dir(output_dir).expect("Failed to read output dir");
    let json_count = output_entries
        .filter(|e| {
            e.as_ref()
                .map(|en| en.path().extension().and_then(|s| s.to_str()) == Some("json"))
                .unwrap_or(false)
        })
        .count();

    assert_eq!(json_count, processed, "Should have created JSON files");
}

#[test]
fn test_gen_kitty_invalid_file() {
    let invalid_file = PathBuf::from("/nonexistent/file.conf");
    let result = walrus::color::kitty::parse_kitty_theme(&invalid_file);
    assert!(result.is_err(), "Should error on nonexistent file");
}

#[test]
fn test_gen_kitty_json_hex_format() {
    let test_file = PathBuf::from("tests/fixtures/kitty/GitHub_Dark.conf");
    let theme = walrus::color::kitty::parse_kitty_theme(&test_file).expect("Failed to parse");

    let json = serde_json::to_string_pretty(&theme).expect("Failed to serialize");
    let obj: serde_json::Value = serde_json::from_str(&json).expect("Valid JSON");

    // Check that color fields are hex strings
    assert!(
        obj["background"].is_string(),
        "background should be a hex string"
    );
    assert!(
        obj["background_fg"].is_string(),
        "background_fg should be a hex string"
    );

    // Verify hex format
    if let Some(bg) = obj["background"].as_str() {
        assert!(bg.starts_with("#"), "Hex color should start with #");
        assert_eq!(bg.len(), 7, "Hex color should be #rrggbb (7 chars)");
    }
}
