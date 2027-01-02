use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const FONT_BDF: &str = "assets/fonts/envypn7x15.bdf";
const FONT_MAGIC: &[u8; 4] = b"WBMF";
const FONT_VERSION: u8 = 1;

struct RawGlyph {
    encoding: u8,
    width: u16,
    bitmap: Vec<u8>,
}

fn parse_hex_row(line: &str) -> Result<Vec<u8>, String> {
    if !line.len().is_multiple_of(2) {
        return Err(format!("odd-length bitmap row: {line:?}"));
    }
    let mut bytes = Vec::with_capacity(line.len() / 2);
    for chunk in line.as_bytes().as_chunks::<2>().0 {
        let hex = std::str::from_utf8(chunk).map_err(|_| format!("non-UTF8 row: {line:?}"))?;
        let byte = u8::from_str_radix(hex, 16)
            .map_err(|_| format!("invalid hex row {line:?}: {hex:?}"))?;
        bytes.push(byte);
    }
    Ok(bytes)
}

fn parse_bdf(data: &str) -> Result<(u16, Vec<RawGlyph>), String> {
    let mut height: Option<u16> = None;
    let mut glyphs: Vec<RawGlyph> = Vec::new();
    let mut lines = data.lines();

    while let Some(line) = lines.next() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("FONTBOUNDINGBOX ") {
            let mut parts = rest.split_whitespace();
            let _width = parts.next().ok_or("FONTBOUNDINGBOX missing width")?;
            let h = parts
                .next()
                .ok_or("FONTBOUNDINGBOX missing height")?
                .parse::<u16>()
                .map_err(|e| format!("invalid FONTBOUNDINGBOX height: {e}"))?;
            height = Some(h);
            continue;
        }
        if line.strip_prefix("STARTCHAR ").is_none() {
            continue;
        }

        let mut encoding: Option<u32> = None;
        let mut bbx: Option<(u16, u16)> = None;
        let mut rows: Vec<Vec<u8>> = Vec::new();
        let mut in_bitmap = false;

        for glyph_line in lines.by_ref() {
            let glyph_line = glyph_line.trim();
            if let Some(rest) = glyph_line.strip_prefix("ENCODING ") {
                if let Some(value) = rest.split_whitespace().next()
                    && let Ok(enc) = value.parse::<i64>()
                    && (0..=255).contains(&enc)
                {
                    encoding = Some(enc as u32);
                }
            } else if let Some(rest) = glyph_line.strip_prefix("BBX ") {
                let mut parts = rest.split_whitespace();
                let w = parts
                    .next()
                    .ok_or("BBX missing width")?
                    .parse::<u16>()
                    .map_err(|e| format!("invalid BBX width: {e}"))?;
                let h = parts
                    .next()
                    .ok_or("BBX missing height")?
                    .parse::<u16>()
                    .map_err(|e| format!("invalid BBX height: {e}"))?;
                bbx = Some((w, h));
            } else if glyph_line == "BITMAP" {
                in_bitmap = true;
            } else if glyph_line == "ENDCHAR" {
                break;
            } else if in_bitmap && !glyph_line.is_empty() {
                rows.push(parse_hex_row(glyph_line)?);
            }
        }

        let Some(enc) = encoding else {
            continue;
        };
        let Some((width, glyph_height)) = bbx else {
            return Err(format!("glyph {enc} missing BBX"));
        };
        if let Some(font_height) = height
            && glyph_height != font_height
        {
            return Err(format!(
                "glyph {enc} height {glyph_height} differs from font height {font_height}"
            ));
        }
        let row_bytes = (width as usize).div_ceil(8);
        if rows.len() != glyph_height as usize {
            return Err(format!(
                "glyph {enc} has {} bitmap rows, expected {glyph_height}",
                rows.len()
            ));
        }
        if rows.iter().any(|row| row.len() != row_bytes) {
            return Err(format!(
                "glyph {enc} bitmap rows do not match width {width} ({row_bytes} bytes/row)"
            ));
        }
        glyphs.push(RawGlyph {
            encoding: enc as u8,
            width,
            bitmap: rows.concat(),
        });
    }

    let height = height.ok_or("missing FONTBOUNDINGBOX")?;
    glyphs.sort_by_key(|glyph| glyph.encoding);
    for pair in glyphs.windows(2) {
        if pair[0].encoding == pair[1].encoding {
            return Err(format!("duplicate glyph encoding {}", pair[0].encoding));
        }
    }
    Ok((height, glyphs))
}

fn encode_bitmap(height: u16, glyphs: &[RawGlyph]) -> Result<Vec<u8>, String> {
    let count = u16::try_from(glyphs.len()).map_err(|_| "too many glyphs".to_string())?;
    let mut out = Vec::new();
    out.extend_from_slice(FONT_MAGIC);
    out.push(FONT_VERSION);
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    for glyph in glyphs {
        out.push(glyph.encoding);
        out.extend_from_slice(&glyph.width.to_le_bytes());
        out.extend_from_slice(&glyph.bitmap);
    }
    Ok(out)
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let font_path = manifest_dir.join(FONT_BDF);
    let bdf = fs::read_to_string(&font_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", font_path.display()));
    let (height, glyphs) = parse_bdf(&bdf)
        .unwrap_or_else(|e| panic!("failed to parse {}: {e}", font_path.display()));
    let blob = encode_bitmap(height, &glyphs).expect("failed to encode bitmap font");

    let stem = Path::new(FONT_BDF)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("font path has no stem");
    let out_path = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join(format!("{stem}.bitmap"));
    fs::write(&out_path, blob)
        .unwrap_or_else(|e| panic!("failed to write {}: {e}", out_path.display()));

    // Version = newest release tag (v*) reachable from HEAD, with git's
    // -dirty/-N-gHASH markers; falls back to the Cargo version when built
    // outside a tagged git repo.
    let tag = std::process::Command::new("git")
        .args(["describe", "--tags", "--dirty"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .trim_start_matches('v')
                .to_string()
        })
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    println!("cargo:rustc-env=WALRUS_VERSION={tag}");
}
