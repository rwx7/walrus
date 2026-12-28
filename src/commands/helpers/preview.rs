use super::AreaAnalysis;
use image::{GenericImageView, Rgba, RgbaImage};

const GLYPH_SIZE: i64 = 7;
const GLYPH_SPACING: i64 = 1;

fn put_pixel(img: &mut RgbaImage, x: i64, y: i64, color: Rgba<u8>) {
    if x < 0 || y < 0 || x >= img.width() as i64 || y >= img.height() as i64 {
        return;
    }
    img.put_pixel(x as u32, y as u32, color);
}

fn draw_x(img: &mut RgbaImage, left: i64, top: i64, color: Rgba<u8>) {
    for offset in 0..GLYPH_SIZE {
        put_pixel(img, left + offset, top + offset, color);
        put_pixel(img, left + GLYPH_SIZE - 1 - offset, top + offset, color);
    }
}

fn draw_circle(img: &mut RgbaImage, left: i64, top: i64, color: Rgba<u8>) {
    let center_x = left + GLYPH_SIZE / 2;
    let center_y = top + GLYPH_SIZE / 2;
    let mut x = GLYPH_SIZE / 2;
    let mut y = 0;
    let mut error = 0;

    while x >= y {
        let points = [
            (x, y),
            (y, x),
            (-y, x),
            (-x, y),
            (-x, -y),
            (-y, -x),
            (y, -x),
            (x, -y),
        ];
        for (dx, dy) in points {
            put_pixel(img, center_x + dx, center_y + dy, color);
        }
        y += 1;
        if error <= 0 {
            error += 2 * y + 1;
        }
        if error > 0 {
            x -= 1;
            error -= 2 * x + 1;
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

fn mean_relative_luminance(img: &RgbaImage, area: &AreaAnalysis) -> Option<f32> {
    let x = area.rect.x.max(0) as u32;
    let y = area.rect.y.max(0) as u32;
    if x >= img.width() || y >= img.height() || area.rect.width == 0 || area.rect.height == 0 {
        return None;
    }
    let width = area.rect.width.min(img.width() - x);
    let height = area.rect.height.min(img.height() - y);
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

pub fn draw_area_preview(img: &mut RgbaImage, area: &AreaAnalysis) {
    let Some(mean_luminance) = mean_relative_luminance(img, area) else {
        return;
    };
    let white_contrast = 1.05 / (mean_luminance + 0.05);
    let black_contrast = (mean_luminance + 0.05) / 0.05;
    let color = if white_contrast >= black_contrast {
        Rgba([255, 255, 255, 255])
    } else {
        Rgba([0, 0, 0, 255])
    };

    let character_count = area.name.chars().count() as i64;
    if character_count == 0 {
        return;
    }
    let total_width = character_count * GLYPH_SIZE + (character_count - 1) * GLYPH_SPACING;
    let start_x = area.rect.x as i64 + (area.rect.width as i64 - total_width) / 2;
    let start_y = area.rect.y as i64 + (area.rect.height as i64 - GLYPH_SIZE) / 2;

    for (index, _) in area.name.chars().enumerate() {
        let left = start_x + index as i64 * (GLYPH_SIZE + GLYPH_SPACING);
        if index % 2 == 0 {
            draw_x(img, left, start_y, color);
        } else {
            draw_circle(img, left, start_y, color);
        }
    }
}
