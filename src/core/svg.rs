use anyhow::Result;

/// Generates an SVG path element for a rounded rectangle with per-corner radii and optional border.
///
/// Border behavior:
/// - Positive border_width: Path is inset by border_width/2, stroke is inside the rect
/// - Negative border_width: Path is outset by |border_width|/2, stroke extends outside the rect
/// - Zero border_width: No stroke, path matches rect exactly
///
/// # Arguments
/// * `rect` - The rectangle dimensions and position
/// * `corners` - Corner radii configuration
/// * `fill` - Fill color or gradient reference (e.g., "url(#gradient)" or "#rrggbb")
/// * `border_width` - Border stroke width (positive for inset, negative for outset, 0 for none)
/// * `border_hex` - Border color as hex string (e.g., "#rrggbb" or "#rrggbbaa")
///
/// # Returns
/// SVG `<path>` element as a string
///
/// # Example
/// ```
/// # fn main() -> anyhow::Result<()> {
/// use walrus::core::dim::Rect;
/// use walrus::config::Corner;
/// use walrus::core::svg::rounded_rect_path;
/// let rect = Rect { x: 10, y: 10, width: 100, height: 50 };
/// let corners = Corner { top_left: 5, top_right: 5, bottom_left: 5, bottom_right: 5 };
/// let svg = rounded_rect_path(&rect, &corners, "url(#myGradient)", 2.0, "#000000")?;  // Inset border
/// let svg = rounded_rect_path(&rect, &corners, "url(#myGradient)", -2.0, "#000000")?; // Outset border
/// # Ok(())
/// # }
/// ```
#[allow(dead_code)]
pub fn rounded_rect_path(
    rect: &crate::core::dim::Rect,
    corners: &crate::config::Corner,
    fill: &str,
    border_width: f32,
    border_hex: &str,
) -> Result<String> {
    let inset_amount = border_width / 2.0; // Positive: inset, Negative: outset
    let x = rect.x as f32 + inset_amount;
    let y = rect.y as f32 + inset_amount;
    let w = rect.width as f32 - 2.0 * inset_amount;
    let h = rect.height as f32 - 2.0 * inset_amount;

    // Ensure dimensions don't go negative or zero
    if w <= 0.0 || h <= 0.0 {
        return Err(anyhow::anyhow!(
            "Border width magnitude too large for rectangle dimensions"
        ));
    }

    // Clamp each corner radius independently, accounting for adjusted dimensions
    let tl = ((corners.top_left as f32).min(w / 2.0).min(h / 2.0)).max(0.0);
    let tr = ((corners.top_right as f32).min(w / 2.0).min(h / 2.0)).max(0.0);
    let bl = ((corners.bottom_left as f32).min(w / 2.0).min(h / 2.0)).max(0.0);
    let br = ((corners.bottom_right as f32).min(w / 2.0).min(h / 2.0)).max(0.0);

    let k_tl = tl * 0.552;
    let k_tr = tr * 0.552;
    let k_bl = bl * 0.552;
    let k_br = br * 0.552;

    // Build path data
    let path_data = format!(
        "M {},{} L {},{} C {},{} {},{} {},{} L {},{} C {},{} {},{} {},{} L {},{} C {},{} {},{} {},{} L {},{} C {},{} {},{} {},{} Z",
        x + tl,
        y,
        x + w - tr,
        y,
        x + w - k_tr,
        y,
        x + w,
        y + k_tr,
        x + w,
        y + tr,
        x + w,
        y + h - br,
        x + w,
        y + h - k_br,
        x + w - k_br,
        y + h,
        x + w - br,
        y + h,
        x + bl,
        y + h,
        x + k_bl,
        y + h,
        x,
        y + h - k_bl,
        x,
        y + h - bl,
        x,
        y + tl,
        x,
        y + k_tl,
        x + k_tl,
        y,
        x + tl,
        y
    );

    // Build path element with fill and optional stroke
    let mut path_element = format!(r#"<path d="{}" fill="{}""#, path_data, fill);

    if border_width != 0.0 {
        path_element.push_str(&format!(
            r#" stroke="{}" stroke-width="{}""#,
            border_hex,
            border_width.abs()
        ));
    }

    path_element.push_str(" />");

    Ok(path_element)
}

/// Represents a single color stop in an SVG gradient
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct GradientStop {
    pub offset: f32,   // 0.0 to 1.0
    pub color: String, // hex color code (e.g., "#ff0000")
    pub opacity: f32,  // 0.0 to 1.0
}

/// Generates an SVG linear gradient definition (horizontal, left to right)
///
/// # Arguments
/// * `id` - Unique identifier for the gradient element
/// * `stops` - Vector of color stops with offset, color, and opacity
///
/// # Returns
/// SVG `<linearGradient>` element as a string
///
/// # Example
/// ```
/// # fn main() -> anyhow::Result<()> {
/// use walrus::core::svg::{GradientStop, gradient_horizontal_fill};
/// let stops = vec![
///     GradientStop { offset: 0.0, color: "#ff0000".to_string(), opacity: 1.0 },
///     GradientStop { offset: 1.0, color: "#0000ff".to_string(), opacity: 1.0 },
/// ];
/// let svg = gradient_horizontal_fill("grad1", &stops)?;
/// # Ok(())
/// # }
/// ```
#[allow(dead_code)]
pub fn gradient_horizontal_fill(id: &str, stops: &[GradientStop]) -> Result<String> {
    if stops.is_empty() {
        return Err(anyhow::anyhow!(
            "Gradient must have at least one color stop"
        ));
    }

    let mut gradient = format!(
        r#"<linearGradient id="{}" x1="0%" y1="0%" x2="100%" y2="0%">"#,
        id
    );

    for stop in stops {
        gradient.push_str(&format!(
            r#"<stop offset="{}%" style="stop-color:{};stop-opacity:{}" />"#,
            (stop.offset * 100.0) as i32,
            stop.color,
            stop.opacity
        ));
    }

    gradient.push_str("</linearGradient>");
    Ok(gradient)
}

/// Generates an SVG linear gradient definition (vertical, top to bottom)
///
/// # Arguments
/// * `id` - Unique identifier for the gradient element
/// * `stops` - Vector of color stops with offset, color, and opacity
///
/// # Returns
/// SVG `<linearGradient>` element as a string
///
/// # Example
/// ```
/// # fn main() -> anyhow::Result<()> {
/// use walrus::core::svg::{GradientStop, gradient_vertical_fill};
/// let stops = vec![
///     GradientStop { offset: 0.0, color: "#ff0000".to_string(), opacity: 1.0 },
///     GradientStop { offset: 1.0, color: "#0000ff".to_string(), opacity: 1.0 },
/// ];
/// let svg = gradient_vertical_fill("grad1", &stops)?;
/// # Ok(())
/// # }
/// ```
#[allow(dead_code)]
pub fn gradient_vertical_fill(id: &str, stops: &[GradientStop]) -> Result<String> {
    if stops.is_empty() {
        return Err(anyhow::anyhow!(
            "Gradient must have at least one color stop"
        ));
    }

    let mut gradient = format!(
        r#"<linearGradient id="{}" x1="0%" y1="0%" x2="0%" y2="100%">"#,
        id
    );

    for stop in stops {
        gradient.push_str(&format!(
            r#"<stop offset="{}%" style="stop-color:{};stop-opacity:{}" />"#,
            (stop.offset * 100.0) as i32,
            stop.color,
            stop.opacity
        ));
    }

    gradient.push_str("</linearGradient>");
    Ok(gradient)
}

/// Generates an SVG radial gradient definition (center outward)
///
/// # Arguments
/// * `id` - Unique identifier for the gradient element
/// * `stops` - Vector of color stops with offset, color, and opacity
/// * `cx` - Center X coordinate (0.0 to 1.0 as percentage)
/// * `cy` - Center Y coordinate (0.0 to 1.0 as percentage)
/// * `radius` - Gradient radius (0.0 to 1.0 as percentage)
///
/// # Returns
/// SVG `<radialGradient>` element as a string
///
/// # Example
/// ```
/// # fn main() -> anyhow::Result<()> {
/// use walrus::core::svg::{GradientStop, gradient_radial};
/// let stops = vec![
///     GradientStop { offset: 0.0, color: "#ffffff".to_string(), opacity: 1.0 },
///     GradientStop { offset: 1.0, color: "#000000".to_string(), opacity: 1.0 },
/// ];
/// let svg = gradient_radial("grad1", &stops, 0.5, 0.5, 0.5)?;
/// # Ok(())
/// # }
/// ```
#[allow(dead_code)]
pub fn gradient_radial(
    id: &str,
    stops: &[GradientStop],
    cx: f32,
    cy: f32,
    radius: f32,
) -> Result<String> {
    if stops.is_empty() {
        return Err(anyhow::anyhow!(
            "Gradient must have at least one color stop"
        ));
    }

    let mut gradient = format!(
        r#"<radialGradient id="{}" cx="{}%" cy="{}%" r="{}%">"#,
        id,
        (cx * 100.0) as i32,
        (cy * 100.0) as i32,
        (radius * 100.0) as i32
    );

    for stop in stops {
        gradient.push_str(&format!(
            r#"<stop offset="{}%" style="stop-color:{};stop-opacity:{}" />"#,
            (stop.offset * 100.0) as i32,
            stop.color,
            stop.opacity
        ));
    }

    gradient.push_str("</radialGradient>");
    Ok(gradient)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_horizontal_gradient() -> Result<()> {
        let stops = vec![
            GradientStop {
                offset: 0.0,
                color: "#ff0000".to_string(),
                opacity: 1.0,
            },
            GradientStop {
                offset: 1.0,
                color: "#0000ff".to_string(),
                opacity: 1.0,
            },
        ];

        let svg = gradient_horizontal_fill("grad1", &stops)?;

        assert!(svg.contains(r#"id="grad1""#));
        assert!(svg.contains(r#"x2="100%""#));
        assert!(svg.contains(r#"y1="0%""#));
        assert!(svg.contains("#ff0000"));
        assert!(svg.contains("#0000ff"));
        assert!(svg.starts_with("<linearGradient"));
        assert!(svg.ends_with("</linearGradient>"));
        Ok(())
    }

    #[test]
    fn test_vertical_gradient() -> Result<()> {
        let stops = vec![
            GradientStop {
                offset: 0.0,
                color: "#ff0000".to_string(),
                opacity: 1.0,
            },
            GradientStop {
                offset: 1.0,
                color: "#0000ff".to_string(),
                opacity: 1.0,
            },
        ];

        let svg = gradient_vertical_fill("grad2", &stops)?;

        assert!(svg.contains(r#"id="grad2""#));
        assert!(svg.contains(r#"y2="100%""#));
        assert!(svg.contains(r#"x1="0%""#));
        assert!(svg.contains("#ff0000"));
        assert!(svg.contains("#0000ff"));
        Ok(())
    }

    #[test]
    fn test_radial_gradient() -> Result<()> {
        let stops = vec![
            GradientStop {
                offset: 0.0,
                color: "#ffffff".to_string(),
                opacity: 1.0,
            },
            GradientStop {
                offset: 0.5,
                color: "#888888".to_string(),
                opacity: 0.8,
            },
            GradientStop {
                offset: 1.0,
                color: "#000000".to_string(),
                opacity: 1.0,
            },
        ];

        let svg = gradient_radial("grad3", &stops, 0.5, 0.5, 0.6)?;

        assert!(svg.contains(r#"id="grad3""#));
        assert!(svg.contains(r#"cx="50%""#));
        assert!(svg.contains(r#"cy="50%""#));
        assert!(svg.contains(r#"r="60%""#));
        assert!(svg.contains("#ffffff"));
        assert!(svg.contains("#000000"));
        assert!(svg.contains("stop-opacity:0.8"));
        Ok(())
    }

    #[test]
    fn test_empty_stops_returns_error() {
        let stops: Vec<GradientStop> = vec![];

        assert!(gradient_horizontal_fill("grad", &stops).is_err());
        assert!(gradient_vertical_fill("grad", &stops).is_err());
        assert!(gradient_radial("grad", &stops, 0.5, 0.5, 0.5).is_err());
    }

    #[test]
    fn test_multiple_stops() -> Result<()> {
        let stops = vec![
            GradientStop {
                offset: 0.0,
                color: "#ff0000".to_string(),
                opacity: 1.0,
            },
            GradientStop {
                offset: 0.5,
                color: "#00ff00".to_string(),
                opacity: 0.9,
            },
            GradientStop {
                offset: 1.0,
                color: "#0000ff".to_string(),
                opacity: 1.0,
            },
        ];

        let svg = gradient_horizontal_fill("grad_multi", &stops)?;

        assert!(svg.contains("#ff0000"));
        assert!(svg.contains("#00ff00"));
        assert!(svg.contains("#0000ff"));
        assert!(svg.contains("50%"));
        assert!(svg.contains("stop-opacity:0.9"));
        Ok(())
    }
}
