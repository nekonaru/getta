//! Link analysis: preview metadata without downloading.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use tauri::Manager;

use crate::models::Analysis;
use crate::platform;
use crate::queue::{metadata_args, validate_url};
use crate::ytdlp;
use crate::AppState;

pub async fn analyze(app: &tauri::AppHandle, url: &str) -> Result<Analysis, String> {
    validate_url(url)?;
    let trimmed = validate_url(url)?;
    let is_search = trimmed.to_ascii_lowercase().starts_with("ytsearch");
    let platform_name = if is_search {
        "YouTube Search".to_string()
    } else {
        platform::detect(&trimmed).display_name
    };
    if !is_search {
        let platform_info = platform::detect(&trimmed);
        if !platform_info.supported {
            return Ok(Analysis {
                platform: platform_info.display_name,
                supported: false,
                title: None,
                author: None,
                thumbnail_url: None,
                duration_seconds: None,
                media_kind: None,
                is_playlist: false,
                entry_count: None,
                qualities: Vec::new(),
                playlist_entries: Vec::new(),
            });
        }
    }

    let settings = app
        .try_state::<AppState>()
        .and_then(|state| state.settings.lock().ok().map(|guard| guard.clone()))
        .unwrap_or_default();
    let data_dir = app
        .try_state::<AppState>()
        .map(|state| state.data_dir.clone())
        .unwrap_or_else(|| PathBuf::from("."));
    let ytdlp_path = ytdlp::locate_ytdlp(settings.ytdlp_path.as_deref(), &data_dir)
        .ok_or_else(|| "The download engine is not installed. Install it in Settings, Engine.".to_string())?;

    let mut command = tokio::process::Command::new(&ytdlp_path);
    command
        .args([
            "--no-colors",
            "--flat-playlist",
            "--dump-single-json",
            "--no-warnings",
        ])
        .args(metadata_args(&settings))
        .arg("--")
        .arg(trimmed)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PYTHONUTF8", "1")
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH")
        .kill_on_drop(true);
    ytdlp::hide_console_tokio(&mut command);

    let output = tokio::time::timeout(Duration::from_secs(45), command.output())
        .await
        .map_err(|_| "Timed out while reading this link.".to_string())?
        .map_err(|e| format!("Could not run yt-dlp: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail = stderr
            .lines()
            .rev()
            .find(|l| l.trim().starts_with("ERROR:"))
            .or_else(|| stderr.lines().rev().find(|l| !l.trim().is_empty()))
            .unwrap_or("yt-dlp failed");
        return Err(tail.trim().to_string());
    }

    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Could not parse the engine response: {e}"))?;

    Ok(analysis_from_json(&value, &platform_name))
}

fn analysis_from_json(value: &serde_json::Value, platform_name: &str) -> Analysis {
    let entries = value.get("entries").and_then(|e| e.as_array());
    let is_playlist = entries.is_some();
    let entry_count = entries.map(|e| e.len() as u32);

    fn clip_title(text: &str) -> String {
        let mut t: String = text.chars().take(180).collect();
        if text.chars().count() > 180 {
            t.push('…');
        }
        t
    }

    let playlist_entries: Vec<crate::models::PlaylistEntry> = entries
        .map(|e| {
            e.iter()
                .take(200)
                .enumerate()
                .map(|(i, entry)| crate::models::PlaylistEntry {
                    index: (i + 1) as u32,
                    title: entry
                        .get("title")
                        .and_then(|v| v.as_str())
                        .map(clip_title)
                        .unwrap_or_else(|| "(untitled)".to_string()),
                    url: entry
                        .get("url")
                        .and_then(|v| v.as_str())
                        .or_else(|| entry.get("webpage_url").and_then(|v| v.as_str()))
                        .map(String::from)
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();

    // For playlists, preview the first entry rather than nothing.
    let focus: &serde_json::Value = if is_playlist {
        value.get("entries").and_then(|e| e.get(0)).unwrap_or(value)
    } else {
        value
    };

    let title = value.get("title").and_then(|v| v.as_str()).map(String::from)
        .or_else(|| focus.get("title").and_then(|v| v.as_str()).map(String::from));
    let author = value.get("uploader").and_then(|v| v.as_str()).map(String::from)
        .or_else(|| value.get("channel").and_then(|v| v.as_str()).map(String::from))
        .or_else(|| focus.get("uploader").and_then(|v| v.as_str()).map(String::from));
    let thumbnail_url = value.get("thumbnail").and_then(|v| v.as_str()).map(String::from)
        .or_else(|| focus.get("thumbnail").and_then(|v| v.as_str()).map(String::from));
    let duration_seconds = value.get("duration").and_then(|v| v.as_f64())
        .or_else(|| focus.get("duration").and_then(|v| v.as_f64()));
    let media_kind = value.get("_type").and_then(|v| v.as_str()).map(String::from);

    // Collect unique resolutions from the format list for the quality picker.
    let mut heights: HashMap<u32, (u32, Option<String>)> = HashMap::new();
    if let Some(formats) = value.get("formats").and_then(|f| f.as_array()) {
        for format in formats {
            let height = format.get("height").and_then(|v| v.as_u64()).map(|h| h as u32);
            let width = format.get("width").and_then(|v| v.as_u64()).map(|w| w as u32);
            let ext = format.get("ext").and_then(|v| v.as_str()).map(String::from);
            if let Some(h) = height {
                if h >= 144 {
                    heights.entry(h).or_insert((width.unwrap_or(0), ext));
                }
            }
        }
    }
    let mut qualities: Vec<crate::models::VideoQuality> = heights
        .into_iter()
        .map(|(h, (w, ext))| crate::models::VideoQuality {
            label: format!("{h}p"),
            width: Some(w),
            height: Some(h),
            format: ext,
        })
        .collect();
    qualities.sort_by_key(|q| std::cmp::Reverse(q.height.unwrap_or(0)));

    Analysis {
        platform: platform_name.to_string(),
        supported: true,
        title,
        author,
        thumbnail_url,
        duration_seconds,
        media_kind,
        is_playlist,
        entry_count,
        qualities,
        playlist_entries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analysis_reads_playlist_entries_and_formats() {
        let value = serde_json::json!({
            "title": "List",
            "entries": [
                {"title": "One", "url": "https://example.com/1"},
                {"title": "Two", "url": "https://example.com/2"}
            ],
            "formats": [
                {"height": 1080, "width": 1920, "ext": "mp4"},
                {"height": 720, "width": 1280, "ext": "mp4"}
            ]
        });
        let analysis = analysis_from_json(&value, "Web");
        assert!(analysis.is_playlist);
        assert_eq!(analysis.entry_count, Some(2));
        assert_eq!(analysis.playlist_entries.len(), 2);
        assert_eq!(analysis.qualities.first().and_then(|q| q.height), Some(1080));
    }

    #[test]
    fn analysis_clips_long_titles() {
        let long = "x".repeat(300);
        let value = serde_json::json!({"entries": [{"title": long, "url": "https://example.com/1"}]});
        let analysis = analysis_from_json(&value, "Web");
        let title = &analysis.playlist_entries[0].title;
        assert_eq!(title.chars().count(), 181, "180 chars plus the ellipsis");
    }
}
