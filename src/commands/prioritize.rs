use anyhow::{Result, anyhow};
use clap::Parser;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

#[derive(Parser, Debug, Clone)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilePriority {
    pub priority: i32,
    pub prefix: String,
    pub filename: String,
    pub abs_dir: String,
    pub mode: String,
}

pub fn cmd_prioritize(opts: PrioritizeOpts) -> Result<()> {
    // Validate priority separator
    if !matches!(opts.priority_separator.as_str(), "_" | "-") {
        return Err(anyhow!(
            "Invalid priority separator '{}'. Must be '_' or '-'",
            opts.priority_separator
        ));
    }

    let wd = std::fs::canonicalize(&opts.wd)
        .map_err(|e| anyhow!("Failed to canonicalize work directory {:?}: {}", opts.wd, e))?;

    if !wd.is_dir() {
        return Err(anyhow!("Work directory {:?} is not a directory", wd));
    }

    if opts.prefixes.is_empty() {
        return Err(anyhow!("At least one PREFIX must be provided"));
    }

    // Collect files from top-level subdirectories only using fast fs::read_dir
    let mut all_files = Vec::new();

    match fs::read_dir(&wd) {
        Ok(entries) => {
            for entry_result in entries {
                let entry =
                    entry_result.map_err(|e| anyhow!("Failed to read directory entry: {}", e))?;
                let subdir_path = entry.path();

                // Only process directories
                if !subdir_path.is_dir() {
                    continue;
                }

                // Read files in subdirectory
                if let Ok(sub_entries) = fs::read_dir(&subdir_path) {
                    for sub_entry_result in sub_entries {
                        if let Ok(sub_entry) = sub_entry_result {
                            let file_path = sub_entry.path();

                            // Only process files
                            if !file_path.is_file() {
                                continue;
                            }

                            let file_name = match file_path.file_name() {
                                Some(n) => n.to_string_lossy().to_string(),
                                None => continue,
                            };

                            // Parse filename
                            if let Some((prefix, priority)) = parse_filename(
                                &file_name,
                                opts.default_priority,
                                &opts.priority_separator,
                            ) {
                                // Check if parsed prefix matches any provided PREFIX
                                let mut matches = false;
                                for provided_prefix in &opts.prefixes {
                                    if prefix_matches(&prefix, provided_prefix) {
                                        matches = true;
                                        break;
                                    }
                                }

                                if matches {
                                    let abs_dir = subdir_path.to_string_lossy().to_string();
                                    let mode_str = get_file_mode(&file_path);

                                    all_files.push(FilePriority {
                                        priority,
                                        prefix,
                                        filename: file_name,
                                        abs_dir,
                                        mode: mode_str,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        Err(e) => return Err(anyhow!("Failed to read work directory {:?}: {}", wd, e)),
    }

    // Group by prefix
    let mut grouped: HashMap<String, Vec<FilePriority>> = HashMap::new();
    for file in all_files {
        grouped
            .entry(file.prefix.clone())
            .or_insert_with(Vec::new)
            .push(file);
    }

    // Sort each group by priority ASC, then filename, then abs_dir
    for files in grouped.values_mut() {
        files.sort_by(|a, b| {
            a.priority
                .cmp(&b.priority)
                .then_with(|| a.filename.cmp(&b.filename))
                .then_with(|| a.abs_dir.cmp(&b.abs_dir))
        });
    }

    // Serialize to JSON
    let json_str = serde_json::to_string_pretty(&grouped)
        .map_err(|e| anyhow!("Failed to serialize JSON: {}", e))?;

    // Write output
    if let Some(output_path) = opts.output {
        let temp_path = output_path.with_extension("tmp");
        fs::write(&temp_path, &json_str)
            .map_err(|e| anyhow!("Failed to write temp file {:?}: {}", temp_path, e))?;
        fs::rename(&temp_path, &output_path)
            .map_err(|e| anyhow!("Failed to rename temp file to {:?}: {}", output_path, e))?;
    } else {
        // Print to stdout
        println!("{}", json_str);
    }

    Ok(())
}

/// Parse a filename and extract prefix and priority.
/// Returns (prefix, priority) or None if the file doesn't match the pattern.
/// The separator parameter determines whether to look for `_<digits>` or `-<digits>`.
fn parse_filename(filename: &str, default_priority: i32, separator: &str) -> Option<(String, i32)> {
    // Get the base (everything before first dot, or entire filename if no dot)
    let base = if let Some(dot_pos) = filename.find('.') {
        &filename[..dot_pos]
    } else {
        filename
    };

    if base.is_empty() {
        return None;
    }

    // Ignore files where base is only digits (ambiguous)
    if base.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    // Build the pattern dynamically based on separator
    let pattern = format!(r"{}(\d+)$", regex::escape(separator));
    let priority_re = Regex::new(&pattern).ok()?;

    if let Some(caps) = priority_re.captures(base) {
        let priority_str = caps.get(1)?.as_str();
        let priority: i32 = priority_str.parse().ok()?;
        let prefix_end = caps.get(1).unwrap().start() - separator.len();
        let prefix = &base[..prefix_end];
        Some((prefix.to_string(), priority))
    } else {
        // No priority suffix; use default
        Some((base.to_string(), default_priority))
    }
}

/// Check if a parsed file prefix matches a provided PREFIX.
/// Match if parsed_prefix starts with provided_prefix and the next char is _ or - or uppercase.
fn prefix_matches(parsed_prefix: &str, provided_prefix: &str) -> bool {
    if parsed_prefix == provided_prefix {
        return true;
    }
    if parsed_prefix.starts_with(provided_prefix) {
        // Check boundary: next char should be _, -, or uppercase
        if let Some(next_char) = parsed_prefix.chars().nth(provided_prefix.len()) {
            matches!(next_char, '_' | '-' | 'A'..='Z')
        } else {
            true
        }
    } else {
        false
    }
}

/// Check if a file mode is readable by examining its permissions.
fn get_file_mode(path: &Path) -> String {
    match fs::metadata(path) {
        Ok(metadata) => {
            let mode = metadata.permissions().mode();
            format!("0o{:o}", mode)
        }
        Err(_) => {
            // Fallback on error
            "0o644".to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_filename_with_priority() {
        assert_eq!(
            parse_filename("apply_100.sh", 99, "_"),
            Some(("apply".to_string(), 100))
        );
    }

    #[test]
    fn test_parse_filename_no_priority() {
        assert_eq!(
            parse_filename("apply.sh", 99, "_"),
            Some(("apply".to_string(), 99))
        );
    }

    #[test]
    fn test_parse_filename_multiple_underscores() {
        assert_eq!(
            parse_filename("apply_linux_20.sh", 99, "_"),
            Some(("apply_linux".to_string(), 20))
        );
    }

    #[test]
    fn test_parse_filename_no_extension() {
        assert_eq!(
            parse_filename("apply_100", 99, "_"),
            Some(("apply".to_string(), 100))
        );
    }

    #[test]
    fn test_parse_filename_no_extension_no_priority() {
        assert_eq!(
            parse_filename("apply", 99, "_"),
            Some(("apply".to_string(), 99))
        );
    }

    #[test]
    fn test_parse_filename_no_underscore() {
        // Files that are all digits are ignored (ambiguous)
        assert_eq!(parse_filename("123.sh", 99, "_"), None);
    }

    #[test]
    fn test_parse_filename_leading_zero() {
        assert_eq!(
            parse_filename("apply_001.sh", 99, "_"),
            Some(("apply".to_string(), 1))
        );
    }

    #[test]
    fn test_parse_filename_with_dash_separator() {
        assert_eq!(
            parse_filename("_env-10.sh", 99, "-"),
            Some(("_env".to_string(), 10))
        );
    }

    #[test]
    fn test_parse_filename_dash_multiple() {
        assert_eq!(
            parse_filename("apply-linux-20.sh", 99, "-"),
            Some(("apply-linux".to_string(), 20))
        );
    }

    #[test]
    fn test_prefix_matches_exact() {
        assert!(prefix_matches("apply", "apply"));
    }

    #[test]
    fn test_prefix_matches_underscore() {
        assert!(prefix_matches("apply_linux", "apply"));
    }

    #[test]
    fn test_prefix_matches_uppercase() {
        assert!(prefix_matches("applyExtra", "apply"));
    }

    #[test]
    fn test_prefix_matches_kebab() {
        assert!(prefix_matches("apply-extra", "apply"));
    }

    #[test]
    fn test_prefix_no_match() {
        assert!(!prefix_matches("apple", "apply"));
    }

    #[test]
    fn test_mode_formatting() {
        // Just check that the format is correct (we can't easily test actual permissions)
        let mode_str = format!("0o{:o}", 0o755);
        assert_eq!(mode_str, "0o755");
    }
}
