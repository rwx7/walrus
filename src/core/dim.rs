// base-only build: items used solely by wallpaper-gated commands

#![cfg_attr(not(feature = "wallpaper"), allow(dead_code))]
use serde::{Deserialize, Serialize};

/// A simple rectangle structure for 2D graphics operations.
/// This replaces imageproc::rect::Rect to reduce dependencies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    /// Convert a string with percentages to Rect. Format: "x%,y%,width%,height%"
    /// Percentages are relative to the given total width and height. If unit does
    /// not end with '%', it is treated as absolute pixels.
    pub fn from_percentage_str(s: &str, total_width: u32, total_height: u32) -> Option<Rect> {
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() != 4 {
            return None;
        }
        let parse_pct = |val: &str, max: u32| -> Option<u32> {
            if let Some(pct_str) = val.strip_suffix('%') {
                let pct = pct_str.parse::<f32>().ok()?;
                Some(((pct / 100.0) * (max as f32)).round() as u32)
            } else {
                val.parse::<u32>().ok()
            }
        };
        let x = parse_pct(parts[0], total_width)? as i32;
        let y = parse_pct(parts[1], total_height)? as i32;
        let width = parse_pct(parts[2], total_width)?;
        let height = parse_pct(parts[3], total_height)?;
        Some(Rect {
            x,
            y,
            width,
            height,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

impl Resolution {}

impl std::str::FromStr for Resolution {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some((width, height)) = parse_dim(s) {
            Ok(Resolution { width, height })
        } else {
            Err(())
        }
    }
}

pub fn parse_dim(s: &str) -> Option<(u32, u32)> {
    let parts: Vec<&str> = s.split('x').collect();
    if parts.len() != 2 {
        return None;
    }
    let width = parts[0].parse::<u32>().ok()?;
    let height = parts[1].parse::<u32>().ok()?;
    Some((width, height))
}


