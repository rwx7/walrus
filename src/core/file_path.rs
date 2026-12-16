use std::path::{Path, PathBuf};

/// Add a suffix to the file stem of `filename`.
/// Example: add_suffix("foo.png", "_part1") -> "foo_part1.png"
#[allow(dead_code)]
pub fn add_suffix(filename: &str, suffix: &str) -> String {
    let p = Path::new(filename);
    let parent = p.parent().unwrap_or_else(|| Path::new(""));
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let ext = p.extension().and_then(|e| e.to_str());

    let new_name = match ext {
        Some(ext) => format!("{}{}.{ext}", stem, suffix),
        None => format!("{}{}", stem, suffix),
    };

    let mut out = PathBuf::from(parent);
    out.push(new_name);
    out.to_string_lossy().into_owned()
}

/// Replace a leading $HOME with ~ for paths under the user's home directory.
/// Lexical: does not require the path to exist and does not resolve symlinks.
pub fn tildify(path: &std::path::Path) -> String {
    let s = path.to_string_lossy();
    if let Some(home) = std::env::var_os("HOME") {
        let home = home.to_string_lossy();
        let home = home.trim_end_matches('/');
        if !home.is_empty() {
            if s == home {
                return "~".to_string();
            }
            if let Some(rest) = s.strip_prefix(&format!("{home}/")) {
                return format!("~/{rest}");
            }
        }
    }
    s.into_owned()
}

#[cfg(test)]
mod tests {
    use super::{add_suffix, tildify};
    use std::path::Path;

    #[test]
    fn tildifies_home_and_children() {
        let home = std::env::var("HOME").unwrap();
        assert_eq!(tildify(Path::new(&home)), "~");
        assert_eq!(tildify(Path::new(&format!("{home}/a/b"))), "~/a/b");
    }

    #[test]
    fn tildify_is_lexical() {
        let home = std::env::var("HOME").unwrap();
        // nonexistent path still tildifies
        assert_eq!(
            tildify(Path::new(&format!("{home}/does_not_exist/x"))),
            "~/does_not_exist/x"
        );
        // outside home unchanged
        assert_eq!(tildify(Path::new("/tmp")), "/tmp");
        // prefix without separator must not match
        assert_eq!(tildify(Path::new(&format!("{home}x"))), format!("{home}x"));
    }

    #[test]
    fn adds_suffix_with_extension() {
        assert_eq!(add_suffix("foo.png", "_part1"), "foo_part1.png");
        assert_eq!(add_suffix("/tmp/foo.png", "_x"), "/tmp/foo_x.png");
    }

    #[test]
    fn adds_suffix_without_extension() {
        assert_eq!(add_suffix("foo", "_1"), "foo_1");
        assert_eq!(add_suffix("/a/b/.hidden", "_s"), "/a/b/.hidden_s");
    }
}
