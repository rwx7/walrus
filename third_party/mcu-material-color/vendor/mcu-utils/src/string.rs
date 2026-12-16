// <FILE>crates/mcu-utils/src/string.rs</FILE> - <DESC>Hex string conversion utilities for ARGB colors</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Fix panic on malformed hex input (F-012)</WCTX>
// <CLOG>Refactor to byte-based parsing, remove unwrap() calls, add edge case tests</CLOG>

use thiserror::Error;

/// Error type for hex color parsing failures.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ParseHexError {
    #[error("Invalid hex color format: {0}")]
    InvalidFormat(String),
    #[error("Invalid hex character: {0}")]
    InvalidCharacter(char),
}

/// Converts an ARGB color to a hex string.
///
/// Returns a 7-character string in the format "#RRGGBB" (uppercase).
/// The alpha channel is ignored for display purposes.
pub fn hex_from_argb(argb: u32) -> String {
    let r = (argb >> 16) & 0xFF;
    let g = (argb >> 8) & 0xFF;
    let b = argb & 0xFF;
    format!("#{:02X}{:02X}{:02X}", r, g, b)
}

/// Parses a hex color string to an ARGB value.
///
/// Accepts hex strings with or without leading `#`, in 3, 6, or 8 character formats.
/// - 3 chars: `#RGB` -> each digit doubled (e.g., `#F00` -> `#FF0000`)
/// - 6 chars: `#RRGGBB` -> standard format
/// - 8 chars: `#AARRGGBB` -> includes alpha channel
///
/// For 3 and 6 character formats, alpha defaults to 0xFF (fully opaque).
///
/// Returns an error for malformed input including non-ASCII characters,
/// wrong length, or invalid hex digits.
pub fn argb_from_hex(hex: &str) -> Result<u32, ParseHexError> {
    let hex = hex.trim_start_matches('#');
    let bytes = hex.as_bytes();

    // Validate that input is ASCII (required for hex parsing)
    // This also ensures byte length == char length
    if !hex.is_ascii() {
        return Err(ParseHexError::InvalidFormat(hex.to_string()));
    }

    let (r, g, b, a) = match bytes.len() {
        3 => {
            let r = parse_hex_byte(bytes[0])?;
            let g = parse_hex_byte(bytes[1])?;
            let b = parse_hex_byte(bytes[2])?;
            (r << 4 | r, g << 4 | g, b << 4 | b, 0xFF)
        }
        6 => {
            let r = parse_hex_byte_pair(bytes[0], bytes[1])?;
            let g = parse_hex_byte_pair(bytes[2], bytes[3])?;
            let b = parse_hex_byte_pair(bytes[4], bytes[5])?;
            (r, g, b, 0xFF)
        }
        8 => {
            let a = parse_hex_byte_pair(bytes[0], bytes[1])?;
            let r = parse_hex_byte_pair(bytes[2], bytes[3])?;
            let g = parse_hex_byte_pair(bytes[4], bytes[5])?;
            let b = parse_hex_byte_pair(bytes[6], bytes[7])?;
            (r, g, b, a)
        }
        _ => return Err(ParseHexError::InvalidFormat(hex.to_string())),
    };

    Ok((a << 24) | (r << 16) | (g << 8) | b)
}

/// Parses a single ASCII byte as a hex digit.
/// Returns the numeric value (0-15) or an error for invalid hex characters.
fn parse_hex_byte(b: u8) -> Result<u32, ParseHexError> {
    match b {
        b'0'..=b'9' => Ok((b - b'0') as u32),
        b'a'..=b'f' => Ok((b - b'a' + 10) as u32),
        b'A'..=b'F' => Ok((b - b'A' + 10) as u32),
        _ => Err(ParseHexError::InvalidCharacter(b as char)),
    }
}

/// Parses two ASCII bytes as a hex byte pair (e.g., "FF" -> 255).
fn parse_hex_byte_pair(high: u8, low: u8) -> Result<u32, ParseHexError> {
    let high_val = parse_hex_byte(high)?;
    let low_val = parse_hex_byte(low)?;
    Ok(high_val << 4 | low_val)
}

#[cfg(test)]
mod tests {
    use super::*;

    // hex_from_argb tests
    #[test]
    fn hex_from_argb_red() {
        assert_eq!(hex_from_argb(0xFFFF0000), "#FF0000");
    }

    #[test]
    fn hex_from_argb_green() {
        assert_eq!(hex_from_argb(0xFF00FF00), "#00FF00");
    }

    #[test]
    fn hex_from_argb_blue() {
        assert_eq!(hex_from_argb(0xFF0000FF), "#0000FF");
    }

    #[test]
    fn hex_from_argb_white() {
        assert_eq!(hex_from_argb(0xFFFFFFFF), "#FFFFFF");
    }

    #[test]
    fn hex_from_argb_black() {
        assert_eq!(hex_from_argb(0xFF000000), "#000000");
    }

    #[test]
    fn hex_from_argb_ignores_alpha() {
        assert_eq!(hex_from_argb(0x00FF5733), "#FF5733");
        assert_eq!(hex_from_argb(0x80FF5733), "#FF5733");
    }

    #[test]
    fn hex_from_argb_mixed_color() {
        assert_eq!(hex_from_argb(0xFF5733AA), "#5733AA");
    }

    // argb_from_hex tests - valid inputs
    #[test]
    fn argb_from_hex_with_hash() {
        assert_eq!(argb_from_hex("#FF0000").unwrap(), 0xFFFF0000);
    }

    #[test]
    fn argb_from_hex_without_hash() {
        assert_eq!(argb_from_hex("FF0000").unwrap(), 0xFFFF0000);
    }

    #[test]
    fn argb_from_hex_lowercase() {
        assert_eq!(argb_from_hex("#ff0000").unwrap(), 0xFFFF0000);
    }

    #[test]
    fn argb_from_hex_mixed_case() {
        assert_eq!(argb_from_hex("#Ff00aB").unwrap(), 0xFFFF00AB);
    }

    #[test]
    fn argb_from_hex_shorthand() {
        assert_eq!(argb_from_hex("#F00").unwrap(), 0xFFFF0000);
        assert_eq!(argb_from_hex("#0F0").unwrap(), 0xFF00FF00);
        assert_eq!(argb_from_hex("#00F").unwrap(), 0xFF0000FF);
        assert_eq!(argb_from_hex("#FFF").unwrap(), 0xFFFFFFFF);
        assert_eq!(argb_from_hex("#000").unwrap(), 0xFF000000);
    }

    #[test]
    fn argb_from_hex_shorthand_lowercase() {
        assert_eq!(argb_from_hex("#abc").unwrap(), 0xFFAABBCC);
    }

    #[test]
    fn argb_from_hex_eight_chars() {
        assert_eq!(argb_from_hex("#80FF0000").unwrap(), 0x80FF0000);
        assert_eq!(argb_from_hex("#00FFFFFF").unwrap(), 0x00FFFFFF);
    }

    // argb_from_hex tests - error cases
    #[test]
    fn argb_from_hex_invalid_length() {
        assert!(matches!(
            argb_from_hex("#F"),
            Err(ParseHexError::InvalidFormat(_))
        ));
        assert!(matches!(
            argb_from_hex("#FF"),
            Err(ParseHexError::InvalidFormat(_))
        ));
        assert!(matches!(
            argb_from_hex("#FFFF"),
            Err(ParseHexError::InvalidFormat(_))
        ));
        assert!(matches!(
            argb_from_hex("#FFFFF"),
            Err(ParseHexError::InvalidFormat(_))
        ));
        assert!(matches!(
            argb_from_hex("#FFFFFFFFF"),
            Err(ParseHexError::InvalidFormat(_))
        ));
    }

    #[test]
    fn argb_from_hex_invalid_chars() {
        assert!(matches!(
            argb_from_hex("#GGG"),
            Err(ParseHexError::InvalidCharacter('G'))
        ));
        assert!(matches!(
            argb_from_hex("#ZZZZZZ"),
            Err(ParseHexError::InvalidCharacter('Z'))
        ));
    }

    #[test]
    fn argb_from_hex_empty() {
        assert!(matches!(
            argb_from_hex(""),
            Err(ParseHexError::InvalidFormat(_))
        ));
        assert!(matches!(
            argb_from_hex("#"),
            Err(ParseHexError::InvalidFormat(_))
        ));
    }

    #[test]
    fn argb_from_hex_non_ascii_returns_error() {
        // Multi-byte UTF-8 characters should return InvalidFormat, not panic
        assert!(matches!(
            argb_from_hex("\u{00E9}\u{00E9}\u{00E9}"), // "eee" with accents (3 chars, 6 bytes)
            Err(ParseHexError::InvalidFormat(_))
        ));
        assert!(matches!(
            argb_from_hex("#\u{1F600}00"), // Emoji in hex string
            Err(ParseHexError::InvalidFormat(_))
        ));
        assert!(matches!(
            argb_from_hex("\u{4E2D}\u{6587}"), // Chinese characters
            Err(ParseHexError::InvalidFormat(_))
        ));
        assert!(matches!(
            argb_from_hex("#\u{00FF}0000"), // Non-ASCII byte in middle
            Err(ParseHexError::InvalidFormat(_))
        ));
    }

    #[test]
    fn argb_from_hex_whitespace_in_content() {
        // Whitespace within hex content is invalid
        assert!(matches!(
            argb_from_hex("FF 000"),
            Err(ParseHexError::InvalidCharacter(' '))
        ));
        assert!(matches!(
            argb_from_hex("#FF\t000"),
            Err(ParseHexError::InvalidCharacter('\t'))
        ));
    }

    #[test]
    fn argb_from_hex_special_chars() {
        // Special ASCII chars that are not valid hex
        assert!(matches!(
            argb_from_hex("#!@#$%^"),
            Err(ParseHexError::InvalidCharacter(_))
        ));
        assert!(matches!(
            argb_from_hex("------"),
            Err(ParseHexError::InvalidCharacter('-'))
        ));
    }

    // Round-trip tests
    #[test]
    fn roundtrip_conversion() {
        let colors = [0xFFFF0000, 0xFF00FF00, 0xFF0000FF, 0xFFABCDEF, 0xFF123456];
        for color in colors {
            let hex = hex_from_argb(color);
            let back = argb_from_hex(&hex).unwrap();
            // Note: alpha is always 0xFF when parsing 6-char hex
            assert_eq!(back, color | 0xFF000000);
        }
    }
}

// <FILE>crates/mcu-utils/src/string.rs</FILE> - <DESC>Hex string conversion utilities for ARGB colors</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
