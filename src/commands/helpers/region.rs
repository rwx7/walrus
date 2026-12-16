//! Shared region-rect parsing (px or percent) used by airo-adjacent commands.

use crate::core::dim::{parse_dim, Rect};
use anyhow::{anyhow, Result};

pub fn parse_region_rect(
    spec: &str,
    total_width: u32,
    total_height: u32,
) -> Result<Rect> {
    let r = Rect::from_percentage_str(spec, total_width, total_height)
        .ok_or_else(|| anyhow!("Invalid region spec: '{}'", spec))?;
    Ok(r)
}

pub fn parse_size_str(s: &str) -> Result<(u32, u32)> {
    parse_dim(s).ok_or_else(|| anyhow!("Invalid size format: '{}'", s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_region_rect_percent_and_px() {
        let r = parse_region_rect("0,0,38%,100%", 1920, 30).unwrap();
        assert_eq!(r.width, (0.38_f64 * 1920.0_f64).round() as u32);
        assert_eq!(r.height, 30);
        let r = parse_region_rect("0,0,100,30", 1920, 30).unwrap();
        assert_eq!(r.width, 100);
        assert_eq!(r.height, 30);
        assert!(parse_region_rect("bad", 1920, 30).is_err());
    }
}
