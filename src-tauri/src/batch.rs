//! Batch import helpers.

use tauri::{Emitter, Manager};

use crate::models::StartOptions;

/// Read a text, JSON or HTML file and return unique http(s) links.
pub fn extract_links(path: &std::path::Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut links = Vec::new();
    for token in text.split(|c: char| {
        c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ',')
    }) {
        let token = token.trim().trim_end_matches([';', ')', ']']);
        if (token.starts_with("http://") || token.starts_with("https://"))
            && !links.iter().any(|l| l == token)
        {
            links.push(token.to_string());
        }
    }
    links.truncate(500);
    Ok(links)
}

pub fn enqueue_links(app: &tauri::AppHandle, links: Vec<String>) -> usize {
    let Some(state) = app.try_state::<crate::AppState>() else {
        return 0;
    };
    let quality = state
        .settings
        .lock()
        .map(|s| s.video_quality.clone())
        .unwrap_or_else(|_| "best".to_string());
    let mut added = 0usize;
    for url in links {
        let options = StartOptions {
            url: url.clone(),
            download_mode: "auto".to_string(),
            quality: quality.clone(),
            format_id: None,
            playlist_items: None,
            output_dir: None,
            start_at: None,
            priority: 0,
            speed_limit_mbps: 0,
            expected_sha256: None,
            group_id: None,
            after_id: None,
            preset_id: None,
            direct: false,
            filename_template: None,
        };
        if state
            .queue
            .start_counted(app, &options.url, &options)
            .map(|(_, inserted)| inserted)
            .unwrap_or(false)
        {
            added += 1;
        }
    }
    let _ = app.emit("queue-changed", state.queue.snapshot());
    added
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_file(name: &str, content: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("getta-batch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn extract_links_reads_text_json_and_html_and_dedupes() {
        let path = temp_file(
            "links.txt",
            "https://a.example/one\nhttps://a.example/one\n\"https://b.example/two\", <https://c.example/three>; not-a-link",
        );
        assert_eq!(
            extract_links(&path).unwrap(),
            vec![
                "https://a.example/one".to_string(),
                "https://b.example/two".to_string(),
                "https://c.example/three".to_string(),
            ]
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn extract_links_caps_at_500() {
        let content: String = (0..600)
            .map(|i| format!("https://example.com/{i}\n"))
            .collect();
        let path = temp_file("many.txt", &content);
        assert_eq!(extract_links(&path).unwrap().len(), 500);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn extract_links_rejects_missing_files() {
        let missing = std::env::temp_dir().join("getta-batch-does-not-exist.txt");
        let _ = std::fs::remove_file(&missing);
        assert!(extract_links(&missing).is_err());
    }
}
