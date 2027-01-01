// base-only build: items used solely by wallpaper-gated commands

#![cfg_attr(not(feature = "wallpaper"), allow(dead_code))]
use anyhow::{Context, Result};
use shellexpand;
use std::process::Command;

// os_expand filter implementation
/// Expand shell-like paths:
/// - `~` -> `$HOME`
/// - `~/path` -> `$HOME/path`
/// - `~name` (no `/`) is left unchanged
pub fn expand(path: &str) -> String {
    match shellexpand::full(path) {
        Ok(cow) => cow.into_owned(),
        Err(_) => path.to_string(),
    }
}

/// Run a system command and ensure it completes successfully.
/// # Arguments
/// * `args` - A slice of command arguments, where the first element is the command name.
#[allow(dead_code)]
pub fn run_cmd(args: &[&str]) -> Result<()> {
    let status = Command::new(args[0])
        .args(&args[1..])
        .status()
        .context("Failed to execute command")?;
    if !status.success() {
        return Err(anyhow::anyhow!("Command failed: {:?}", args));
    }
    Ok(())
}

// newline-delimted list of commands to run, with comments and blank lines ignored
// strategy: return_index | return_value | exec_value
// header: key, value, description
// key, value, description ...
