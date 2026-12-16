//! Go-parity tests for the filters that render homebase's legacy Go `.tmpl`
//! templates (`c_contrast_tone`, `c_set_alpha_trunc`). Lives here because the
//! lib unit-test target does not compile (pre-existing `render(&str)` /
//! `AiroConfig` errors in math_filters/context_filters/config).

use walrus::render::template::{TemplateSource, render};

fn render_str(s: &str) -> String {
    render(TemplateSource::Literal(s.to_string())).unwrap()
}

#[test]
fn go_color_vectors() {
    // vectors captured from homebase's Go renderer (colContrastColor / colSetAlpha)
    assert_eq!(
        render_str(r##"{{ "#1b1017" | c_contrast_tone(2) | c_hex | lower }}"##),
        "#52434b"
    );
    assert_eq!(
        render_str(r##"{{ "#1b1017" | c_contrast_tone(1) | c_hex | lower }}"##),
        "#1b1017"
    );
    assert_eq!(
        render_str(r##"{{ "#93000a" | c_contrast_tone(1) | c_hex | lower }}"##),
        "#93000a"
    );
    assert_eq!(
        render_str(r##"{{ "#ffaddf" | c_contrast_tone(1) | c_hex | lower }}"##),
        "#ffaddf"
    );
    assert_eq!(
        render_str(r##"{{ "#f2dde7" | c_set_alpha_trunc(0.9) | c_hexa | lower }}"##),
        "#f2dde7e5"
    );
    // c_set_alpha keeps its rounding behavior for the existing .j2 templates
    assert_eq!(
        render_str(r##"{{ "#f2dde7" | c_set_alpha(0.9) | c_hexa | lower }}"##),
        "#f2dde7e6"
    );
}
