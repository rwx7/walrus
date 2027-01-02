use crate::core::dim::Rect;
use image::{Rgba, RgbaImage};
use std::sync::OnceLock;

/// Extra pixels between adjacent preview glyphs.
const GLYPH_SPACING: i64 = 1;

// Preprocessed bitmap font, generated from the BDF by build.rs.
const FONT_BLOB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/envypn7x15.bitmap"));
const FONT_MAGIC: &[u8; 4] = b"WBMF";
const FONT_VERSION: u8 = 1;

#[derive(Clone, Copy)]
struct Glyph {
    width: u32,
    /// `height` rows; each row is `ceil(width / 8)` bytes, MSB-first.
    bitmap: &'static [u8],
}

struct BitmapFont {
    glyphs: [Option<Glyph>; 256],
    height: u32,
}

impl BitmapFont {
    fn from_blob(data: &'static [u8]) -> Result<Self, &'static str> {
        if data.len() < 9 {
            return Err("font blob too short");
        }
        if &data[..4] != FONT_MAGIC {
            return Err("bad font magic");
        }
        if data[4] != FONT_VERSION {
            return Err("unsupported font version");
        }
        let height = u16::from_le_bytes([data[5], data[6]]) as u32;
        if height == 0 {
            return Err("font height is zero");
        }
        let count = u16::from_le_bytes([data[7], data[8]]) as usize;
        let mut glyphs = [None; 256];
        let mut offset = 9usize;
        for _ in 0..count {
            if offset + 3 > data.len() {
                return Err("truncated glyph header");
            }
            let encoding = data[offset] as usize;
            let width = u16::from_le_bytes([data[offset + 1], data[offset + 2]]) as u32;
            offset += 3;
            let row_bytes = (width as usize).div_ceil(8);
            let len = row_bytes
                .checked_mul(height as usize)
                .ok_or("font glyph size overflow")?;
            let end = offset.checked_add(len).ok_or("font offset overflow")?;
            if end > data.len() {
                return Err("truncated glyph bitmap");
            }
            glyphs[encoding] = Some(Glyph {
                width,
                bitmap: &data[offset..end],
            });
            offset = end;
        }
        if offset != data.len() {
            return Err("trailing bytes in font blob");
        }
        Ok(Self { glyphs, height })
    }

    fn glyph(&self, c: char) -> Option<&Glyph> {
        self.glyphs.get(c as usize).and_then(Option::as_ref)
    }
}

static FONT: OnceLock<BitmapFont> = OnceLock::new();

fn font() -> &'static BitmapFont {
    FONT.get_or_init(|| BitmapFont::from_blob(FONT_BLOB).expect("invalid embedded bitmap font"))
}

fn put_pixel(img: &mut RgbaImage, x: i64, y: i64, color: Rgba<u8>) {
    if x < 0 || y < 0 || x >= img.width() as i64 || y >= img.height() as i64 {
        return;
    }
    img.put_pixel(x as u32, y as u32, color);
}

fn draw_glyph(img: &mut RgbaImage, left: i64, top: i64, glyph: &Glyph, color: Rgba<u8>) {
    let row_bytes = (glyph.width as usize).div_ceil(8).max(1);
    for (row, row_bytes_slice) in glyph.bitmap.chunks_exact(row_bytes).enumerate() {
        let y = top + row as i64;
        for bit in 0..glyph.width as usize {
            if row_bytes_slice[bit / 8] & (0x80u8 >> (bit % 8)) != 0 {
                put_pixel(img, left + bit as i64, y, color);
            }
        }
    }
}

pub fn draw_area_preview_at(img: &mut RgbaImage, name: &str, rect: Rect, color: [u8; 3]) {
    let color = Rgba([color[0], color[1], color[2], 255]);
    let chars: Vec<char> = name.chars().collect();
    let character_count = chars.len();
    if character_count == 0 {
        return;
    }
    let font = font();

    let mut total_width = 0i64;
    for c in &chars {
        if let Some(g) = font.glyph(*c) {
            total_width += g.width as i64;
        } else {
            total_width += font.height as i64;
        }
    }
    total_width += (character_count as i64 - 1) * GLYPH_SPACING;

    let start_x = rect.x as i64 + (rect.width as i64 - total_width) / 2;
    let top_y = rect.y as i64 + (rect.height as i64 - font.height as i64) / 2;

    let mut x = start_x;
    for c in chars {
        if let Some(glyph) = font.glyph(c) {
            draw_glyph(img, x, top_y, glyph, color);
            x += glyph.width as i64 + GLYPH_SPACING;
        } else {
            x += font.height as i64 + GLYPH_SPACING;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_font_blob_decodes() {
        let font = font();
        assert_eq!(font.height, 15);
        assert!(font.glyph('t').is_some());
        assert!(font.glyph('\u{100}').is_none());
    }
}
