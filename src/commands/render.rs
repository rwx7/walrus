//! Implementation of the `render` command for MiniJinja templates

use crate::config::Config;
use crate::render::context_filters::PathAllowlist;
use crate::render::template::{TemplateSource, render_with_allowlist};
use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::path::Path;

#[derive(Parser, Debug, Clone)]
#[clap(about = "Render MiniJinja templates")]
#[clap(long_about = r#"
Render MiniJinja templates with optional output redirection.

Examples:
  # Render template to stdout
  walrus render template.j2

  # Render template to file
  walrus render output.txt=template.j2

  # Render literal template string
  walrus render "str::Hello {{name}}!"

  # Render with trusted paths for x_parse filter
  walrus render --trust-path ./data --trust-path /opt/configs template.j2
"#)]
pub struct RenderArgs {
    /// Template arguments: OUTPUT=TEMPLATE or TEMPLATE (writes to STDOUT)
    #[clap(trailing_var_arg = true)]
    pub args: Vec<String>,

    /// Trust a file or directory for x_parse filter access (repeatable)
    #[clap(long, value_name = "PATH")]
    pub trust_path: Vec<String>,
}

pub fn run_render(args: RenderArgs, config: &Config) -> Result<()> {
    if args.args.is_empty() {
        anyhow::bail!("No templates specified.");
    }

    // `trailing_var_arg` stops clap from reading options after the first template, so a
    // misplaced option arrives here as a template name. Reject before rendering anything,
    // so a typo cannot leave a half-applied run.
    if let Some(opt) = args.args.iter().find(|arg| arg.starts_with("--")) {
        anyhow::bail!("Options must come before the template list, got '{opt}'");
    }

    // Set up path allowlist
    let allowlist = PathAllowlist::new();

    // First, add trusted paths from config file. A bad entry must not fail the run, but a
    // silent drop makes x_parse blame the template ("NOT TRUSTED — use --trust-path") when
    // the config is what is wrong, so name the ignored path.
    for path in &config.trusted_paths {
        if let Err(e) = allowlist.trust(path) {
            eprintln!("warning: ignoring trusted_path '{path}': {e}");
        }
    }

    // Then, add trusted paths from CLI arguments (these must succeed)
    for path in &args.trust_path {
        allowlist
            .trust(path)
            .map_err(|e| anyhow::anyhow!("Failed to trust path '{}': {}", path, e))?;
    }

    for arg in &args.args {
        // Split OUTPUT=TEMPLATE, except when:
        // - an inline source (`str::`, `yamlstr::`, ...) comes first: its body may contain
        //   `=` (keyword arguments), so the whole arg is the template;
        // - the whole arg names a path that exists, so `=` is part of a template file name
        //   (`a=b.j2`) and there is no output to split off.
        let split = arg
            .find('=')
            .filter(|eq| arg.find("::").is_none_or(|cc| cc > *eq) && !Path::new(arg).exists());

        let (output, template_file) = match split {
            // `=t.j2` names no output; treat it as the typo it is instead of an empty path
            Some(0) => anyhow::bail!("Missing output path before '=' in '{arg}'"),
            Some(eq) => {
                let (out, tpl) = arg.split_at(eq);
                (Some(out.to_string()), tpl[1..].to_string())
            }
            None => (None, arg.clone()),
        };

        let src = if let Some(stripped) = template_file.strip_prefix("str::") {
            TemplateSource::Literal(stripped.to_string())
        } else {
            TemplateSource::File(template_file.clone())
        };

        let rendered = render_with_allowlist(src, &allowlist)?;
        match output {
            Some(out) => {
                fs::write(&out, &rendered)
                    .with_context(|| format!("Failed to write output {}", out))?;
            }
            // print!, not println!: stdout has to hold the same bytes as the file output
            // above, so `walrus render t.j2 > out` matches `walrus render out=t.j2`
            None => print!("{rendered}"),
        }
    }
    Ok(())
}
