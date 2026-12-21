//! Channel following: remembers channels, checks for new public uploads
//! through yt-dlp's flat playlist mode, and queues what has not been seen
//! yet. Baselines are recorded at follow time so the backlog never floods
//! the queue; only genuinely new uploads are fetched.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::models::{ChannelEntry, FollowChannel};
use crate::storage;

static STATE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
// Async checks hold this across awaits, so they need a Send-aware guard.
static ASYNC_STATE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
use crate::ytdlp;
use crate::AppState;

fn follows_path(data_dir: &Path) -> PathBuf {
    data_dir.join("follows.json")
}

pub fn list(data_dir: &Path) -> Vec<FollowChannel> {
    storage::read_json_or_default(&follows_path(data_dir))
}

fn save(data_dir: &Path, follows: &[FollowChannel]) -> std::io::Result<()> {
    storage::write_json_atomic(&follows_path(data_dir), &follows.to_vec())
}

pub fn add(data_dir: &Path, channel: FollowChannel) -> std::io::Result<()> {
    let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut follows = list(data_dir);
    let key = channel_key(&channel.url);
    if follows.iter().any(|f| channel_key(&f.url) == key) {
        return Ok(());
    }
    follows.push(channel);
    save(data_dir, &follows)
}

pub fn remove(data_dir: &Path, id: &str) -> std::io::Result<bool> {
    let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let before = list(data_dir);
    let after: Vec<FollowChannel> = before.iter().filter(|f| f.id != id).cloned().collect();
    if after.len() == before.len() {
        return Ok(false);
    }
    save(data_dir, &after)?;
    Ok(true)
}

pub fn set_auto(data_dir: &Path, id: &str, auto_download: bool) -> std::io::Result<bool> {
    let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut follows = list(data_dir);
    let mut found = false;
    for follow in follows.iter_mut() {
        if follow.id == id {
            follow.auto_download = auto_download;
            found = true;
        }
    }
    if found {
        save(data_dir, &follows)?;
    }
    Ok(found)
}

pub fn set_interval(data_dir: &Path, id: &str, secs: Option<i64>) -> std::io::Result<bool> {
    let _guard = STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut follows = list(data_dir);
    let mut found = false;
    for follow in follows.iter_mut() {
        if follow.id == id {
            follow.check_interval_secs = secs.filter(|v| *v >= 300);
            found = true;
        }
    }
    if found {
        save(data_dir, &follows)?;
    }
    Ok(found)
}

/// YouTube channel home pages resolve to the uploads playlist. Any other
/// URL is passed to yt-dlp unchanged.
fn channel_target(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/').to_string();
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("youtube.com/@")
        || lower.contains("youtube.com/channel/")
        || lower.contains("youtube.com/c/")
        || lower.contains("youtube.com/user/")
    {
        if !lower.ends_with("/videos") && !lower.ends_with("/streams") && !lower.ends_with("/shorts") {
            return format!("{trimmed}/videos");
        }
    }
    trimmed
}

/// Stable identity for duplicate detection. The fetch target itself keeps
/// the original scheme because yt-dlp needs a full URL.
fn channel_key(url: &str) -> String {
    let target = channel_target(url);
    let no_scheme = target
        .strip_prefix("https://")
        .or_else(|| target.strip_prefix("http://"))
        .unwrap_or(&target);
    no_scheme
        .strip_prefix("www.")
        .unwrap_or(no_scheme)
        .to_ascii_lowercase()
}

/// Keep the newest ids (front of the list), drop duplicates and cap the
/// baseline so the file cannot grow forever.
fn trim_seen_ids(ids: Vec<String>, cap: usize) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for id in ids {
        if kept.contains(&id) {
            continue;
        }
        kept.push(id);
        if kept.len() >= cap {
            break;
        }
    }
    kept
}

async fn fetch_flat_playlist(app: &AppHandle, target: &str) -> Result<Value, String> {
    let (settings, data_dir) = {
        let Some(state) = app.try_state::<AppState>() else {
            return Err("App is not ready yet.".to_string());
        };
        let settings = state.settings.lock().map_err(|_| "settings locked".to_string())?.clone();
        (settings, state.data_dir.clone())
    };
    let ytdlp_path = ytdlp::locate_ytdlp(settings.ytdlp_path.as_deref(), &data_dir)
        .ok_or_else(|| "The download engine is not installed. Install it in Settings, Engine.".to_string())?;

    let mut command = tokio::process::Command::new(&ytdlp_path);
    command
        .args([
            "--no-colors",
            "--flat-playlist",
            "--dump-single-json",
            "--no-warnings",
            "--playlist-end",
            "200",
        ])
        .args(crate::queue::metadata_args(&settings))
        .arg("--")
        .arg(target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .env("PYTHONUTF8", "1")
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH")
        .kill_on_drop(true);
    ytdlp::hide_console_tokio(&mut command);

    let output = tokio::time::timeout(std::time::Duration::from_secs(45), command.output())
        .await
        .map_err(|_| "Timed out while reading this channel.".to_string())?
        .map_err(|e| format!("Could not run yt-dlp: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail = stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("yt-dlp failed");
        return Err(tail.trim().to_string());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("Could not parse the engine response: {e}"))
}

fn entries_from_json(value: &Value) -> (String, Vec<ChannelEntry>) {
    let title = value
        .get("title")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Channel")
        .to_string();
    let entries = value
        .get("entries")
        .and_then(|e| e.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|entry| {
                    let id = entry.get("id").and_then(|v| v.as_str())?.to_string();
                    let title = entry
                        .get("title")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("(untitled)")
                        .to_string();
                    let url = entry
                        .get("url")
                        .and_then(|v| v.as_str())
                        .or_else(|| entry.get("webpage_url").and_then(|v| v.as_str()))
                        .map(String::from)
                        .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={id}"));
                    Some(ChannelEntry { id, title, url })
                })
                .collect()
        })
        .unwrap_or_default();
    (title, entries)
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Resolve a channel URL and record it as followed. The backlog is baselined,
/// not downloaded.
pub async fn follow_add(app: &AppHandle, url: &str) -> Result<FollowChannel, String> {
    // Only http(s) links may reach yt-dlp. This also rejects arguments that
    // start with '-' and would otherwise be parsed as yt-dlp options.
    let url = crate::queue::validate_url(url)?;
    let target = channel_target(&url);
    let value = fetch_flat_playlist(app, &target).await?;
    let (title, entries) = entries_from_json(&value);
    if entries.is_empty() {
        return Err("No public uploads found on this channel.".to_string());
    }
    let data_dir = app
        .try_state::<AppState>()
        .map(|state| state.data_dir.clone())
        .unwrap_or_else(|| PathBuf::from("."));
    let follow = FollowChannel {
        id: uuid::Uuid::new_v4().to_string(),
        url: url.clone(),
        title,
        added_at: now_secs(),
        last_checked_at: Some(now_secs()),
        auto_download: false,
        seen_ids: entries.into_iter().map(|e| e.id).collect(),
        check_interval_secs: None,
    };
    add(&data_dir, follow.clone()).map_err(|e| e.to_string())?;
    Ok(follow)
}

/// Check the channel for uploads not seen yet and enqueue them.
/// Returns how many were enqueued.
static CHECK_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub async fn check_and_enqueue(app: &AppHandle, id: &str) -> Result<usize, String> {
    let _guard = ASYNC_STATE_LOCK.lock().await;
    let _guard = CHECK_LOCK.lock().await;
    let data_dir = app
        .try_state::<AppState>()
        .map(|state| state.data_dir.clone())
        .unwrap_or_else(|| PathBuf::from("."));
    let follow = list(&data_dir)
        .into_iter()
        .find(|f| f.id == id)
        .ok_or_else(|| "Follow not found.".to_string())?;

    let target = channel_target(&follow.url);
    let value = match fetch_flat_playlist(app, &target).await {
        Ok(value) => value,
        Err(e) => {
            // Record the attempt so the per-channel interval backs off
            // instead of retrying every few minutes after a failure.
            let mut updated = list(&data_dir);
            if let Some(current) = updated.iter_mut().find(|f| f.id == follow.id) {
                current.last_checked_at = Some(now_secs());
            }
            let _ = save(&data_dir, &updated);
            return Err(e);
        }
    };
    let (_title, entries) = entries_from_json(&value);

    // The channel may have been removed while yt-dlp was fetching. Stop
    // before enqueueing anything for a follow that no longer exists.
    if !list(&data_dir).iter().any(|f| f.id == follow.id) {
        return Ok(0);
    }

    let seen: HashSet<String> = follow.seen_ids.iter().cloned().collect();
    let quality = app
        .try_state::<AppState>()
        .and_then(|state| state.settings.lock().ok().map(|s| s.video_quality.clone()))
        .unwrap_or_else(|| "best".to_string());

    let mut enqueued = 0usize;
    let mut new_seen = follow.seen_ids.clone();
    for entry in entries {
        if seen.contains(&entry.id) {
            continue;
        }
        let mut options = crate::models::StartOptions::for_url(entry.url.clone());
        options.quality = quality.clone();
        let started = app
            .try_state::<AppState>()
            .and_then(|state| {
                state
                    .queue
                    .start_counted(app, &entry.url, &options)
                    .map(|(_, inserted)| inserted)
                    .ok()
            })
            .unwrap_or(false);
        // Only successful enqueues are marked seen. A rejected link must be
        // offered again on the next check instead of being lost forever.
        if started {
            enqueued += 1;
            // Put new ids in front: the list is read newest first, so
            // trimming keeps the newest entries instead of dropping them.
            new_seen.insert(0, entry.id.clone());
        }
    }

    // Bound the baseline file while keeping the newest ids.
    new_seen = trim_seen_ids(new_seen, 200);
    // Re-read the file now. A settings toggle during the 45s fetch may have
    // changed this record; overwrite only the fields this check owns.
    let mut updated = list(&data_dir);
    // The channel may have been removed during the fetch. Do not resurrect it.
    if !updated.iter().any(|f| f.id == follow.id) {
        return Ok(enqueued);
    }
    if let Some(current) = updated.iter_mut().find(|f| f.id == follow.id) {
        current.seen_ids = new_seen;
        current.last_checked_at = Some(now_secs());
    }
    let _ = save(&data_dir, &updated);
    Ok(enqueued)
}

/// Background poll for channels with auto-download enabled. Each channel
/// can define its own interval; the loop wakes often enough to honour it.
pub async fn poll_auto(app: AppHandle) {
    tokio::time::sleep(std::time::Duration::from_secs(90)).await;
    loop {
        let data_dir = app.try_state::<AppState>().map(|s| s.data_dir.clone());
        if let Some(dir) = data_dir {
            let now = now_secs();
            for follow in list(&dir) {
                if !follow.auto_download {
                    continue;
                }
                let interval = follow
                    .check_interval_secs
                    .filter(|v| *v >= 300)
                    .unwrap_or(6 * 3600);
                let due = follow
                    .last_checked_at
                    .map(|at| now.saturating_sub(at) >= interval)
                    .unwrap_or(true);
                if due {
                    let _ = check_and_enqueue(&app, &follow.id).await;
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(300)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_seen_ids_keeps_newest_first() {
        let ids: Vec<String> = (0..5).map(|i| i.to_string()).collect();
        assert_eq!(trim_seen_ids(ids, 3), vec!["0", "1", "2"]);
        assert_eq!(
            trim_seen_ids(vec!["a".into(), "b".into(), "a".into()], 10),
            vec!["a", "b"]
        );
    }

    #[test]
    fn channel_target_appends_videos_only_once() {
        assert_eq!(channel_target("https://youtube.com/@x"), "https://youtube.com/@x/videos");
        assert_eq!(channel_target("https://youtube.com/@x/videos/"), "https://youtube.com/@x/videos");
        assert_eq!(channel_target("https://example.com/feed"), "https://example.com/feed");
    }
}
