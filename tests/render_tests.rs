//! Integration tests for the `render` command and template filters

use std::fs;
use std::process::Command;

// The user's own ~/.config/walrus/config.jsonc is always merged into the config, and a
// trusted_paths entry in it that does not resolve on this machine is reported as a
// `warning:` line. These tests do not exercise trust, so drop warnings before handing
// stderr to the assertions.
fn without_warnings(stderr: &str) -> String {
    stderr
        .lines()
        .filter(|line| !line.starts_with("warning:"))
        .collect::<Vec<_>>()
        .join("\n")
}

// Helper to run the CLI and capture output
fn run_render(args: &[&str]) -> (i32, String, String) {
    let bin = format!("{}/target/debug/walrus", env!("CARGO_MANIFEST_DIR"));
    let output = Command::new(bin)
        .arg("render")
        .args(args)
        .output()
        .expect("failed to run render command");
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = without_warnings(&String::from_utf8_lossy(&output.stderr));
    (output.status.code().unwrap_or(-1), stdout, stderr)
}

#[test]
fn test_render_stdout_basic_template() {
    // Create a simple template file
    let template = "Hello, {{ name }}!";
    fs::write("test_template.j2", template).unwrap();
    let (code, stdout, stderr) = run_render(&["test_template.j2"]);
    assert_eq!(code, 0);
    // exact bytes: the template has no trailing newline, so stdout gets none either
    assert_eq!(stdout, "Hello, !");
    assert!(stderr.is_empty());
    fs::remove_file("test_template.j2").unwrap();
}

#[test]
fn test_render_output_file() {
    let template = "{{ 2 + 2 }}";
    fs::write("math.j2", template).unwrap();
    let (code, _stdout, stderr) = run_render(&["result.txt=math.j2"]);
    assert_eq!(code, 0);
    let result = fs::read_to_string("result.txt").unwrap();
    assert!(result.trim() == "4");
    assert!(stderr.is_empty());
    fs::remove_file("math.j2").unwrap();
    fs::remove_file("result.txt").unwrap();
}

#[test]
fn test_render_output_file_keeps_trailing_newline() {
    // keep_trailing_newline: file output must be byte-faithful to the
    // template (homebase writes generated scripts this way).
    fs::write("trailing.j2", "line\n").unwrap();
    let (code, _stdout, stderr) = run_render(&["trailing_out.txt=trailing.j2"]);
    assert_eq!(code, 0);
    assert_eq!(fs::read_to_string("trailing_out.txt").unwrap(), "line\n");
    assert!(stderr.is_empty());
    fs::remove_file("trailing.j2").unwrap();
    fs::remove_file("trailing_out.txt").unwrap();
}

#[test]
fn test_render_stdout_matches_file_output_byte_for_byte() {
    // `walrus render t.j2 > out` has to produce what `walrus render out=t.j2` produces:
    // homebase diffs generated files, so one extra newline is a phantom change forever.
    fs::write("faithful.j2", "line\n").unwrap();
    let (code, stdout, stderr) = run_render(&["faithful.j2"]);
    assert_eq!(code, 0, "got: {stderr}");
    let (code, _stdout, stderr) = run_render(&["faithful_out.txt=faithful.j2"]);
    assert_eq!(code, 0, "got: {stderr}");
    assert_eq!(stdout, fs::read_to_string("faithful_out.txt").unwrap());
    fs::remove_file("faithful.j2").unwrap();
    fs::remove_file("faithful_out.txt").unwrap();
}

#[test]
fn test_template_filename_containing_equals_is_not_split_into_output_and_template() {
    // `a=b.j2` is one template name, not OUTPUT=TEMPLATE. Splitting it renders `b.j2`
    // instead and leaves a stray file called `a`.
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a=b.j2"), "X").unwrap();
    fs::write(dir.path().join("b.j2"), "WRONG").unwrap();
    let (code, stdout, stderr) = run_render_at(dir.path(), &["a=b.j2"]);
    assert_eq!(code, 0, "got: {stderr}");
    assert_eq!(stdout, "X");
    assert!(
        !dir.path().join("a").exists(),
        "stray output file was written"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("b.j2")).unwrap(),
        "WRONG"
    );
}

#[test]
fn test_option_after_the_template_list_is_rejected_before_rendering() {
    // trailing_var_arg hands `--trust-path` to us as a template name; nothing may be
    // rendered before the mistake is reported.
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("t.j2"), "hi").unwrap();
    let (code, stdout, stderr) = run_render_at(dir.path(), &["t.j2", "--trust-path", "."]);
    assert_ne!(code, 0);
    assert!(stdout.is_empty(), "rendered before reporting: {stdout}");
    assert!(stderr.contains("before the template list"), "got: {stderr}");
}

#[test]
fn test_bad_trusted_paths_entry_in_config_is_reported_as_a_warning() {
    // A config typo must not fail the run, and must not stay silent either: the x_parse
    // error tells the user to pass --trust-path, which is not what is wrong here.
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("cfg.json"),
        r#"{"trusted_paths": ["/walrus/nope"]}"#,
    )
    .unwrap();
    fs::write(dir.path().join("t.j2"), "hi").unwrap();
    let (code, stdout, stderr) = run_render_at(dir.path(), &["--config", "cfg.json", "t.j2"]);
    assert_eq!(code, 0, "got: {stderr}");
    assert_eq!(stdout, "hi");
    assert!(
        stderr.contains("warning: ignoring trusted_path '/walrus/nope'"),
        "got: {stderr}"
    );
}

#[test]
fn test_o_expand_filter() {
    let template = "{{ '~/foo/bar' | o_expand }}";
    fs::write("expand.j2", template).unwrap();
    let (code, stdout, stderr) = run_render(&["expand.j2"]);
    assert_eq!(code, 0);
    let home = std::env::var("HOME").unwrap_or_default();
    let expected_path = format!("{}/foo/bar", home);
    assert!(stdout.contains(&expected_path));
    assert!(stdout.contains("foo/bar"));
    assert!(stderr.is_empty());
    fs::remove_file("expand.j2").unwrap();
}

#[test]
fn test_o_env_filter_present() {
    let template = "{{ 'HOME' | o_env }}";
    fs::write("osenv.j2", template).unwrap();
    let (code, stdout, stderr) = run_render(&["osenv.j2"]);
    assert_eq!(code, 0);
    let home = std::env::var("HOME").unwrap_or_default();
    assert!(stdout.contains(&home));
    assert!(stderr.is_empty());
    fs::remove_file("osenv.j2").unwrap();
}

#[test]
fn test_o_env_filter_missing() {
    let key = "walrus_TEST_NONEXISTENT_VAR_12345";
    // assume it's not set for the test; do not modify environment
    let template = format!("{{{{ '{}' | o_env }}}}", key);
    fs::write("osenv_missing.j2", &template).unwrap();
    let (code, stdout, stderr) = run_render(&["osenv_missing.j2"]);
    assert_eq!(code, 0);
    // missing env var should render as empty (None -> empty)
    assert!(stdout.trim().is_empty());
    assert!(stderr.is_empty());
    fs::remove_file("osenv_missing.j2").unwrap();
}

#[test]
fn test_o_tildify_filter_home() {
    let home = std::env::var("HOME").unwrap_or_default();
    let template = format!("{{{{ '{}' | o_tildify }}}}", home);
    fs::write("tildify.j2", &template).unwrap();
    let (code, stdout, stderr) = run_render(&["tildify.j2"]);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "~");
    assert!(stderr.is_empty());
    fs::remove_file("tildify.j2").unwrap();
}

#[test]
fn test_o_tildify_filter_nonexistent_under_home() {
    // Regression: an output path that does not exist yet must still tildify.
    let home = std::env::var("HOME").unwrap_or_default();
    let template = format!("{{{{ '{home}/walrus_missing_out/colors.toml' | o_tildify }}}}");
    fs::write("tildify_missing.j2", &template).unwrap();
    let (code, stdout, stderr) = run_render(&["tildify_missing.j2"]);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "~/walrus_missing_out/colors.toml");
    assert!(stderr.is_empty());
    fs::remove_file("tildify_missing.j2").unwrap();
}

#[test]
fn test_o_tildify_filter_outside_home() {
    // /tmp exists but is not under HOME, so it is returned unchanged.
    let template = "{{ '/tmp' | o_tildify }}";
    fs::write("tildify_out.j2", template).unwrap();
    let (code, stdout, stderr) = run_render(&["tildify_out.j2"]);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "/tmp");
    assert!(stderr.is_empty());
    fs::remove_file("tildify_out.j2").unwrap();
}

#[test]
fn test_o_relhome_filter_under_home() {
    let home = std::env::var("HOME").unwrap_or_default();
    if home.is_empty() {
        return;
    }
    let template = format!("{{{{ '{home}/dotfiles' | o_relhome }}}}");
    fs::write("relhome.j2", &template).unwrap();
    let (code, stdout, stderr) = run_render(&["relhome.j2"]);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "dotfiles");
    assert!(stderr.is_empty());
    fs::remove_file("relhome.j2").unwrap();
}

#[test]
fn test_o_relhome_filter_home_itself() {
    let home = std::env::var("HOME").unwrap_or_default();
    if home.is_empty() {
        return;
    }
    let template = format!("{{{{ '{home}' | o_relhome }}}}");
    fs::write("relhome_self.j2", &template).unwrap();
    let (code, stdout, stderr) = run_render(&["relhome_self.j2"]);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), ".");
    assert!(stderr.is_empty());
    fs::remove_file("relhome_self.j2").unwrap();
}

#[test]
fn test_o_relhome_filter_outside_home() {
    let template = "{{ '/opt/configs' | o_relhome }}";
    fs::write("relhome_out.j2", template).unwrap();
    let (code, stdout, stderr) = run_render(&["relhome_out.j2"]);
    assert_eq!(code, 0);
    assert_eq!(stdout.trim(), "/opt/configs");
    assert!(stderr.is_empty());
    fs::remove_file("relhome_out.j2").unwrap();
}

#[test]
fn test_yamlstr_source_spec() {
    let template = "{{ source }}";
    fs::write("inline.j2", template).unwrap();
    // Pass SOURCE_SPEC as an environment variable or argument if supported
    // This is a placeholder for actual SOURCE_SPEC usage
    let (code, _stdout, stderr) = run_render(&["inline.j2"]);
    assert_eq!(code, 0);
    assert!(stderr.is_empty());
    fs::remove_file("inline.j2").unwrap();
}

#[test]
fn test_render_literal_string_template() {
    // Render a template provided as a literal string via str:: prefix
    let (code, stdout, stderr) = run_render(&["str::{% set base = 9 %}{{ base }}"]);
    assert_eq!(code, 0);
    assert!(stdout.trim() == "9");
    assert!(stderr.is_empty());
}

#[test]
fn test_error_handling_invalid_template() {
    let template = "{{ invalid | not_a_filter }}";
    fs::write("bad.j2", template).unwrap();
    let (code, _stdout, stderr) = run_render(&["bad.j2"]);
    assert_ne!(code, 0);
    assert!(stderr.contains("error") || stderr.contains("not_a_filter"));
    fs::remove_file("bad.j2").unwrap();
}

#[test]
fn test_pipe_precedence_m_add() {
    // Pipe operator has lower precedence than *, so this is parsed as:
    // 2 * (3 | m_add(4)) = 2 * 7 = 14, NOT (2 * 3) | m_add(4) = 6 + 4 = 10
    let template = "{{ 2 * 3 | m_add(4) }}";
    fs::write("precedence_add.j2", template).unwrap();
    let (code, stdout, stderr) = run_render(&["precedence_add.j2"]);
    assert_eq!(code, 0);
    assert!(stdout.trim() == "14.0"); // 2 * (3 + 4) = 14, not (2 * 3) + 4 = 10
    assert!(stderr.is_empty());
    fs::remove_file("precedence_add.j2").unwrap();
}

#[test]
fn test_pipe_precedence_m_sub() {
    // Pipe operator has lower precedence than *, so this is parsed as:
    // 4 * (6 | m_sub(2)) = 4 * 4 = 16, NOT (4 * 6) | m_sub(2) = 24 - 2 = 22
    let template = "{{ 4 * 6 | m_sub(2) }}";
    fs::write("precedence_sub.j2", template).unwrap();
    let (code, stdout, stderr) = run_render(&["precedence_sub.j2"]);
    assert_eq!(code, 0);
    assert!(stdout.trim() == "16.0"); // 4 * (6 - 2) = 16, not (4 * 6) - 2 = 22
    assert!(stderr.is_empty());
    fs::remove_file("precedence_sub.j2").unwrap();
}

#[test]
fn test_pipe_precedence_m_mul() {
    // Pipe operator has lower precedence than +, so this is parsed as:
    // 1 + (2 | m_mul(3)) = 1 + 6 = 7, NOT (1 + 2) | m_mul(3) = 3 * 3 = 9
    let template = "{{ 1 + 2 | m_mul(3) }}";
    fs::write("precedence_mul.j2", template).unwrap();
    let (code, stdout, stderr) = run_render(&["precedence_mul.j2"]);
    assert_eq!(code, 0);
    assert!(stdout.trim() == "7.0"); // 1 + (2 * 3) = 7, not (1 + 2) * 3 = 9
    assert!(stderr.is_empty());
    fs::remove_file("precedence_mul.j2").unwrap();
}

#[test]
fn test_pipe_precedence_m_div() {
    // Pipe operator has lower precedence than +, so this is parsed as:
    // 2 + (8 | m_div(4)) = 2 + 2 = 4, NOT (2 + 8) | m_div(4) = 10 / 4 = 2.5
    let template = "{{ 2 + 8 | m_div(4) }}";
    fs::write("precedence_div.j2", template).unwrap();
    let (code, stdout, stderr) = run_render(&["precedence_div.j2"]);
    assert_eq!(code, 0);
    assert!(stdout.trim() == "4.0"); // 2 + (8 / 4) = 4, not (2 + 8) / 4 = 2.5
    assert!(stderr.is_empty());
    fs::remove_file("precedence_div.j2").unwrap();
}

#[test]
fn test_pipe_precedence_correct_usage() {
    // To get the expected behavior, use parentheses to group the arithmetic first
    let template = "{{ (2 * 3) | m_add(4) }}";
    fs::write("precedence_correct.j2", template).unwrap();
    let (code, stdout, stderr) = run_render(&["precedence_correct.j2"]);
    assert_eq!(code, 0);
    assert!(stdout.trim() == "10.0"); // (2 * 3) + 4 = 10
    assert!(stderr.is_empty());
    fs::remove_file("precedence_correct.j2").unwrap();
}

#[test]
fn render_reports_the_line_that_failed() {
    // m_add with no second argument fails; the pin is the line number in the report
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.j2");
    std::fs::write(&bad, "line1\nline2\nline3\nline4\n{{ 1 | m_add }}\n").unwrap();
    let output = Command::new(format!(
        "{}/target/debug/walrus",
        env!("CARGO_MANIFEST_DIR")
    ))
    .args(["render", "bad.j2"])
    .current_dir(dir.path())
    .output()
    .unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("Context around line 5"), "got: {err}");
}

fn run_render_at(cwd: &std::path::Path, args: &[&str]) -> (i32, String, String) {
    let output = Command::new(format!(
        "{}/target/debug/walrus",
        env!("CARGO_MANIFEST_DIR")
    ))
    .arg("render")
    .args(args)
    .current_dir(cwd)
    .output()
    .expect("failed to run render command");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn render_reports_an_error_in_an_extended_base_without_panicking() {
    // `{% extends %}` reports the base template's line number, which is past the end of
    // the one-line child. The reporter must clamp: release builds panic = "abort", so a
    // slice past the end would be an abort instead of an error message.
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("child.j2"), "{% extends \"base.j2\" %}\n").unwrap();
    let base = [
        "{# filler #}",
        "{# filler #}",
        "{{ '#488A9B' | c_set_alpha }}",
    ]
    .join("\n");
    fs::write(dir.path().join("base.j2"), base).unwrap();
    let (code, _stdout, stderr) = run_render_at(dir.path(), &["child.j2"]);
    assert_ne!(code, 0);
    assert!(!stderr.contains("panicked"), "got: {stderr}");
    assert!(stderr.contains("arg alpha"), "got: {stderr}");
}

#[test]
fn x_parse_reads_a_relative_path_against_the_process_cwd() {
    // homebase runs `_apply.sh` with the cwd set to the package dir and passes an
    // absolute template path, so the cwd — not the template's directory — is where a
    // relative x_parse path resolves. The trust check uses the same resolution.
    let data = tempfile::tempdir().unwrap();
    let tmpl = tempfile::tempdir().unwrap();
    fs::write(data.path().join("data.json"), "{\"a\": 1}").unwrap();
    fs::write(
        tmpl.path().join("t.j2"),
        "{% set d = './data.json' | x_parse %}{{ d.a }}",
    )
    .unwrap();
    let (code, stdout, stderr) = run_render_at(
        data.path(),
        &[
            "--trust-path",
            data.path().to_str().unwrap(),
            tmpl.path().join("t.j2").to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "got: {stderr}");
    assert_eq!(stdout.trim(), "1");
}

#[test]
fn x_parse_does_not_read_a_relative_path_that_only_exists_by_the_template() {
    // Same template and same --trust-path, cwd moved: the relative path resolves against
    // the cwd, lands outside the trusted root, and the render fails instead of reading it.
    let data = tempfile::tempdir().unwrap();
    let tmpl = tempfile::tempdir().unwrap();
    fs::write(data.path().join("data.json"), "{\"a\": 1}").unwrap();
    fs::write(
        tmpl.path().join("t.j2"),
        "{% set d = './data.json' | x_parse %}{{ d.a }}",
    )
    .unwrap();
    let (code, stdout, stderr) = run_render_at(
        tmpl.path(),
        &[
            "--trust-path",
            data.path().to_str().unwrap(),
            tmpl.path().join("t.j2").to_str().unwrap(),
        ],
    );
    assert_ne!(code, 0);
    assert!(stdout.is_empty());
    assert!(stderr.contains("NOT TRUSTED"), "got: {stderr}");
}
