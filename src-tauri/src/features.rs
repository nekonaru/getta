//! Extra local features: library metadata, backup, audit log, health checks
//! and offline exports. Every operation stays inside the app data directory
//! unless the user explicitly picks a path.

use std::path::{Path, PathBuf};

use crate::history;
use crate::storage;

fn audit_path(data_dir: &Path) -> PathBuf {
    data_dir.join("audit.jsonl")
}

pub fn audit(data_dir: &Path, action: &str, detail: &str) {
    let line = serde_json::json!({
        "at": crate::queue::now_secs(),
        "action": action,
        "detail": detail,
    })
    .to_string();
    let path = audit_path(data_dir);
    if let Ok(meta) = std::fs::metadata(&path) {
        // Keep the local audit log bounded so long sessions do not grow it
        // without limit.
        if meta.len() > 2 * 1024 * 1024 {
            let rotated = path.with_extension("old.jsonl");
            let _ = std::fs::rename(&path, &rotated);
        }
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        use std::io::Write;
        let _ = writeln!(file, "{line}");
    }
}

pub fn read_audit(data_dir: &Path) -> Vec<String> {
    std::fs::read_to_string(audit_path(data_dir))
        .unwrap_or_default()
        .lines()
        .rev()
        .take(500)
        .map(str::to_string)
        .collect()
}

pub fn patch_history(
    data_dir: &Path,
    id: &str,
    tags: Option<Vec<String>>,
    rating: Option<u8>,
    note: Option<String>,
    favorite: Option<bool>,
    watch_later: Option<bool>,
) -> Result<bool, String> {
    let _guard = crate::history::lock();
    let mut entries = history::list(data_dir);
    let Some(entry) = entries.iter_mut().find(|e| e.id == id) else {
        return Ok(false);
    };
    if let Some(value) = tags {
        entry.tags = value
            .into_iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .take(20)
            .collect();
    }
    if let Some(value) = rating {
        entry.rating = value.min(5);
    }
    if let Some(value) = note {
        entry.note = value.chars().take(2000).collect();
    }
    if let Some(value) = favorite {
        entry.favorite = value;
    }
    if let Some(value) = watch_later {
        entry.watch_later = value;
    }
    storage::write_json_atomic(&data_dir.join("history.json"), &entries)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Apply a name template to selected history rows and move the files on disk.
/// The state file is written before any file is moved; if a move fails the
/// state is rolled back so paths always match what exists on disk.
pub fn batch_rename(data_dir: &Path, ids: &[String], template: &str) -> Result<usize, String> {
    let _guard = crate::history::lock();
    let mut entries = history::list(data_dir);
    let mut plan: Vec<(usize, PathBuf, PathBuf)> = Vec::new();
    // Targets chosen earlier in this plan do not exist on disk yet, so a
    // plain exists() check would let two entries claim the same name.
    let mut reserved: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for (index, entry) in entries.iter().enumerate() {
        if !ids.contains(&entry.id) {
            continue;
        }
        let Some(old) = entry.file_path.clone() else { continue };
        let source = PathBuf::from(&old);
        let Some(parent) = source.parent() else { continue };
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_string();
        let stem = source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let rendered = template
            .replace("{title}", &entry.title)
            .replace("{platform}", &entry.platform)
            .replace("{id}", &sanitize_segment(&entry.id))
            .replace("{old}", &stem)
            .replace("{ext}", &ext);
        let safe = sanitize_segment(&rendered);
        if safe.is_empty() {
            continue;
        }
        let mut target = parent.join(format!("{safe}.{ext}"));
        let mut counter = 1;
        while target != source && (target.exists() || reserved.contains(&target)) {
            target = parent.join(format!("{safe} ({counter}).{ext}"));
            counter += 1;
        }
        if target != source {
            reserved.insert(target.clone());
            plan.push((index, source, target));
        }
    }
    if plan.is_empty() {
        return Ok(0);
    }
    for (index, _, target) in &plan {
        entries[*index].file_path = Some(target.to_string_lossy().into_owned());
    }
    let path = data_dir.join("history.json");
    storage::write_json_atomic(&path, &entries).map_err(|e| e.to_string())?;
    let mut changed = 0usize;
    for (index, source, target) in &plan {
        if std::fs::rename(source, target).is_ok() {
            changed += 1;
        } else {
            // Keep state consistent with the file that actually exists.
            entries[*index].file_path = Some(source.to_string_lossy().into_owned());
        }
    }
    if changed != plan.len() {
        let _ = storage::write_json_atomic(&path, &entries);
    }
    Ok(changed)
}

fn sanitize_segment(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')') {
                c
            } else {
                '_'
            }
        })
        .collect();
    cleaned.trim().trim_matches('.').chars().take(140).collect()
}

#[derive(serde::Serialize)]
pub struct HealthReport {
    pub data_dir: String,
    pub output_dir: String,
    pub disk_free_bytes: u64,
    pub disk_total_bytes: u64,
    pub enough_space: bool,
    pub output_writable: bool,
    pub history_count: usize,
    pub audit_count: usize,
}

/// Cheap, cached free-space query for the scheduler. Avoids reading history
/// and audit files on every download start.
static DISK_CACHE: std::sync::OnceLock<std::sync::Mutex<(std::time::Instant, u64, u64)>> =
    std::sync::OnceLock::new();

fn disk_cache() -> &'static std::sync::Mutex<(std::time::Instant, u64, u64)> {
    DISK_CACHE.get_or_init(|| {
        std::sync::Mutex::new((
            std::time::Instant::now() - std::time::Duration::from_secs(60),
            0,
            0,
        ))
    })
}

pub fn disk_free_cached(path: &Path) -> u64 {
    let now = std::time::Instant::now();
    if let Ok(cache) = disk_cache().lock() {
        if now.duration_since(cache.0) < std::time::Duration::from_secs(5) {
            return cache.1;
        }
    }
    let (free, total) = disk_space(path);
    if let Ok(mut cache) = disk_cache().lock() {
        *cache = (now, free, total);
    }
    free
}

pub fn health(data_dir: &Path, output_dir: &Path, needed_bytes: u64) -> HealthReport {
    let (free, total) = disk_space(output_dir);
    let probe = output_dir.join(".getta-write-test");
    let writable = std::fs::write(&probe, b"ok").is_ok();
    if writable {
        let _ = std::fs::remove_file(&probe);
    }
    HealthReport {
        data_dir: data_dir.to_string_lossy().into_owned(),
        output_dir: output_dir.to_string_lossy().into_owned(),
        disk_free_bytes: free,
        disk_total_bytes: total,
        // Zero means the platform cannot report free space. Treat it as
        // unknown rather than blocking every download.
        enough_space: free == 0 || free >= needed_bytes.max(512 * 1024 * 1024),
        output_writable: writable,
        history_count: history::list(data_dir).len(),
        audit_count: read_audit(data_dir).len(),
    }
}

#[cfg(windows)]
fn disk_space(path: &Path) -> (u64, u64) {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free: u64 = 0;
    let mut total: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free as *mut u64,
            &mut total as *mut u64,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 { (0, 0) } else { (free, total) }
}

#[cfg(windows)]
extern "system" {
    #[link_name = "GetDiskFreeSpaceExW"]
    fn GetDiskFreeSpaceExW(
        directory_name: *const u16,
        free_bytes_available: *mut u64,
        total_bytes: *mut u64,
        total_bytes_free: *mut u64,
    ) -> i32;
}

#[cfg(unix)]
fn disk_space(path: &Path) -> (u64, u64) {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
        return (0, 0);
    };
    unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c_path.as_ptr(), &mut stat) != 0 {
            return (0, 0);
        }
        (
            (stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64),
            (stat.f_blocks as u64).saturating_mul(stat.f_frsize as u64),
        )
    }
}

pub fn export_library_html(data_dir: &Path, dest: &Path) -> Result<(), String> {
    let entries = history::list(data_dir);
    let mut html = String::from(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Getta Library</title><style>body{font:14px system-ui;background:#faf8f3;color:#1b1b1b;max-width:960px;margin:2rem auto;padding:0 1rem}h1{font-size:1.6rem}.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(240px,1fr));gap:12px}.card{border:1px solid #ddd;border-radius:10px;padding:12px;background:#fff}a{color:#007a5e}</style></head><body><h1>Getta Library</h1><div class=\"grid\">",
    );
    for entry in entries.iter().filter(|e| e.success) {
        let title = html_escape(&entry.title);
        let url = html_escape(&entry.url);
        let platform = html_escape(&entry.platform);
        html.push_str(&format!(
            "<div class=\"card\"><strong>{title}</strong><br><span>{platform}</span><br><a href=\"{url}\">{url}</a></div>"
        ));
    }
    html.push_str("</div></body></html>");
    storage::write_text_atomic(dest, &html).map_err(|e| e.to_string())
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn create_backup(data_dir: &Path, dest: &Path) -> Result<(), String> {
    // Build the ZIP at a sibling temp path. A failure before finish() must
    // never leave a truncated archive at the final destination.
    let temp = dest.with_extension("zip.tmp");
    let file = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for name in ["settings.json", "history.json", "follows.json", "recovery.json"] {
        let path = data_dir.join(name);
        if path.is_file() {
            zip.start_file(name, options)
                .map_err(|e| e.to_string())?;
            let mut bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            if name == "settings.json" {
                // A backup can be shared. Never include the local API token;
                // it is regenerated when the API is enabled again.
                if let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                    if let Some(object) = value.as_object_mut() {
                        object.insert(
                            "api_token".to_string(),
                            serde_json::Value::String(String::new()),
                        );
                    }
                    bytes = serde_json::to_vec_pretty(&value).unwrap_or(bytes);
                }
            }
            use std::io::Write;
            zip.write_all(&bytes).map_err(|e| e.to_string())?;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    std::fs::rename(&temp, dest).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn restore_backup(data_dir: &Path, source: &Path) -> Result<usize, String> {
    let file = std::fs::File::open(source).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    // Read and validate every member before replacing anything on disk. This
    // prevents a partially restored data directory.
    let mut payloads: Vec<(String, Vec<u8>)> = Vec::new();
    for name in ["settings.json", "history.json", "follows.json", "recovery.json"] {
        if let Ok(mut entry) = archive.by_name(name) {
            let mut bytes = Vec::new();
            use std::io::Read;
            entry.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            if bytes.is_empty() {
                return Err(format!("Backup member {name} is empty."));
            }
            if let Ok(text) = std::str::from_utf8(&bytes) {
                if serde_json::from_str::<serde_json::Value>(text).is_err() {
                    return Err(format!("Backup member {name} is not valid JSON."));
                }
            }
            payloads.push((name.to_string(), bytes));
        }
    }
    let restored = payloads.len();
    for (name, bytes) in payloads {
        let temp = data_dir.join(format!("{name}.restore-tmp"));
        std::fs::write(&temp, &bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&temp, data_dir.join(&name)).map_err(|e| e.to_string())?;
    }
    Ok(restored)
}


fn profile_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("profiles")
}

pub fn list_profiles(data_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(profile_dir(data_dir)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.path().extension().and_then(|x| x.to_str()).filter(|x| *x == "json").map(|_| {
            e.path().file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string()
        }))
        .filter(|s| !s.is_empty())
        .collect();
    names.sort();
    names
}

pub fn save_profile(data_dir: &Path, name: &str, settings: &crate::settings::AppSettings) -> Result<(), String> {
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' })
        .collect();
    if safe.trim().is_empty() {
        return Err("Profile name is empty.".to_string());
    }
    let dir = profile_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    storage::write_json_atomic(&dir.join(format!("{safe}.json")), settings)
        .map_err(|e| e.to_string())
}

pub fn load_profile(data_dir: &Path, name: &str) -> Result<crate::settings::AppSettings, String> {
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' })
        .collect();
    storage::read_json(&profile_dir(data_dir).join(format!("{safe}.json")))
        .map_err(|e| format!("Could not load profile: {e}"))
}


/// Create a ZIP with diagnostic data only. Tokens and cookies are excluded.
pub fn diagnostic_bundle(data_dir: &Path, dest: &Path, health: &HealthReport) -> Result<(), String> {
    let file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    use std::io::Write;
    for (name, text) in [
        ("health.json", serde_json::to_string_pretty(health).unwrap_or_default()),
        ("audit.jsonl", std::fs::read_to_string(audit_path(data_dir)).unwrap_or_default()),
        ("version.txt", format!("getta {}", env!("CARGO_PKG_VERSION"))),
    ] {
        zip.start_file(name, options).map_err(|e| e.to_string())?;
        zip.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_segment_removes_unsafe_characters() {
        assert_eq!(sanitize_segment("a/b:c*?"), "a_b_c__");
        assert_eq!(sanitize_segment("...hidden..."), "hidden");
        assert_eq!(sanitize_segment("  spaced name  "), "spaced name");
        assert_eq!(sanitize_segment(""), "");
    }

    fn history_entry(id: &str, path: &Path) -> crate::models::HistoryEntry {
        crate::models::HistoryEntry {
            id: id.to_string(),
            url: "https://example.com/v".to_string(),
            platform: "Web".to_string(),
            title: "same".to_string(),
            file_path: Some(path.to_string_lossy().into_owned()),
            file_size_bytes: None,
            success: true,
            error: None,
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
    fn batch_rename_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("getta-rename-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.mp4");
        let b = dir.join("b.mp4");
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        let entries = vec![history_entry("1", &a), history_entry("2", &b)];
        storage::write_json_atomic(&dir.join("history.json"), &entries).unwrap();

        let changed = batch_rename(&dir, &["1".to_string(), "2".to_string()], "{title}").unwrap();
        assert_eq!(changed, 2);

        let media: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().to_str().map(str::to_string))
            .filter(|name| name.ends_with(".mp4"))
            .collect();
        assert_eq!(media.len(), 2, "both files must survive: {media:?}");
        for entry in history::list(&dir) {
            let path = entry.file_path.unwrap_or_default();
            assert!(std::path::Path::new(&path).is_file(), "history points at {path}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitize_segment_caps_length() {
        assert_eq!(sanitize_segment(&"x".repeat(300)).len(), 140);
    }
}
