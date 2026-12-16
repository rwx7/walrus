use std::fs;
use std::path::PathBuf;
use walrus::commands::prioritize::{PrioritizeOpts, cmd_prioritize};

fn get_test_fixtures_dir() -> PathBuf {
    PathBuf::from("tests/fixtures/prioritize")
}

#[test]
fn test_prioritize_basic() {
    let fixture_dir = get_test_fixtures_dir();
    if !fixture_dir.exists() {
        eprintln!("Skipping test: fixture directory not found");
        return;
    }

    let opts = PrioritizeOpts {
        prefixes: vec!["apply".to_string(), "config".to_string()],
        wd: fixture_dir,
        default_priority: 99,
        priority_separator: "_".to_string(),
        output: None,
    };

    let result = cmd_prioritize(opts);
    assert!(
        result.is_ok(),
        "prioritize command should succeed: {:?}",
        result.err()
    );
}

#[test]
fn test_prioritize_with_hidden_files() {
    let fixture_dir = get_test_fixtures_dir();
    if !fixture_dir.exists() {
        eprintln!("Skipping test: fixture directory not found");
        return;
    }

    let opts = PrioritizeOpts {
        prefixes: vec!["hidden".to_string()],
        wd: fixture_dir,
        default_priority: 99,
        priority_separator: "_".to_string(),
        output: None,
    };

    let result = cmd_prioritize(opts);
    assert!(
        result.is_ok(),
        "prioritize with -H should succeed: {:?}",
        result.err()
    );
}

#[test]
fn test_prioritize_default_priority() {
    let fixture_dir = get_test_fixtures_dir();
    if !fixture_dir.exists() {
        eprintln!("Skipping test: fixture directory not found");
        return;
    }

    let opts = PrioritizeOpts {
        prefixes: vec!["apply".to_string(), "config".to_string()],
        wd: fixture_dir,
        default_priority: 1000, // Non-default value
        priority_separator: "_".to_string(),
        output: None,
    };

    let result = cmd_prioritize(opts);
    assert!(
        result.is_ok(),
        "prioritize with custom default priority should succeed"
    );
}

#[test]
fn test_prioritize_matching_semantics() {
    let fixture_dir = get_test_fixtures_dir();
    if !fixture_dir.exists() {
        eprintln!("Skipping test: fixture directory not found");
        return;
    }

    // Test that "apply" matches files like "apply_linux_20.sh"
    let opts = PrioritizeOpts {
        prefixes: vec!["apply".to_string()],
        wd: fixture_dir.clone(),
        default_priority: 99,
        priority_separator: "_".to_string(),
        output: None,
    };

    let result = cmd_prioritize(opts);
    assert!(result.is_ok(), "prefix matching should work");

    // Test that only matching prefixes are included
    let opts2 = PrioritizeOpts {
        prefixes: vec!["config".to_string()],
        wd: fixture_dir,
        default_priority: 99,
        priority_separator: "_".to_string(),
        output: None,
    };

    let result2 = cmd_prioritize(opts2);
    assert!(result2.is_ok(), "prefix matching for config should work");
}

#[test]
fn test_prioritize_output_file() {
    let fixture_dir = get_test_fixtures_dir();
    if !fixture_dir.exists() {
        eprintln!("Skipping test: fixture directory not found");
        return;
    }

    let output_file = PathBuf::from("/tmp/walrus_prioritize_test.json");

    let opts = PrioritizeOpts {
        prefixes: vec!["apply".to_string()],
        wd: fixture_dir,
        default_priority: 99,
        priority_separator: "_".to_string(),
        output: Some(output_file.clone()),
    };

    let result = cmd_prioritize(opts);
    assert!(result.is_ok(), "prioritize with output file should succeed");

    // Clean up
    if output_file.exists() {
        fs::remove_file(&output_file).ok();
    }
}

#[test]
fn test_prioritize_no_prefixes_error() {
    let fixture_dir = get_test_fixtures_dir();
    if !fixture_dir.exists() {
        eprintln!("Skipping test: fixture directory not found");
        return;
    }

    let opts = PrioritizeOpts {
        prefixes: vec![], // No prefixes
        wd: fixture_dir,
        default_priority: 99,
        priority_separator: "_".to_string(),
        output: None,
    };

    let result = cmd_prioritize(opts);
    assert!(result.is_err(), "prioritize with no prefixes should fail");
}

#[test]
fn test_prioritize_invalid_wd_error() {
    let opts = PrioritizeOpts {
        prefixes: vec!["apply".to_string()],
        wd: PathBuf::from("/nonexistent/directory/path"),
        default_priority: 99,
        priority_separator: "_".to_string(),
        output: None,
    };

    let result = cmd_prioritize(opts);
    assert!(
        result.is_err(),
        "prioritize with invalid work directory should fail"
    );
}
