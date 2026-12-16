use crate::color::hct::{self, IntoSrgba};
use clap::Parser;
use mcu_material_color::Hct;
use palette::{Clamp, FromColor, Srgb};
use serde::Serialize;
use serde_json::Value;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

use crate::assets::apple_tokens;

// Minimum contrast ratio for terminal bright variants
const MIN_TERM_BRIGHT_CONTRAST: f32 = 1.4;

#[derive(Serialize, Parser, Debug, Clone)]
#[clap(about = "Generate an Apple-token hybrid theme by mixing a brand into Apple's tokens")]
pub struct Args {
    /// Brand color in CSS format. If omitted, default Apple tokens are used.
    #[clap(long)]
    pub brand_color: Option<String>,
    /// Theme mode to generate (light or dark)
    #[clap(short, long, default_value = "dark")]
    pub mode: String,
    /// Mix amount (0.0-1.0) to blend brand into Apple's tokens (default: 0.05)
    #[clap(long, default_value = "0.05")]
    pub brand_mix: f32,
    /// Auto-tune mix amounts per token (enabled by default)
    #[clap(long, default_value = "true")]
    pub auto_tune: bool,
    /// Output file path (if not specified, prints to stdout)
    #[clap(short, long)]
    pub output: Option<PathBuf>,
}

pub fn run_gen_apple(args: Args) -> Result<(), Box<dyn Error>> {
    // Normalize incoming source color into an Option<&str> when present and non-empty.
    let brand_color_opt = args.brand_color.as_deref().filter(|s| !s.trim().is_empty());

    // Use an explicit zero/default Hct value. Prefer `Default` when available,
    // otherwise construct an explicit zeroed color. This represents a placeholder
    // that won't be used unless a real brand color is provided below.
    let mut brand_hct = hct::black();
    if let Some(sc) = brand_color_opt {
        // Parse brand/source color
        brand_hct = match hct::parse_color(sc) {
            Some(c) => c,
            None => {
                eprintln!("Error: Invalid brand color format: {}", sc);
                std::process::exit(1);
            }
        };
    }

    // Apply user-specified mix amount, then apply a mode-specific default multiplier.
    let raw_amt = args.brand_mix.clamp(0.0, 1.0);
    let mode_multiplier = if args.mode == "dark" {
        1.25_f32
    } else {
        0.6_f32
    };
    let amt = (raw_amt * mode_multiplier).clamp(0.0, 0.95);

    // Get embedded Apple tokens and select mode; mix into the tokens in-place so
    // the resulting JSON preserves the original top-level keys and structure.
    let mut tokens = apple_tokens::apple_tokens();
    let mode_key = if args.mode == "dark" { "dark" } else { "light" };

    // Precompute a metadata value and the nearest-accent to the brand from the
    // original `accents` map before we add bright variants or mix brand colors.
    let mut precomputed_brand_nearest: Option<Value> = None;
    let metadata_base = serde_json::to_value(&args).unwrap_or(Value::Null);
    if let Some(Value::Object(mode_map)) = tokens.get(mode_key)
        && let Some(Value::Object(orig_acc_map)) = mode_map.get("accents")
    {
        let mut vals: Vec<String> = orig_acc_map
            .iter()
            .filter(|(k, _)| !k.ends_with("_bright"))
            .filter(|(k, _)| {
                let lk = k.to_lowercase();
                !(lk.starts_with("black") || lk.starts_with("white") || lk.starts_with("gray"))
            })
            .filter_map(|(_, v)| match v {
                Value::String(s) => Some(s.clone()),
                _ => None,
            })
            .collect();

        vals.sort();
        let candidates: Vec<Hct> = vals.iter().filter_map(|s| hct::parse_color(s)).collect();

        let brand_for_nearest: Option<Hct> = if brand_color_opt.is_some() {
            Some(brand_hct)
        } else {
            orig_acc_map.get("blue").and_then(|v| match v {
                Value::String(s) => hct::parse_color(s),
                _ => None,
            })
        };

        let bn_value = if let Some(brand_src) = brand_for_nearest {
            if let Some(nearest) = hct::nearest(brand_src, &candidates) {
                Value::String(hct::hex_string(nearest))
            } else {
                Value::Null
            }
        } else {
            Value::Null
        };

        precomputed_brand_nearest = Some(bn_value);
    }

    // Choose terminal background for contrast checks depending on mode.
    // Dark-mode terminals use black; light-mode terminals use white.
    let term_bg = if args.mode == "light" {
        hct::white()
    } else {
        hct::black()
    };
    // Alternate background (where bright variants are typically used)
    let alt_bg = if args.mode == "light" {
        hct::black()
    } else {
        hct::white()
    };

    // Colocate terminal-bright variant as sibling keys: `COLOR` and `COLOR_bright`.
    if let Some(Value::Object(mode_map)) = tokens.get_mut(mode_key)
        && let Some(Value::Object(acc_map)) = mode_map.get_mut("accents")
    {
        ensure_bright_variants(acc_map, &args.mode, term_bg, alt_bg);
    }

    // Only mix brand when a source color was actually provided and the amount > 0.
    if brand_color_opt.is_some()
        && amt > 0.0
        && let Some(entry) = tokens.get_mut(mode_key)
    {
        let mut path = Vec::new();
        mix_brand_into_json(entry, brand_hct, amt, args.auto_tune, &args.mode, &mut path);
    }

    // Build `accents_arr`: a stable array of accent keys excluding any keys
    // that start with `black`, `white`, or `gray` (case-insensitive) and
    // skipping any `_bright` suffixed keys.
    // Nearest-accent was precomputed earlier from the original accents map.

    if let Some(entry) = tokens.get_mut(mode_key)
        && let Value::Object(map) = entry
        && let Some(Value::Object(acc_map)) = map.get("accents")
    {
        // Collect hex string values (skip keys with _bright and black/white/gray prefixes)
        let mut vals: Vec<String> = acc_map
            .iter()
            .filter(|(k, _)| !k.ends_with("_bright"))
            .filter(|(k, _)| {
                let lk = k.to_lowercase();
                !(lk.starts_with("black") || lk.starts_with("white") || lk.starts_with("gray"))
            })
            .filter_map(|(_, v)| match v {
                Value::String(s) => Some(s.clone()),
                _ => None,
            })
            .collect();

        // stable ordering of values
        vals.sort();

        // Nearest-accent computation was done earlier from the original accents map.

        let arr = vals.into_iter().map(Value::String).collect();
        map.insert("accents_arr".to_string(), Value::Array(arr));
    }

    // Serialize `args` into a JSON value and attach as `metadata` so changes to
    // the `Args` struct are automatically reflected in output metadata.
    if let Some(entry) = tokens.get_mut(mode_key)
        && let Value::Object(map) = entry
    {
        let mut meta = metadata_base.clone();
        if let Some(bn) = precomputed_brand_nearest.take() {
            match &mut meta {
                Value::Object(m) => {
                    m.insert("brand_nearest_accent".to_string(), bn);
                }
                other => {
                    let mut m = serde_json::Map::new();
                    m.insert("brand_nearest_accent".to_string(), bn);
                    m.insert("args".to_string(), other.clone());
                    meta = Value::Object(m);
                }
            }
        }
        map.insert("metadata".to_string(), meta);
    }

    let out = serde_json::to_string_pretty(&tokens.get(mode_key).cloned().unwrap_or(Value::Null))?;
    if let Some(path) = args.output {
        fs::write(path, out)?;
    } else {
        println!("{}", out);
    }

    Ok(())
}

/// Adjust color to meet minimum contrast against background, with max 4 attempts.
fn ensure_contrast(mut color: Hct, bg: Hct, lighten: bool, step: f32) -> Hct {
    let mut attempts = 0;
    while hct::wcag_contrast(color, bg) < MIN_TERM_BRIGHT_CONTRAST && attempts < 4 {
        color = if lighten {
            hct::lighten(color, step * 100.0) // Convert to tone units
        } else {
            hct::darken(color, step * 100.0)
        };
        attempts += 1;
    }
    color
}

/// Try to find a brightened variant that meets contrast requirements.
fn find_bright_variant(orig: Hct, alt_bg: Hct) -> Option<Hct> {
    let mut try_tone = orig.tone();
    while try_tone < 98.0 {
        let step = if try_tone > 80.0 { 2.0 } else { 5.0 };
        try_tone = (try_tone + step).min(98.0);

        let adjusted_chroma = if try_tone > 80.0 {
            orig.chroma() * (1.0 - (try_tone - 80.0) / 20.0 * 0.6).max(0.1)
        } else {
            orig.chroma()
        };

        let candidate = Hct::from(orig.hue(), adjusted_chroma, try_tone);

        // Check if in-gamut and meets contrast
        let srgba = candidate.into_srgba();
        let srgb = Srgb::from_color(srgba);
        let clamped = srgb.clamp();
        let in_gamut = (srgb.red - clamped.red).abs() < 0.01
            && (srgb.green - clamped.green).abs() < 0.01
            && (srgb.blue - clamped.blue).abs() < 0.01;

        if in_gamut && hct::wcag_contrast(candidate, alt_bg) >= MIN_TERM_BRIGHT_CONTRAST {
            return Some(candidate);
        }
    }
    None
}

fn ensure_bright_variants(
    acc_map: &mut serde_json::Map<String, Value>,
    mode: &str,
    term_bg: Hct,
    alt_bg: Hct,
) {
    let bright_swap_threshold = if mode == "light" { 0.90 } else { 0.94 };
    let entries = acc_map.clone();

    for (k, v) in entries.into_iter() {
        if k.ends_with("_bright") || acc_map.contains_key(&format!("{}_bright", k)) {
            continue;
        }

        match v {
            Value::String(hex) => {
                if let Some(orig) = hct::parse_color(&hex) {
                    let bright_opt = find_bright_variant(orig, alt_bg);

                    if let Some(br) = bright_opt {
                        if br.tone() > bright_swap_threshold {
                            // Swap: darker stored accent, original as bright
                            let dark =
                                ensure_contrast(hct::darken(orig, 25.0), term_bg, false, 8.0);
                            let bright = ensure_contrast(orig, alt_bg, true, 8.0);
                            acc_map.insert(k.clone(), Value::String(hct::hex_string(dark)));
                            acc_map.insert(
                                format!("{}_bright", k),
                                Value::String(hct::hex_string(bright)),
                            );
                        } else {
                            // Keep stored accent, add bright variant
                            let stored = ensure_contrast(orig, term_bg, false, 6.0);
                            let bright = ensure_contrast(br, alt_bg, true, 6.0);
                            acc_map.insert(k.clone(), Value::String(hct::hex_string(stored)));
                            acc_map.insert(
                                format!("{}_bright", k),
                                Value::String(hct::hex_string(bright)),
                            );
                        }
                    } else {
                        // Cannot brighten: darken stored, use original as bright
                        let dark = ensure_contrast(hct::darken(orig, 25.0), term_bg, false, 8.0);
                        let bright = ensure_contrast(orig, alt_bg, true, 8.0);
                        acc_map.insert(k.clone(), Value::String(hct::hex_string(dark)));
                        acc_map.insert(
                            format!("{}_bright", k),
                            Value::String(hct::hex_string(bright)),
                        );
                    }
                } else {
                    // Not parseable: duplicate as-is
                    acc_map.insert(k.clone(), Value::String(hex.clone()));
                    acc_map.insert(format!("{}_bright", k), Value::String(hex.clone()));
                }
            }
            other => {
                // Non-string: duplicate as-is
                acc_map.insert(k.clone(), other.clone());
                acc_map.insert(format!("{}_bright", k), other.clone());
            }
        }
    }
}

fn mix_brand_into_json(
    v: &mut Value,
    brand: Hct,
    base_amt: f32,
    auto_tune: bool,
    mode: &str,
    path: &mut Vec<String>,
) {
    // Determine a per-leaf multiplier based on path and token semantics
    fn token_factor(path: &[String], mode: &str) -> f32 {
        // Defaults
        let mut factor = 1.0_f32;
        // If under backgrounds or keys like system_/grouped_, reduce impact
        if path.iter().any(|p| p == "backgrounds") {
            factor = 0.35;
        }
        if path
            .iter()
            .any(|p| p.starts_with("system_") || p.starts_with("grouped_"))
        {
            factor = 0.35;
        }
        // Accents get stronger influence, but reduce to avoid hue shifts (e.g., yellow->green)
        if path
            .iter()
            .any(|p| p == "accents" || p == "accent" || p == "colors")
        {
            factor = 1.1;
        }
        // Labels and links should be subtle
        if path
            .iter()
            .any(|p| p == "labels" || p == "link" || p == "primary" || p == "secondary")
        {
            factor = 0.45;
        }
        // (No token-name special cases here; we'll apply global hue/chroma safeguards after mixing.)
        // Grays should get minimal tint
        if path
            .iter()
            .any(|p| p == "grays" || p.starts_with("system_gray_"))
        {
            factor = 0.25;
        }
        // Mode-specific tweak: dark mode surfaces show color more strongly - nudge factor up
        if mode == "dark" {
            factor *= 1.15;
        }
        factor
    }

    // clamp mixed color so hue doesn't drift too far and chroma doesn't grow excessively
    fn clamp_mixed(orig: Hct, mut mixed: Hct) -> Hct {
        // Max allowed hue shift in degrees
        let max_hue_delta = 24.0;
        // Max chroma growth multiplier and absolute add
        let max_chroma_mult = 1.10;
        let max_chroma_add = 0.02;

        let orig_h = orig.hue();
        let mix_h = mixed.hue();
        let delta = (((mix_h - orig_h) % 360.0) + 540.0) % 360.0 - 180.0;

        if delta.abs() > max_hue_delta {
            let clamped_h = orig_h + delta.signum() * max_hue_delta;
            mixed = Hct::from((clamped_h + 360.0) % 360.0, mixed.chroma(), mixed.tone());
        }

        // clamp chroma: allow a small absolute increase even when original chroma is 0.
        // Use the larger of the multiplicative cap and the additive cap so pure neutrals can gain a small tint.
        let cap1 = orig.chroma() * max_chroma_mult;
        let cap2 = orig.chroma() + max_chroma_add;
        let cap = cap1.max(cap2).max(0.0);
        if mixed.chroma() > cap {
            mixed = Hct::from(mixed.hue(), cap, mixed.tone());
        }

        mixed
    }

    match v {
        Value::String(s) => {
            // Try parse as color; if parse succeeds, mix and replace
            if let Some(orig) = hct::parse_color(s) {
                let mut eff = base_amt;
                if auto_tune {
                    let f = token_factor(path, mode);
                    eff = (eff * f).clamp(0.0, 0.95);
                }
                let mixed = hct::mix(orig, brand, eff);
                let final_color = clamp_mixed(orig, mixed);
                *s = hct::hex_string(final_color);
            }
        }
        Value::Array(arr) => {
            for (i, el) in arr.iter_mut().enumerate() {
                path.push(i.to_string());
                mix_brand_into_json(el, brand, base_amt, auto_tune, mode, path);
                path.pop();
            }
        }
        Value::Object(map) => {
            for (k, val) in map.iter_mut() {
                path.push(k.clone());
                mix_brand_into_json(val, brand, base_amt, auto_tune, mode, path);
                path.pop();
            }
        }
        _ => {}
    }
}
