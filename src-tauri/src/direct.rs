//! Helpers for native direct-file downloads.

use std::path::{Path, PathBuf};

use url::Url;

/// Pick a path that does not exist yet by adding a numeric suffix, like a
/// browser does. A direct download never overwrites an existing file.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    for n in 1..1000 {
        let next = if ext.is_empty() {
            format!("{stem} ({n})")
        } else {
            format!("{stem} ({n}).{ext}")
        };
        let candidate = dir.join(next);
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-{}.{ext}", crate::queue::now_secs()))
}

/// Partial file for one queue item. The id keeps two items that resolve to
/// the same final name from writing the same `.part` file.
pub fn part_path(final_path: &Path, id: u64) -> PathBuf {
    let name = final_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    final_path.with_file_name(format!("{name}.{id}.part"))
}

/// Derive a safe file name from a URL path or its query string.
pub fn filename_from_url(raw: &str) -> String {
    let fallback = format!("file-{}", crate::queue::now_secs());
    let Ok(url) = Url::parse(raw) else {
        return fallback;
    };
    let candidate = url
        .path_segments()
        .and_then(|segments| segments.filter(|s| !s.is_empty()).last())
        .map(|s| s.to_string())
        .filter(|s| s.contains('.'))
        .or_else(|| {
            url.query_pairs()
                .find(|(key, _)| key.eq_ignore_ascii_case("file") || key.eq_ignore_ascii_case("filename"))
                .map(|(_, value)| value.into_owned())
        })
        .unwrap_or_else(|| fallback.clone());
    let decoded = percent_decode(&candidate);
    let safe: String = decoded
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = safe.trim().trim_matches('.');
    if trimmed.is_empty() {
        fallback
    } else {
        let capped: String = trimmed.chars().take(180).collect();
        avoid_reserved_name(capped)
    }
}

/// CON, NUL, COM1 and friends are device names on Windows, so a file called
/// `CON.mp4` cannot be created. Prefix such names.
fn avoid_reserved_name(name: String) -> String {
    const RESERVED: &[&str] = &[
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7",
        "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if RESERVED.contains(&stem.as_str()) {
        format!("_{name}")
    } else {
        name
    }
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2])) {
                out.push(high * 16 + low);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filename_from_url_uses_path() {
        assert_eq!(
            filename_from_url("https://cdn.example.com/files/report%20final.pdf?token=abc"),
            "report final.pdf"
        );
    }

    #[test]
    fn filename_from_url_falls_back_to_query_or_timestamp() {
        assert_eq!(
            filename_from_url("https://example.com/download?file=my%20file.zip"),
            "my file.zip"
        );
        let generated = filename_from_url("https://example.com/");
        assert!(generated.starts_with("file-"), "got {generated}");
    }

    #[test]
    fn filename_from_url_sanitises_unsafe_characters() {
        assert_eq!(
            filename_from_url("https://example.com/video%3Cscript%3E.mp4"),
            "video_script_.mp4"
        );
        // Encoded separators become underscores, so no traversal survives.
        let traversal = filename_from_url("https://example.com/..%2F..%2Fsecret.mp4");
        assert!(!traversal.contains('/') && !traversal.contains('\\'), "got {traversal}");
        assert_eq!(traversal, "_.._secret.mp4");
    }

    #[test]
    fn unique_path_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("getta-direct-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = unique_path(&dir, "clip.mp4");
        assert_eq!(first.file_name().unwrap(), "clip.mp4");
        std::fs::write(&first, b"x").unwrap();
        let second = unique_path(&dir, "clip.mp4");
        assert_eq!(second.file_name().unwrap(), "clip (1).mp4");
        assert_ne!(first, second);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn part_path_is_per_item() {
        let final_path = PathBuf::from("out").join("clip.mp4");
        let a = part_path(&final_path, 1);
        let b = part_path(&final_path, 2);
        assert_ne!(a, b);
        assert_eq!(a.file_name().unwrap(), "clip.mp4.1.part");
        assert_eq!(a.parent(), final_path.parent());
    }

    #[test]
    fn filename_from_url_avoids_windows_device_names() {
        assert_eq!(filename_from_url("https://example.com/CON.mp4"), "_CON.mp4");
        assert_eq!(filename_from_url("https://example.com/com1.txt"), "_com1.txt");
        assert_eq!(filename_from_url("https://example.com/console.mp4"), "console.mp4");
    }

    #[test]
    fn filename_from_url_handles_invalid_input() {
        assert!(filename_from_url("not a url").starts_with("file-"));
    }
}
