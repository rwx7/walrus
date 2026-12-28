use crate::color::hct;
use crate::render::convert::{hct_to_value, to_f64, value_to_hct};
use mcu_material_color::Hct;
use minijinja::{Environment, Error as MjError, Value};

fn is_dark_function(args: &[Value]) -> Result<Value, MjError> {
    if args.is_empty() {
        return Ok(Value::from(false));
    }
    let value = &args[0];
    if let Some(c) = value_to_hct(value) {
        return Ok(Value::from(hct::is_dark(c)));
    }
    Ok(Value::from(false))
}

fn is_light_function(args: &[Value]) -> Result<Value, MjError> {
    if args.is_empty() {
        return Ok(Value::from(false));
    }
    let value = &args[0];
    if let Some(c) = value_to_hct(value) {
        return Ok(Value::from(!hct::is_dark(c)));
    }
    Ok(Value::from(false))
}

/// Both alpha filters take 0.0–1.0 only: an alpha outside that range is a config typo
/// (`alpha_high: 90`), and `alpha * 255` shifted into a u32 wraps past the byte silently.
fn check_alpha(alpha: f64) -> Result<f64, MjError> {
    if !(0.0..=1.0).contains(&alpha) {
        return Err(MjError::new(
            minijinja::ErrorKind::InvalidOperation,
            format!("alpha must be between [0.0 ... 1.0]: {alpha:.2}"),
        ));
    }
    Ok(alpha)
}

pub fn register_filters(env: &mut Environment<'_>) {
    // Convert HCT color to hex string with '#' prefix
    // Examples:
    //   '#4285F4' | c_hex             => '#4285F4'
    //   'rgb(66, 133, 244)' | c_hex   => '#4285F4'
    // h_str: convert HctObject to hex string for display
    env.add_filter(
        "c_hex",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                return Ok(Value::from(hct::hex_string(c)));
            }
            Ok(value.clone())
        },
    );

    // Convert HCT color to hex string without # prefix
    // Examples:
    //   '#4285F4' | c_raw_hex         => '4285F4'
    //   'rgb(66, 133, 244)' | c_raw_hex => '4285F4'
    env.add_filter(
        "c_raw_hex",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                return Ok(Value::from(hct::raw_hex_string(c)));
            }
            Ok(value.clone())
        },
    );

    // Set the tone (lightness) of a color (0-100)
    // Args: tone value (0=black, 100=white), required; out-of-range tone clamps
    // Examples:
    //   '#4285F4' | c_set_tone(30)    => darker blue
    //   '#4285F4' | c_set_tone(80)    => lighter blue
    //   '#FF0000' | c_set_tone(50)    => medium red
    // hct_tone(color, tone)
    env.add_filter(
        "c_set_tone",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            let tone = to_f64("tone", args.first())?.clamp(0.0, 100.0);
            if let Some(c) = value_to_hct(value) {
                let r = hct::set_tone(c, tone);
                return Ok(hct_to_value(r));
            }
            Ok(value.clone())
        },
    );

    // Adjust the tone of a color by a relative amount
    // Args: tone adjustment (-100 to +100), required; out-of-range tone clamps
    // Examples:
    //   '#4285F4' | c_adjust_tone(10) => 10% lighter
    //   '#4285F4' | c_adjust_tone(-20) => 20% darker
    env.add_filter(
        "c_adjust_tone",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            let tone = to_f64("tone", args.first())?.clamp(-100.0, 100.0);
            if let Some(c) = value_to_hct(value) {
                let tone = (c.tone() + tone).clamp(0.0, 100.0);
                let r = hct::set_tone(c, tone);
                return Ok(hct_to_value(r));
            }
            Ok(value.clone())
        },
    );

    // Convert HCT color to 6-digit hex format with # prefix
    // Examples:
    //   '#4285F4' | c_hex6            => '#4285F4'
    //   'rgba(66, 133, 244, 0.5)' | c_hex6 => '#4285F4' (alpha ignored)
    // hex/string formatters
    env.add_filter(
        "c_hex6",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                return Ok(Value::from(hct::hex6(c)));
            }
            Ok(value.clone())
        },
    );

    // Convert HCT color to 8-digit hex format with # prefix (includes alpha)
    // Examples:
    //   '#4285F4' | c_hexa            => '#4285F4FF'
    //   'rgba(66, 133, 244, 0.5)' | c_hexa => '#4285F480'
    env.add_filter(
        "c_hexa",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                return Ok(Value::from(hct::hexa(c)));
            }
            Ok(value.clone())
        },
    );

    // Convert HCT color to 6-digit hex format without # prefix
    // Examples:
    //   '#4285F4' | c_raw_hex6        => '4285F4'
    env.add_filter(
        "c_raw_hex6",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                return Ok(Value::from(hct::raw_hex6(c)));
            }
            Ok(value.clone())
        },
    );

    // Convert HCT color to 8-digit hex format without # prefix (includes alpha)
    // Examples:
    //   '#4285F4' | c_raw_hexa        => '4285F4FF'
    //   'rgba(66, 133, 244, 0.5)' | c_raw_hexa => '4285F480'
    env.add_filter(
        "c_raw_hexa",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                return Ok(Value::from(hct::raw_hexa(c)));
            }
            Ok(value.clone())
        },
    );

    // Convert HCT color to CSS rgba() format string
    // Examples:
    //   '#4285F4' | c_rgba            => 'rgba(66,133,244,1)'
    //   'rgba(66, 133, 244, 0.5)' | c_rgba => 'rgba(66,133,244,0.5)'
    env.add_filter(
        "c_rgba",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                return Ok(Value::from(hct::rgba(c)));
            }
            Ok(value.clone())
        },
    );

    // Set the alpha (opacity) of a color
    // Args: alpha value, required, must be 0.0-1.0 (out of range is an error)
    // Examples:
    //   '#4285F4' | c_set_alpha(0.5)  => '#4285F480' (50% transparent)
    //   'rgba(66, 133, 244, 0.5)' | c_set_alpha(1.0) => '#4285F4FF' (fully opaque)
    // set_alpha
    env.add_filter(
        "c_set_alpha",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            let a = check_alpha(to_f64("alpha", args.first())?)?;

            if let Some(c) = value_to_hct(value) {
                let r = hct::set_alpha(c, a as f32);
                return Ok(hct_to_value(r));
            }
            Ok(value.clone())
        },
    );

    // Get the tone (lightness) value of a color (0-100)
    // Examples:
    //   '#4285F4' | c_tone            => 50.0 (approximately)
    //   '#000000' | c_tone            => 0.0 (pure black)
    //   '#FFFFFF' | c_tone            => 100.0 (pure white)
    // gets tone value
    env.add_filter(
        "c_tone",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                return Ok(Value::from(c.tone()));
            }
            Ok(value.clone())
        },
    );

    // Check if a color is dark (WCAG relative luminance below 0.179, not tone 50)
    // Examples:
    //   '#000000' | c_is_dark         => true
    //   '#FFFFFF' | c_is_dark         => false
    //   '#808080' | c_is_dark         => false (tone 53.6, but luminance 0.216)
    // is_dark / is_light
    register_filter_and_function!(env, "c_is_dark", is_dark_function);

    // Check if a color is light (WCAG relative luminance at or above 0.179)
    // Examples:
    //   '#FFFFFF' | c_is_light        => true
    //   '#000000' | c_is_light        => false
    //   '#808080' | c_is_light        => true
    register_filter_and_function!(env, "c_is_light", is_light_function);

    // Mix two colors together at a specified ratio
    // Args: other_color, percent (0.0-1.0, default 0.5)
    // Examples:
    //   '#FF0000' | c_mix('#0000FF', 0.5) => '#7F007F' (50% red + 50% blue = purple)
    //   '#FFFFFF' | c_mix('#000000', 0.25) => '#BFBFBF' (75% white + 25% black = light gray)
    // mix(color, other_color, percent)
    env.add_filter(
        "c_mix",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            let percent = to_f64("percent", args.get(1))?.clamp(0.0, 1.0);
            if let Some(a) = value_to_hct(value)
                && let Some(b) = args.first().and_then(value_to_hct)
            {
                let r = hct::mix_perceptual(a, b, percent as f32);
                return Ok(hct_to_value(r));
            }
            Ok(value.clone())
        },
    );

    // Find a contrasting color (same hue/chroma, different tone) that meets a minimum WCAG contrast ratio
    // Args: [optional foreground_color], min_contrast (default 4.5)
    // Useful for: generating text colors that meet WCAG AA accessibility standards (4.5:1)
    // Examples:
    //   '#488A9B' | c_contrast_color(4.5)    => finds a color with 4.5 contrast against itself
    //   '#488A9B' | c_contrast_color('#81807F', 4.5) => finds color with 4.5 contrast to #81807F
    // contrast_color: supports (bg, min_contrast) or (bg, fg, min_contrast)
    env.add_filter(
        "c_contrast_color",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            if let Some(bg) = value_to_hct(value) {
                let fg;
                let min_contrast;
                if args.len() == 1 {
                    min_contrast = to_f64("min_contrast", args.first())
                        .unwrap_or(4.5)
                        .clamp(1.0, 21.0);
                    fg = bg;
                } else if args.len() == 2 {
                    min_contrast = to_f64("min_contrast", args.get(1))
                        .unwrap_or(4.5)
                        .clamp(1.0, 21.0);
                    if let Some(col) = args.first().and_then(value_to_hct) {
                        fg = col;
                    } else {
                        return Err(MjError::new(
                            minijinja::ErrorKind::InvalidOperation,
                            "c_contrast_color: first argument must be a color",
                        ));
                    }
                } else {
                    return Err(MjError::new(
                        minijinja::ErrorKind::InvalidOperation,
                        "c_contrast_color filter expects 1 or 2 arguments",
                    ));
                }

                let r = hct::contrast_color_readable(bg, fg, min_contrast as f32, None);
                return Ok(hct_to_value(r));
            }
            Ok(value.clone())
        },
    );

    // Port of homebase's Go `colContrastColor` (cogentcore hct.ContrastColor):
    // keeps hue/chroma, moves tone so the result has at least `ratio` contrast
    // against the color itself; always opaque. c_contrast_color uses a
    // different, chroma-adjusting algorithm — use this one to reproduce output
    // rendered by the legacy Go templates.
    // Examples:
    //   '#1b1017' | c_contrast_tone(2) | c_hex => '#52434B'
    //   '#ffaddf' | c_contrast_tone(1) | c_hex => '#FFADDF' (ratio 1 = identity)
    env.add_filter(
        "c_contrast_tone",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            let ratio = to_f64("ratio", args.first())?;
            if let Some(c) = value_to_hct(value) {
                return Ok(hct_to_value(hct::contrast_tone_color(c, ratio)));
            }
            Ok(value.clone())
        },
    );

    // Set alpha with Go homebase `colSetAlpha` semantics: the byte is
    // uint8(alpha*255), truncating (0.9 -> 0xE5) where c_set_alpha rounds
    // (0.9 -> 0xE6).
    // Examples:
    //   '#f2dde7' | c_set_alpha_trunc(0.9) | c_hexa => '#F2DDE7E5'
    env.add_filter(
        "c_set_alpha_trunc",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            let alpha = check_alpha(to_f64("alpha", args.first())?)?;
            if let Some(c) = value_to_hct(value) {
                return Ok(hct_to_value(hct::set_alpha_trunc(c, alpha)));
            }
            Ok(value.clone())
        },
    );

    // Pick a text color for a background that meets the min_contrast ratio argument (default 4.5)
    // A missing or non-numeric min_contrast silently falls back to 4.5, unlike c_set_tone.
    // Useful for: choosing black or white text on a background for readability
    // Examples:
    //   '#488A9B' | c_contrast_text(4.5) => #191919
    //   '#488A9B' | c_contrast_text(7.0) => #000000
    // contrast_text(bg, min_contrast)
    env.add_filter(
        "c_contrast_text",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            if let Some(bg) = value_to_hct(value) {
                let min_contrast = to_f64("min_contrast", args.first())
                    .unwrap_or(4.5)
                    .clamp(1.0, 21.0);
                let r = hct::contrast_text(bg, min_contrast as f32);
                return Ok(hct_to_value(r));
            }
            Ok(value.clone())
        },
    );

    // Get a high-contrast color (pure black or pure white) for text on a background
    // Examples:
    //   '#488A9B' | c_hc_text         => #000000 (black wins on contrast)
    //   '#FFFF00' | c_hc_text         => #000000
    // hc_text is *not* c_contrast_text(7.0): it never leaves pure black or white.
    env.add_filter(
        "c_hc_text",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                let r = hct::hc_text(c);
                return Ok(hct_to_value(r));
            }
            Ok(value.clone())
        },
    );

    // Calculate WCAG contrast ratio between two colors
    // Returns: 1.0 (no contrast) to 21.0 (maximum contrast, black vs white)
    // WCAG Standards:
    //   - 3.0 = Minimum for large text
    //   - 4.5 = AA standard for normal text
    //   - 7.0 = AAA standard for normal text
    // Examples:
    //   '#000000' | c_wcag_contrast('#FFFFFF') => 21.0 (perfect contrast)
    //   '#4285F4' | c_wcag_contrast('#81807F') => ~1.0 (very low contrast, not legible)
    // wcag_contrast(base, other) -> number
    env.add_filter(
        "c_wcag_contrast",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            if let Some(a) = value_to_hct(value)
                && let Some(b) = args.first().and_then(value_to_hct)
            {
                return Ok(Value::from(hct::wcag_contrast(a, b) as f64));
            }
            Ok(Value::from(0.0))
        },
    );

    // Format a color using a custom pattern string
    // Pattern variables: ${r}, ${g}, ${b}, ${a} (bytes) and ${h}, ${c}, ${t} (hue/chroma/tone)
    // Args: pattern string
    // Examples:
    //   '#4285F4' | c_format('${r},${g},${b}')          => '66,133,244'
    //   '#4285F4' | c_format('rgb(${r}, ${g}, ${b})')   => 'rgb(66, 133, 244)'
    //   '#4285F4' | c_format('${r}${g}${b}')            => '4285F4'
    // format(hct, pattern)
    env.add_filter(
        "c_format",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            // no default pattern: a missing one silently rendered "25500" for #FF0000
            let pattern = args.first().and_then(|v| v.as_str()).ok_or_else(|| {
                MjError::new(
                    minijinja::ErrorKind::InvalidOperation,
                    "arg pattern: expected a string",
                )
            })?;
            if let Some(c) = value_to_hct(value) {
                return Ok(Value::from(hct::format(c, pattern)));
            }
            Ok(value.clone())
        },
    );

    // Convert HCT color to RGBA dict with float values (0.0-1.0), keys in sorted order
    // Examples:
    //   '#4285F4' | c_to_rgba_dict    => {a: 1.0, b: 0.957, g: 0.522, r: 0.259}
    env.add_filter(
        "c_to_rgba_dict",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                let (r, g, b, a) = hct::to_rgba(c);
                let mut map = std::collections::BTreeMap::new();
                map.insert("r", Value::from(r as f64 / 255.0));
                map.insert("g", Value::from(g as f64 / 255.0));
                map.insert("b", Value::from(b as f64 / 255.0));
                map.insert("a", Value::from(a as f64 / 255.0));
                return Ok(Value::from(map));
            }
            Ok(value.clone())
        },
    );

    // Convert HCT color to RGBA dict with integer values (0-255), keys in sorted order
    // Examples:
    //   '#4285F4' | c_to_rgba255_dict => {a: 255, b: 244, g: 133, r: 66}
    env.add_filter(
        "c_to_rgba255_dict",
        |value: &Value, _args: &[Value]| -> Result<Value, MjError> {
            if let Some(c) = value_to_hct(value) {
                let (r, g, b, a) = hct::to_rgba(c);
                let mut map = std::collections::BTreeMap::new();
                map.insert("r", Value::from(r as i64));
                map.insert("g", Value::from(g as i64));
                map.insert("b", Value::from(b as i64));
                map.insert("a", Value::from(a as i64));
                return Ok(Value::from(map));
            }
            Ok(value.clone())
        },
    );

    // nearest(source, candidates...) -> structured color or null
    env.add_filter(
        "c_nearest",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            if let Some(source) = value_to_hct(value) {
                // candidates arrive either as one list or as varargs; strings iterate over
                // characters, so the check is on the value kind, not on try_iter succeeding.
                // A mixed call (list plus extra colors) keeps the list and drops the extras.
                let candidate_values: Vec<Value> = match args.first() {
                    Some(first) if first.kind() == minijinja::value::ValueKind::Seq => first
                        .try_iter()
                        .map(|items| items.collect())
                        .unwrap_or_default(),
                    Some(_) => args.to_vec(),
                    None => Vec::new(),
                };
                let mut candidates: Vec<Hct> = Vec::new();
                for v in &candidate_values {
                    if let Some(c) = value_to_hct(v) {
                        candidates.push(c);
                    }
                }
                if let Some(best) = hct::nearest(source, &candidates) {
                    return Ok(hct_to_value(best));
                }
                return Ok(Value::from(None::<i32>));
            }
            Ok(value.clone())
        },
    );
}

#[cfg(test)]
mod tests {
    use minijinja::Environment;

    fn setup_env() -> Environment<'static> {
        let mut env: Environment<'static> = Environment::new();
        super::register_filters(&mut env);
        env
    }

    #[test]
    fn unparseable_color_is_echoed_unchanged() {
        let env = setup_env();
        for (src, want) in [
            ("{{ 'notacolor' | c_hex }}", "notacolor"),
            ("{{ 'zzz' | c_set_tone(30) | c_hex }}", "zzz"),
        ] {
            let tmpl = env.template_from_str(src).unwrap();
            assert_eq!(tmpl.render(minijinja::context! {}).unwrap(), want);
        }
    }

    #[test]
    fn c_set_alpha_and_c_format_require_their_argument() {
        let env = setup_env();
        for src in [
            "{{ '#FF0000' | c_set_alpha | c_hex }}",
            "{{ '#FF0000' | c_format }}",
            // an alpha outside 0.0-1.0 used to wrap into the byte: c_set_alpha(3) gave FD
            "{{ '#FF0000' | c_set_alpha(3) | c_hexa }}",
            "{{ '#FF0000' | c_set_alpha(-1) | c_hexa }}",
            "{{ '#FF0000' | c_set_alpha_trunc(1.5) | c_hexa }}",
        ] {
            let tmpl = env.template_from_str(src).unwrap();
            assert!(
                tmpl.render(minijinja::context! {}).is_err(),
                "{src} should error"
            );
        }
    }

    #[test]
    fn c_contrast_text_thresholds_match_measured_values() {
        let env = setup_env();
        let cases = [
            // values measured before the body/small text aliases were deleted
            ("#488A9B", 4.5, "#191919"),
            ("#488A9B", 7.0, "#000000"),
            ("#FFFF00", 4.5, "#727272"),
            ("#FFFF00", 7.0, "#545455"),
            ("#000000", 4.5, "#727473"),
            ("#24292E", 4.5, "#8E8E8E"),
            ("#FFFFFF", 4.5, "#767778"),
        ];
        for (bg, ratio, want) in cases {
            let src = format!("{{{{ '{bg}' | c_contrast_text({ratio}) | c_hex }}}}");
            let tmpl = env.template_from_str(&src).unwrap();
            assert_eq!(
                tmpl.render(minijinja::context! {}).unwrap(),
                want,
                "{bg} @ {ratio}"
            );
        }
    }

    #[test]
    fn c_to_rgba_dict_key_order_is_stable() {
        let env = setup_env();
        let tmpl = env
            .template_from_str("{{ '#ff0000' | c_to_rgba_dict }}")
            .unwrap();
        assert_eq!(
            tmpl.render(minijinja::context! {}).unwrap(),
            r#"{"a": 1.0, "b": 0.0, "g": 0.0, "r": 1.0}"#
        );
    }

    #[test]
    fn test_h_hex_and_phex() {
        let env = setup_env();
        let tmpl = env.template_from_str("{{ '#4285F4' | c_hex6 }}").unwrap();
        let out = tmpl.render(minijinja::context! {}).unwrap();
        assert_eq!(out, "#4285F4");

        let tmpl2 = env
            .template_from_str("{{ '#4285F4' | c_raw_hex6 }}")
            .unwrap();
        let out2 = tmpl2.render(minijinja::context! {}).unwrap();
        assert_eq!(out2, "4285F4");
    }

    #[test]
    fn test_h_hexa_alpha() {
        let env = setup_env();
        let tmpl = env
            .template_from_str("{{ 'rgba(66,133,244,0.5)' | c_hexa }}")
            .unwrap();
        let out = tmpl.render(minijinja::context! {}).unwrap();
        assert_eq!(out, "#4285F480");
    }

    #[test]
    fn test_h_set_tone_and_set_alpha_format() {
        let env = setup_env();
        let tmpl = env
            .template_from_str("{{ '#4285F4' | c_set_tone(30) | c_tone }}")
            .unwrap();
        let out = tmpl.render(minijinja::context! {}).unwrap();
        let val: f64 = out.parse().unwrap();
        assert!((val - 30.0).abs() < 1.0);

        let tmpl2 = env
            .template_from_str("{{ 'rgba(66,133,244,1)' | c_set_alpha(0.5) | c_hexa }}")
            .unwrap();
        let out2 = tmpl2.render(minijinja::context! {}).unwrap();
        // alpha 0.5 -> 0x80 in hex
        assert!(out2.ends_with("80"));
    }

    #[test]
    fn test_h_wcag_contrast_and_hc_text() {
        let env = setup_env();
        let tmpl = env
            .template_from_str("{{ '#000000' | c_wcag_contrast('#FFFFFF') }}")
            .unwrap();
        let out = tmpl.render(minijinja::context! {}).unwrap();
        let val: f64 = out.parse().unwrap();
        assert!((val - 21.0).abs() < 0.5);

        let tmpl2 = env
            .template_from_str("{{ '#FFFFFF' | c_hc_text | c_hex }}")
            .unwrap();
        let out2 = tmpl2.render(minijinja::context! {}).unwrap();
        assert_eq!(out2, "#000000");
    }

    #[test]
    fn test_c_nearest() {
        let env = setup_env();
        // Test with individual candidate arguments
        let tmpl = env
            .template_from_str(
                "{{ '#FF0000' | c_nearest('#0000FF', '#00FF00', '#FF0100') | c_hex }}",
            )
            .unwrap();
        let out = tmpl.render(minijinja::context! {}).unwrap();
        // #FF0100 should be nearest to #FF0000 (only differs by 1 in blue channel)
        assert_eq!(out, "#FF0100");

        // Test with array of candidates
        let tmpl2 = env
            .template_from_str(
                "{{ '#000000' | c_nearest(['#FFFFFF', '#808080', '#000001']) | c_hex }}",
            )
            .unwrap();
        let out2 = tmpl2.render(minijinja::context! {}).unwrap();
        // #000001 should be nearest to #000000 (only differs by 1 in blue channel)
        assert_eq!(out2, "#000001");

        // Test with no candidates - should return null/None
        let tmpl3 = env
            .template_from_str("{{ '#FF0000' | c_nearest }}")
            .unwrap();
        let out3 = tmpl3.render(minijinja::context! {}).unwrap();
        assert_eq!(out3, "none");
    }
}
