use anyhow::Context;
use minijinja::Environment;
use std::fs;

use crate::render::context_filters::{self, PathAllowlist};
use crate::render::hct_filters;
use crate::render::lang_filters;
use crate::render::math_filters;
use crate::render::os_filters;
use crate::render::string_filters;

/// Render a template string with default (unrestricted) allowlist.
#[allow(dead_code)]
pub fn render(template_str: impl Into<TemplateSource>) -> anyhow::Result<String> {
    render_with_allowlist(template_str.into(), &PathAllowlist::new())
}

pub enum TemplateSource {
    File(String),
    Literal(String),
}

impl From<&str> for TemplateSource {
    fn from(s: &str) -> Self {
        TemplateSource::Literal(s.to_string())
    }
}

/// Render a template string with a custom path allowlist for x_parse filter.
pub fn render_with_allowlist(
    src: TemplateSource,
    allowlist: &PathAllowlist,
) -> anyhow::Result<String> {
    let mut env = Environment::new();
    // render output must match the template file byte-for-byte (homebase
    // writes these outputs as executable scripts)
    env.set_keep_trailing_newline(true);
    context_filters::register_filters_with_allowlist(&mut env, allowlist);
    hct_filters::register_filters(&mut env);
    lang_filters::register_filters(&mut env);
    math_filters::register_filters(&mut env);
    os_filters::register_filters(&mut env);
    string_filters::register_filters(&mut env);

    let (text, template_file) = match src {
        TemplateSource::File(path) => {
            let content = fs::read_to_string(&path)
                .with_context(|| format!("Failed to read template {}", path))?;

            // resolve path
            let abs_path = std::fs::canonicalize(&path)
                .with_context(|| format!("Failed to resolve template path '{}'", path))?;
            let wd = abs_path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| std::path::PathBuf::from("."));

            env.set_loader(minijinja::path_loader(&wd));
            (content, path)
        }
        TemplateSource::Literal(content) => (content, "<string>".to_string()),
    };

    let tmpl = env.template_from_str(&text)?;
    match tmpl.render(minijinja::context! {}) {
        Ok(s) => Ok(s),
        Err(e) => {
            // MiniJinja knows the line the expression failed on
            let line_num = e.line().unwrap_or(1);

            let lines: Vec<&str> = text.lines().collect();
            // An error inside an `{% extends %}` block carries the base template's line,
            // which can be past the end of the file we have here — clamp so that
            // reporting an error can never panic (release builds use panic = "abort").
            let end = (line_num + 2).min(lines.len());
            let start = line_num.saturating_sub(3).min(end);
            let context = lines[start..end]
                .iter()
                .enumerate()
                .map(|(i, line)| format!("{:3}: {}", start + i + 1, line))
                .collect::<Vec<_>>()
                .join("\n");

            Err(anyhow::anyhow!(
                "Failed to render template '{}': {}\nContext around line {}:\n{}",
                template_file,
                e,
                line_num,
                context
            ))
        }
    }
}
