use heck::ToSnakeCase;

use crate::color::kitty::parse_kitty_theme;
use clap::Parser;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Parser, Debug, Clone)]
#[clap(about = "Generate a terminal theme from a kitty theme file")]
pub struct GenKittyArgs {
    /// Path to the kitty theme file
    pub kitty_file: PathBuf,
    /// Output file path (if not specified, prints to stdout)
    #[clap(short, long)]
    pub output: Option<PathBuf>,
    /// Do not overwrite existing files
    #[clap(long)]
    pub no_overwrite: bool,
}

pub fn run_gen_kitty(args: GenKittyArgs) -> Result<(), Box<dyn std::error::Error>> {
    let kitty_path = &args.kitty_file;

    if kitty_path.is_dir() {
        // Directory input: process all .conf files
        let output_dir = match &args.output {
            Some(p) => p.clone(),
            None => kitty_path.clone(),
        };

        // Check if output directory exists
        if !output_dir.exists() {
            return Err(
                format!("Output directory does not exist: {}", output_dir.display()).into(),
            );
        }

        if !output_dir.is_dir() {
            return Err(format!("Output path is not a directory: {}", output_dir.display()).into());
        }

        let entries = fs::read_dir(kitty_path)
            .map_err(|e| format!("Failed to read directory {}: {}", kitty_path.display(), e))?;

        for entry in entries {
            let entry = entry.map_err(|e| format!("Error reading directory entry: {}", e))?;
            let path = entry.path();

            if path.is_file()
                && path.extension().and_then(|s| s.to_str()) == Some("conf")
                && let Err(e) = process_file(&path, &output_dir, args.no_overwrite)
            {
                // Print error but continue processing other files
                eprintln!("SKIPPED converting {}: {}", path.display(), e);
            }
        }

        Ok(())
    } else if kitty_path.is_file() {
        // File input: parse and write to output file or stdout
        let theme = parse_kitty_theme(kitty_path)?;
        let json = serde_json::to_string_pretty(&theme)?;

        if let Some(output_path) = &args.output {
            if output_path.exists() && args.no_overwrite {
                return Err(format!(
                    "Output file already exists and --no-overwrite is set: {}",
                    output_path.display()
                )
                .into());
            }
            fs::write(output_path, json)?;
        } else {
            println!("{}", json);
        }

        Ok(())
    } else {
        Err(format!(
            "Path does not exist or is not a file/directory: {}",
            kitty_path.display()
        )
        .into())
    }
}

fn process_file(
    conf_path: &Path,
    output_dir: &Path,
    no_overwrite: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let theme = parse_kitty_theme(conf_path)?;

    let filename = conf_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Failed to extract filename")?;

    // snake_case the filename using hack
    let filename = filename.to_snake_case();

    let output_path = output_dir.join(format!("{}.json", filename));

    if output_path.exists() && no_overwrite {
        return Ok(());
    }

    let json = serde_json::to_string_pretty(&theme)?;
    fs::write(&output_path, json)?;

    Ok(())
}
