use crate::core::dim::Rect;
use image::{GenericImageView, Rgba, RgbaImage};

/// Extra pixels between adjacent preview glyphs.
const GLYPH_SPACING: i64 = 1;

// Embedded bitmap font (BDF) — no fontdue, no `$DOTFILES` runtime file.
const FONT_BDF: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/envypn7x15.bdf"
));

struct Glyph {
    width: u32,
    bitmap: Vec<u8>, // `font.height` rows; each row = ceil(width/8) bytes, MSB-first
}

struct BitmapFont {
    glyphs: [Option<Glyph>; 256],
    height: u32,
}

impl BitmapFont {
    fn from_bdf(data: &[u8]) -> Self {
        let mut glyphs = std::array::from_fn(|_| None);
        let mut height = 0u32;
        let lines: Vec<&[u8]> = data.split(|b| *b == b'\n').collect();
        let mut i = 0;
        while i < lines.len() {
            if !lines[i].starts_with(b"STARTCHAR") {
                i += 1;
                continue;
            }
            let mut encoding: Option<u32> = None;
            let mut bbx: Option<(u32, u32)> = None;
            let mut bitmap: Vec<u8> = Vec::new();
            let mut in_bitmap = false;
            i += 1;
            while i < lines.len() {
                let l = lines[i];
                if l.starts_with(b"ENCODING") {
                    encoding = l
                        .split(|b| *b == b' ')
                        .nth(1)
                        .and_then(|v| std::str::from_utf8(v).ok())
                        .and_then(|v| v.parse::<u32>().ok());
                } else if l.starts_with(b"BBX") {
                    let mut parts = l.split(|b| *b == b' ');
                    parts.next(); // BBX
                    let w = parts
                        .next()
                        .and_then(|v| std::str::from_utf8(v).ok())
                        .and_then(|v| v.parse::<u32>().ok())
                        .unwrap_or(0);
                    let h = parts
                        .next()
                        .and_then(|v| std::str::from_utf8(v).ok())
                        .and_then(|v| v.parse::<u32>().ok())
                        .unwrap_or(0);
                    // xoffset/yoffset are parsed but unused: every glyph shares one baseline.
                    let _ = parts.next();
                    let _ = parts.next();
                    bbx = Some((w, h));
                    if height == 0 {
                        height = h;
                    }
                } else if l.starts_with(b"BITMAP") {
                    in_bitmap = true;
                    bitmap = Vec::new();
                } else if l.starts_with(b"ENDCHAR") {
                    if let Some(enc) = encoding {
                        if enc < 256 {
                            if let Some((w, _h)) = bbx {
                                glyphs[enc as usize] = Some(Glyph { width: w, bitmap });
                            }
                        }
                    }
                    break;
                } else if in_bitmap {
                    if let Some(Ok(row)) = std::str::from_utf8(l)
                        .ok()
                        .map(|v| u8::from_str_radix(v.trim(), 16))
                    {
                        bitmap.push(row);
                    }
                }
                i += 1;
            }
        }
        BitmapFont { glyphs, height }
    }

    fn glyph(&self, c: char) -> Option<&Glyph> {
        self.glyphs[c as usize].as_ref()
    }
}

fn put_pixel(img: &mut RgbaImage, x: i64, y: i64, color: Rgba<u8>) {
    if x < 0 || y < 0 || x >= img.width() as i64 || y >= img.height() as i64 {
        return;
    }
    img.put_pixel(x as u32, y as u32, color);
}

fn draw_glyph(img: &mut RgbaImage, left: i64, top: i64, glyph: &Glyph, color: Rgba<u8>) {
    for (row, &byte) in glyph.bitmap.iter().enumerate() {
        let y = top + row as i64;
        for bit in 0..glyph.width as i64 {
            if byte & (0x80u8 >> bit) != 0 {
                put_pixel(img, left + bit, y, color);
            }
        }
    }
}

pub fn draw_area_preview_at(img: &mut RgbaImage, name: &str, rect: Rect) {
    let Some(mean_luminance) = mean_rect_relative_luminance(img, rect) else {
        return;
    };
    let white_contrast = 1.05 / (mean_luminance + 0.05);
    let black_contrast = (mean_luminance + 0.05) / 0.05;
    let color = if white_contrast >= black_contrast {
        Rgba([255, 255, 255, 255])
    } else {
        Rgba([0, 0, 0, 255])
    };

    let chars: Vec<char> = name.chars().collect();
    let character_count = chars.len();
    if character_count == 0 {
        return;
    }
    let font = BitmapFont::from_bdf(FONT_BDF);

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

fn linear_channel(value: u8) -> f32 {
    let value = value as f32 / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn mean_rect_relative_luminance(img: &RgbaImage, rect: Rect) -> Option<f32> {
    let x = rect.x.max(0) as u32;
    let y = rect.y.max(0) as u32;
    if x >= img.width() || y >= img.height() || rect.width == 0 || rect.height == 0 {
        return None;
    }
    let width = rect.width.min(img.width() - x);
    let height = rect.height.min(img.height() - y);
    if width == 0 || height == 0 {
        return None;
    }

    let mut sum = 0.0;
    let mut count = 0u32;
    for (_, _, pixel) in img.view(x, y, width, height).pixels() {
        sum += 0.2126 * linear_channel(pixel[0])
            + 0.7152 * linear_channel(pixel[1])
            + 0.0722 * linear_channel(pixel[2]);
        count += 1;
    }
    if count == 0 {
        None
    } else {
        Some(sum / count as f32)
    }
}
