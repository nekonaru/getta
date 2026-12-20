//! Finished downloads, recorded in a single capped JSON file.

use std::path::{Path, PathBuf};

use crate::models::HistoryEntry;
use crate::storage;

const HISTORY_CAP: usize = 200;
static STATE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn history_path(data_dir: &Path) -> PathBuf {
    data_dir.join("history.json")
}

/// Guard for callers that replace the whole history file.
pub fn lock() -> std::sync::MutexGuard<'static, ()> {
    STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn list(data_dir: &Path) -> Vec<HistoryEntry> {
    storage::read_json_or_default(&history_path(data_dir))
}

pub fn push(data_dir: &Path, entry: HistoryEntry) {
    let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut entries = list(data_dir);
    entries.insert(0, entry);
    entries.truncate(HISTORY_CAP);
    let _ = storage::write_json_atomic(&history_path(data_dir), &entries);
}

/// Export the whole history as a JSON array.
pub fn export_json(data_dir: &Path, dest: &Path) -> std::io::Result<()> {
    let entries = list(data_dir);
    storage::write_json_atomic(dest, &entries)
}

/// Export the whole history as CSV. Unix seconds become a UTC ISO-like
/// stamp computed without a date library.
pub fn export_csv(data_dir: &Path, dest: &Path) -> std::io::Result<()> {
    let entries = list(data_dir);
    let mut out = String::from(
        "completed_at,title,platform,url,file_path,file_size_bytes,success,download_mode,quality,error\n",
    );
    for entry in entries {
        let row = [
            unix_to_utc(entry.completed_at),
            entry.title,
            entry.platform,
            entry.url,
            entry.file_path.unwrap_or_default(),
            entry.file_size_bytes.map(|n| n.to_string()).unwrap_or_default(),
            entry.success.to_string(),
            entry.download_mode.unwrap_or_default(),
            entry.quality.unwrap_or_default(),
            entry.error.unwrap_or_default(),
        ];
        out.push_str(&row.iter().map(|field| csv_cell(field)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    storage::write_text_atomic(dest, &out)
}

fn csv_cell(field: &str) -> String {
    // Spreadsheet formula injection: a cell starting with one of these
    // characters is interpreted as a formula when the CSV is opened.
    let safe = if field.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{}", field)
    } else {
        field.to_string()
    };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

fn unix_to_utc(secs: i64) -> String {
    // Days since epoch; proleptic Gregorian via Howard Hinnant's algorithm.
    let days = secs.div_euclid(86_400);
    let secs_of_day = secs.rem_euclid(86_400);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{:02}-{:02} {:02}:{:02}:{:02}", m, d, hour, minute, second)
}

pub fn clear(data_dir: &Path) -> std::io::Result<()> {
    let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    storage::write_json_atomic(&history_path(data_dir), &Vec::<HistoryEntry>::new())
}

/// Remove one entry by id. Returns true when an entry was removed.
pub fn remove(data_dir: &Path, id: &str) -> std::io::Result<bool> {
    let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let entries = list(data_dir);
    let before = entries.len();
    let kept: Vec<HistoryEntry> = entries.into_iter().filter(|e| e.id != id).collect();
    let removed = kept.len() != before;
    storage::write_json_atomic(&history_path(data_dir), &kept)?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, error: Option<&str>) -> HistoryEntry {
        HistoryEntry {
            id: id.to_string(),
            url: "https://example.com/v".to_string(),
            platform: "Web".to_string(),
            title: "a, b".to_string(),
            file_path: Some("C:/media/clip.mp4".to_string()),
            file_size_bytes: Some(1024),
            success: error.is_none(),
            error: error.map(str::to_string),
            completed_at: 0,
            thumbnail_url: None,
            quality: None,
            download_mode: None,
            tags: Vec::new(),
            rating: 0,
            note: String::new(),
            favorite: false,
            watch_later: false,
        }
    }

    #[test]
    fn csv_cell_neutralises_formulas_and_quotes() {
        assert_eq!(csv_cell("=1+1"), "'=1+1");
        assert_eq!(csv_cell("+cmd"), "'+cmd");
        assert_eq!(csv_cell("-2"), "'-2");
        assert_eq!(csv_cell("@x"), "'@x");
        assert_eq!(csv_cell("plain"), "plain");
        assert_eq!(csv_cell("a,b"), "\"a,b\"");
        assert_eq!(csv_cell("say \"hi\""), "\"say \"\"hi\"\"\"");
    }

    #[test]
    fn export_csv_escapes_untrusted_fields() {
        let dir = std::env::temp_dir().join(format!("getta-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("history.csv");
        push(&dir, entry("1", Some("=HYPERLINK(\"x\")")));
        export_csv(&dir, &dest).unwrap();
        let text = std::fs::read_to_string(&dest).unwrap();
        assert!(text.contains("\"'=HYPERLINK"), "formula must be quoted: {text}");
        assert!(text.contains("\"a, b\""), "comma field must be quoted: {text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_is_capped() {
        let dir = std::env::temp_dir().join(format!("getta-cap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..(HISTORY_CAP + 5) {
            push(&dir, entry(&i.to_string(), None));
        }
        assert_eq!(list(&dir).len(), HISTORY_CAP);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
