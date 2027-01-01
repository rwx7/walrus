use palette::Srgb;
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Wrapper around palette::Srgb that serializes to CSS hex string (#rrggbb)
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(dead_code)]
pub struct SerializableSrgb(pub Srgb);

impl Serialize for SerializableSrgb {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let rgb = self.0.into_components();
        let r = (rgb.0 * 255.0) as u8;
        let g = (rgb.1 * 255.0) as u8;
        let b = (rgb.2 * 255.0) as u8;
        let hex = format!("#{:02x}{:02x}{:02x}", r, g, b);
        serializer.serialize_str(&hex)
    }
}

/// Kitty terminal theme structure
#[derive(Debug, Serialize, Clone)]
#[allow(dead_code)]
pub struct KittyTheme {
    pub background: SerializableSrgb,
    pub background_fg: SerializableSrgb,
    pub cursor: SerializableSrgb,
    pub cursor_fg: SerializableSrgb,
    pub selection: SerializableSrgb,
    pub selection_fg: SerializableSrgb,
    pub ansi: AnsiColors,
    pub colors: Vec<SerializableSrgb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_tab: Option<SerializableSrgb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_tab_fg: Option<SerializableSrgb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inactive_tab: Option<SerializableSrgb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inactive_tab_fg: Option<SerializableSrgb>,
}

/// ANSI color names mapping
#[derive(Debug, Serialize, Clone)]
#[allow(dead_code)]
pub struct AnsiColors {
    pub black: SerializableSrgb,
    pub red: SerializableSrgb,
    pub green: SerializableSrgb,
    pub yellow: SerializableSrgb,
    pub blue: SerializableSrgb,
    pub magenta: SerializableSrgb,
    pub cyan: SerializableSrgb,
    pub white: SerializableSrgb,
    pub black_bright: SerializableSrgb,
    pub red_bright: SerializableSrgb,
    pub green_bright: SerializableSrgb,
    pub yellow_bright: SerializableSrgb,
    pub blue_bright: SerializableSrgb,
    pub magenta_bright: SerializableSrgb,
    pub cyan_bright: SerializableSrgb,
    pub white_bright: SerializableSrgb,
}

/// Parse a color value - either CSS hex (#rrggbb) or a reference to another field name
fn parse_color(
    value: &str,
    path: &std::path::Path,
    line_num: usize,
) -> Result<Option<Srgb>, String> {
    let value = value.trim();

    // Try to parse as hex color
    if value.starts_with('#') && value.len() == 7 {
        if let Ok(r) = u8::from_str_radix(&value[1..3], 16)
            && let Ok(g) = u8::from_str_radix(&value[3..5], 16)
            && let Ok(b) = u8::from_str_radix(&value[5..7], 16)
        {
            return Ok(Some(Srgb::new(
                r as f32 / 255.0,
                g as f32 / 255.0,
                b as f32 / 255.0,
            )));
        }
        return Err(format!(
            "{}: Invalid hex color format (line {}): '{}'",
            path.display(),
            line_num + 1,
            value
        ));
    }

    // If not hex, it might be a reference to another field - return None to process in pass 2
    Ok(None)
}

/// Parse a kitty theme file
#[allow(dead_code)]
pub fn parse_kitty_theme(path: &Path) -> Result<KittyTheme, String> {
    let content = fs::read_to_string(path).map_err(|e| format!("Failed to read file: {}", e))?;

    let mut colors: BTreeMap<u8, Srgb> = BTreeMap::new();
    let background: Option<Srgb>;
    let foreground: Option<Srgb>;
    let mut cursor: Option<Srgb> = None;
    let mut cursor_fg: Option<Srgb> = None;
    let mut selection: Option<Srgb> = None;
    let mut selection_fg: Option<Srgb> = None;
    let mut active_tab: Option<Srgb> = None;
    let mut active_tab_fg: Option<Srgb> = None;
    let mut inactive_tab: Option<Srgb> = None;
    let mut inactive_tab_fg: Option<Srgb> = None;

    // Store raw values (hex strings or field references) for pass 2
    let mut raw_values: BTreeMap<String, (String, usize)> = BTreeMap::new(); // (value, line_num)

    // Parse all key-value pairs
    for (line_num, line) in content.lines().enumerate() {
        let line = line.trim();

        // Skip empty lines and comments
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // Parse key-value pair
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }

        let key = parts[0];
        let value = parts[1]; // First token only, rest are comments

        raw_values.insert(key.to_string(), (value.to_string(), line_num));
    }

    // PASS 1: Parse hex colors for required and optional fields

    // Process required fields first
    if let Some((value, line_num)) = raw_values.get("background") {
        background = match parse_color(value, path, *line_num)? {
            Some(c) => Some(c),
            None => {
                return Err(format!(
                    "{}: Required field 'background' has invalid value (line {}): '{}'",
                    path.display(),
                    line_num + 1,
                    value
                ));
            }
        };
    } else {
        return Err("Missing required field: background".to_string());
    }

    if let Some((value, line_num)) = raw_values.get("foreground") {
        foreground = match parse_color(value, path, *line_num)? {
            Some(c) => Some(c),
            None => {
                return Err(format!(
                    "{}: Required field 'foreground' has invalid value (line {}): '{}'",
                    path.display(),
                    line_num + 1,
                    value
                ));
            }
        };
    } else {
        return Err("Missing required field: foreground".to_string());
    }

    // Process color0-color15 (required)
    for i in 0..16 {
        let key = format!("color{}", i);
        if let Some((value, line_num)) = raw_values.get(&key) {
            match parse_color(value, path, *line_num)? {
                Some(c) => {
                    colors.insert(i, c);
                }
                None => {
                    return Err(format!(
                        "{}: Required field '{}' has invalid value (line {}): '{}'",
                        path.display(),
                        key,
                        line_num + 1,
                        value
                    ));
                }
            }
        } else {
            return Err(format!("Missing required color: {}", key));
        }
    }

    // Process optional fields in pass 1
    if let Some((value, line_num)) = raw_values.get("cursor") {
        cursor = parse_color(value, path, *line_num)?;
    }
    if let Some((value, line_num)) = raw_values.get("cursor_foreground") {
        cursor_fg = parse_color(value, path, *line_num)?;
    }
    if let Some((value, line_num)) = raw_values.get("cursor_text_color") {
        cursor_fg = parse_color(value, path, *line_num)?;
    }
    if let Some((value, line_num)) = raw_values.get("selection_background") {
        selection = parse_color(value, path, *line_num)?;
    }
    if let Some((value, line_num)) = raw_values.get("selection_foreground") {
        selection_fg = parse_color(value, path, *line_num)?;
    }
    if let Some((value, line_num)) = raw_values.get("active_tab_background") {
        active_tab = parse_color(value, path, *line_num)?;
    }
    if let Some((value, line_num)) = raw_values.get("active_tab_foreground") {
        active_tab_fg = parse_color(value, path, *line_num)?;
    }
    if let Some((value, line_num)) = raw_values.get("inactive_tab_background") {
        inactive_tab = parse_color(value, path, *line_num)?;
    }
    if let Some((value, line_num)) = raw_values.get("inactive_tab_foreground") {
        inactive_tab_fg = parse_color(value, path, *line_num)?;
    }

    // PASS 2: Resolve field references for optional fields that are still None
    let field_lookup: BTreeMap<&str, Option<Srgb>> = vec![
        ("background", background),
        ("foreground", foreground),
        ("cursor", cursor),
        ("cursor_foreground", cursor_fg),
        ("selection_background", selection),
        ("selection_foreground", selection_fg),
        ("active_tab_background", active_tab),
        ("active_tab_foreground", active_tab_fg),
        ("inactive_tab_background", inactive_tab),
        ("inactive_tab_foreground", inactive_tab_fg),
    ]
    .into_iter()
    .collect();

    macro_rules! resolve_reference {
        ($field:ident, $field_name:expr) => {
            if $field.is_none() {
                if let Some((value, line_num)) = raw_values.get($field_name) {
                    if let Some(resolved) = field_lookup.get(value.as_str()) {
                        if let Some(color) = resolved {
                            $field = Some(*color);
                        } else {
                            eprintln!(
                                "{}: Warning: field '{}' references '{}' which is not available (line {})",
                                path.display(),
                                $field_name,
                                value,
                                line_num + 1
                            );
                        }
                    }
                }
            }
        };
    }

    resolve_reference!(cursor, "cursor");
    resolve_reference!(cursor_fg, "cursor_foreground");
    resolve_reference!(selection, "selection_background");
    resolve_reference!(selection_fg, "selection_foreground");
    resolve_reference!(active_tab, "active_tab_background");
    resolve_reference!(active_tab_fg, "active_tab_foreground");
    resolve_reference!(inactive_tab, "inactive_tab_background");
    resolve_reference!(inactive_tab_fg, "inactive_tab_foreground");

    // Set defaults for optional fields that are still None
    let bg = background.unwrap();
    let fg = foreground.unwrap();
    let selection = selection.unwrap_or(fg);
    let selection_fg = selection_fg.unwrap_or(bg);
    let cursor = cursor.unwrap_or(fg);
    let cursor_fg = cursor_fg.unwrap_or(bg);

    // Build ANSI colors map
    let ansi = AnsiColors {
        black: SerializableSrgb(colors[&0]),
        red: SerializableSrgb(colors[&1]),
        green: SerializableSrgb(colors[&2]),
        yellow: SerializableSrgb(colors[&3]),
        blue: SerializableSrgb(colors[&4]),
        magenta: SerializableSrgb(colors[&5]),
        cyan: SerializableSrgb(colors[&6]),
        white: SerializableSrgb(colors[&7]),
        black_bright: SerializableSrgb(colors[&8]),
        red_bright: SerializableSrgb(colors[&9]),
        green_bright: SerializableSrgb(colors[&10]),
        yellow_bright: SerializableSrgb(colors[&11]),
        blue_bright: SerializableSrgb(colors[&12]),
        magenta_bright: SerializableSrgb(colors[&13]),
        cyan_bright: SerializableSrgb(colors[&14]),
        white_bright: SerializableSrgb(colors[&15]),
    };

    // Build colors array
    let colors_array: Vec<SerializableSrgb> =
        (0..16).map(|i| SerializableSrgb(colors[&i])).collect();

    Ok(KittyTheme {
        background: SerializableSrgb(bg),
        background_fg: SerializableSrgb(fg),
        cursor: SerializableSrgb(cursor),
        cursor_fg: SerializableSrgb(cursor_fg),
        selection: SerializableSrgb(selection),
        selection_fg: SerializableSrgb(selection_fg),
        ansi,
        colors: colors_array,
        active_tab: active_tab.map(SerializableSrgb),
        active_tab_fg: active_tab_fg.map(SerializableSrgb),
        inactive_tab: inactive_tab.map(SerializableSrgb),
        inactive_tab_fg: inactive_tab_fg.map(SerializableSrgb),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn create_test_file(content: &str) -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(content.as_bytes()).unwrap();
        file.flush().unwrap();
        file
    }

    #[test]
    fn test_parse_basic_theme() {
        let content = r#"
background            #000000
foreground            #b3b3b3
cursor                #52ad70
cursor_foreground     #000000
selection_background  #4c52f8
selection_foreground  #ffffff
color0                #000000
color1                #cc5555
color2                #55cc55
color3                #cdcd55
color4                #5455cb
color5                #cc55cc
color6                #7acaca
color7                #cccccc
color8                #555555
color9                #ff5555
color10               #55ff55
color11               #ffff55
color12               #5555ff
color13               #ff55ff
color14               #55ffff
color15               #ffffff
"#;
        let file = create_test_file(content);
        let theme = parse_kitty_theme(file.path()).unwrap();
        assert_eq!(theme.ansi.black, SerializableSrgb(Srgb::new(0.0, 0.0, 0.0)));
        assert_eq!(theme.colors.len(), 16);
    }

    #[test]
    fn test_selection_foreground_default() {
        let content = r#"
background            #000000
foreground            #b3b3b3
cursor                #52ad70
cursor_foreground     #000000
selection_background  #4c52f8
color0                #000000
color1                #cc5555
color2                #55cc55
color3                #cdcd55
color4                #5455cb
color5                #cc55cc
color6                #7acaca
color7                #cccccc
color8                #555555
color9                #ff5555
color10               #55ff55
color11               #ffff55
color12               #5555ff
color13               #ff55ff
color14               #55ffff
color15               #ffffff
"#;
        let file = create_test_file(content);
        let theme = parse_kitty_theme(file.path()).unwrap();
        // selection_fg should default to background
        assert_eq!(
            theme.selection_fg,
            SerializableSrgb(Srgb::new(0.0, 0.0, 0.0))
        );
    }

    #[test]
    fn test_tab_style_block() {
        let content = r#"
background            #000000
foreground            #b3b3b3
cursor                #52ad70
cursor_foreground     #000000
selection_background  #4c52f8
color0                #000000
color1                #cc5555
color2                #55cc55
color3                #cdcd55
color4                #5455cb
color5                #cc55cc
color6                #7acaca
color7                #cccccc
color8                #555555
color9                #ff5555
color10               #55ff55
color11               #ffff55
color12               #5555ff
color13               #ff55ff
color14               #55ffff
color15               #ffffff

# START_AUTOGENERATED_TAB_STYLE
active_tab_foreground   #eeeeee
active_tab_background   #4c52f8
inactive_tab_foreground #b3b3b3
inactive_tab_background #000000
# END_AUTOGENERATED_TAB_STYLE
"#;
        let file = create_test_file(content);
        let theme = parse_kitty_theme(file.path()).unwrap();
        assert_eq!(
            theme.active_tab_fg,
            Some(SerializableSrgb(Srgb::new(
                238.0 / 255.0,
                238.0 / 255.0,
                238.0 / 255.0
            )))
        );
        assert_eq!(
            theme.active_tab,
            Some(SerializableSrgb(Srgb::new(
                76.0 / 255.0,
                82.0 / 255.0,
                248.0 / 255.0
            )))
        );
    }

    #[test]
    fn test_missing_required_field() {
        let content = r#"
background            #000000
cursor                #52ad70
cursor_foreground     #000000
selection_background  #4c52f8
color0                #000000
color1                #cc5555
color2                #55cc55
color3                #cdcd55
color4                #5455cb
color5                #cc55cc
color6                #7acaca
color7                #cccccc
color8                #555555
color9                #ff5555
color10               #55ff55
color11               #ffff55
color12               #5555ff
color13               #ff55ff
color14               #55ffff
color15               #ffffff
"#;
        let file = create_test_file(content);
        let result = parse_kitty_theme(file.path());
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .contains("Missing required field: foreground")
        );
    }

    #[test]
    fn test_missing_colors() {
        let content = r#"
background            #000000
foreground            #b3b3b3
cursor                #52ad70
cursor_foreground     #000000
selection_background  #4c52f8
color0                #000000
color1                #cc5555
color2                #55cc55
color3                #cdcd55
color4                #5455cb
color5                #cc55cc
color6                #7acaca
color7                #cccccc
color8                #555555
color9                #ff5555
color10               #55ff55
color11               #ffff55
color12               #5555ff
color13               #ff55ff
color14               #55ffff
"#;
        let file = create_test_file(content);
        let result = parse_kitty_theme(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn test_gap_in_colors() {
        let content = r#"
background            #000000
foreground            #b3b3b3
cursor                #52ad70
cursor_foreground     #000000
selection_background  #4c52f8
color0                #000000
color1                #cc5555
color2                #55cc55
color3                #cdcd55
color4                #5455cb
color5                #cc55cc
color6                #7acaca
color7                #cccccc
color8                #555555
color9                #ff5555
color10               #55ff55
color11               #ffff55
color12               #5555ff
color13               #ff55ff
color14               #55ffff
color16               #ffffff
"#;
        let file = create_test_file(content);
        let result = parse_kitty_theme(file.path());
        assert!(result.is_err());
    }

    #[test]
    fn test_comments_and_whitespace() {
        let content = r#"
# This is a comment
background            #000000
foreground            #b3b3b3  # inline comment
cursor                #52ad70
cursor_foreground     #000000
selection_background  #4c52f8

color0                #000000
color1                #cc5555
color2                #55cc55
color3                #cdcd55
color4                #5455cb
color5                #cc55cc
color6                #7acaca
color7                #cccccc
color8                #555555
color9                #ff5555
color10               #55ff55
color11               #ffff55
color12               #5555ff
color13               #ff55ff
color14               #55ffff
color15               #ffffff
"#;
        let file = create_test_file(content);
        let theme = parse_kitty_theme(file.path()).unwrap();
        assert_eq!(theme.background, SerializableSrgb(Srgb::new(0.0, 0.0, 0.0)));
        assert_eq!(
            theme.background_fg,
            SerializableSrgb(Srgb::new(179.0 / 255.0, 179.0 / 255.0, 179.0 / 255.0))
        );
    }
}
