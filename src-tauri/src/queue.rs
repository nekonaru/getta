//! The download queue: admission, execution, progress, pause/resume, retry.
//!
//! Every state mutation goes through the inner mutex and ends with a full
//! snapshot emit to the frontend. Progress lines from yt-dlp are throttled
//! to 4 Hz; structural changes emit immediately.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::Timelike;
use sha2::Digest;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use crate::models::{DownloadMode, QueueItemInfo, QueueStatus, RecoveryEntry};
use crate::platform;
use crate::process::{kill_process, suspend_process};
use crate::recovery;
use crate::ytdlp;
use crate::{AppState, history};

use tauri::{Emitter, Manager};

static ID_SEED: AtomicU64 = AtomicU64::new(0);
static GEN_SEED: AtomicU64 = AtomicU64::new(0);

/// Monotonic token for one attempt of a queue item. A new attempt
/// invalidates the old background job so a killed process cannot finalize
/// a download that has been requeued.
fn next_generation() -> u64 {
    GEN_SEED.fetch_add(1, Ordering::Relaxed) + 1
}

fn next_id() -> u64 {
    let seed = ID_SEED.fetch_add(1, Ordering::Relaxed);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    now.saturating_mul(1000).saturating_add(seed % 1000)
}

#[derive(Clone)]
struct QueueItem {
    id: u64,
    url: String,
    platform: String,
    title: String,
    download_mode: DownloadMode,
    quality: String,
    format_id: Option<String>,
    status: QueueStatus,
    percent: f64,
    speed_bps: u64,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    eta_seconds: Option<u64>,
    phase: Option<String>,
    file_path: Option<String>,
    file_count: Option<u32>,
    thumbnail_url: Option<String>,
    author: Option<String>,
    duration_seconds: Option<f64>,
    error_message: Option<String>,
    retryable: bool,
    retry_count: u32,
    cancelled: bool,
    pid: Option<u32>,
    generation: u64,
    next_attempt_at: Option<i64>,
    file_paths: Vec<String>,
    started_at: Option<i64>,
    /// Unix seconds. None means start as soon as a slot is free.
    not_before: Option<i64>,
    output_dir: Option<String>,
    playlist_items: Option<String>,
    priority: i32,
    speed_limit_mbps: u32,
    expected_sha256: Option<String>,
    group_id: Option<String>,
    after_id: Option<u64>,
    preset_id: Option<String>,
    direct: bool,
    /// Partial file created by the native direct downloader.
    part_path: Option<String>,
    filename_template: Option<String>,
}

impl QueueItem {
    fn info(&self) -> QueueItemInfo {
        QueueItemInfo {
            id: self.id,
            url: self.url.clone(),
            title: self.title.clone(),
            platform: self.platform.clone(),
            status: self.status.as_str().to_string(),
            error_message: self.error_message.clone(),
            retryable: self.retryable,
            percent: self.percent,
            speed_bps: self.speed_bps,
            downloaded_bytes: self.downloaded_bytes,
            total_bytes: self.total_bytes,
            eta_seconds: self.eta_seconds,
            phase: self.phase.clone(),
            file_path: self.file_path.clone(),
            file_count: self.file_count,
            thumbnail_url: self.thumbnail_url.clone(),
            author: self.author.clone(),
            duration_seconds: self.duration_seconds,
            quality: Some(self.quality.clone()),
            download_mode: Some(self.download_mode.as_str().to_string()),
            format_id: self.format_id.clone(),
            playlist_items: self.playlist_items.clone(),
            output_dir: self.output_dir.clone(),
            scheduled_at: self.not_before,
            priority: self.priority,
            speed_limit_mbps: self.speed_limit_mbps,
            group_id: self.group_id.clone(),
            after_id: self.after_id,
            expected_sha256: self.expected_sha256.clone(),
            preset_id: self.preset_id.clone(),
            direct: self.direct,
            filename_template: self.filename_template.clone(),
        }
    }
}

/// The fields that decide whether a queued item may start. Kept separate
/// from QueueItem so the scheduling rules are testable without an app handle.
#[derive(Clone, Copy, Debug)]
struct Runnable {
    id: u64,
    generation: u64,
    priority: i32,
    status: QueueStatus,
    next_attempt_at: Option<i64>,
    not_before: Option<i64>,
    after_id: Option<u64>,
}

impl From<&QueueItem> for Runnable {
    fn from(item: &QueueItem) -> Self {
        Self {
            id: item.id,
            generation: item.generation,
            priority: item.priority,
            status: item.status,
            next_attempt_at: item.next_attempt_at,
            not_before: item.not_before,
            after_id: item.after_id,
        }
    }
}

/// Items to start now as (id, generation), highest priority first and stable
/// within a priority so the user's manual order survives. `finished` holds
/// done or failed ids for `after_id` dependencies.
fn select_runnable(
    items: impl IntoIterator<Item = Runnable>,
    finished: &std::collections::HashSet<u64>,
    now: i64,
    free: u32,
) -> Vec<(u64, u64)> {
    if free == 0 {
        return Vec::new();
    }
    let mut queued: Vec<(i32, u64, u64)> = items
        .into_iter()
        .filter(|i| i.status == QueueStatus::Queued)
        .filter(|i| i.next_attempt_at.map_or(true, |at| at <= now))
        .filter(|i| i.not_before.map_or(true, |at| at <= now))
        .filter(|i| i.after_id.map_or(true, |id| finished.contains(&id)))
        .map(|i| (i.priority, i.id, i.generation))
        .collect();
    queued.sort_by(|a, b| b.0.cmp(&a.0));
    queued
        .into_iter()
        .take(free as usize)
        .map(|(_, id, generation)| (id, generation))
        .collect()
}

struct QueueInner {
    items: Vec<QueueItem>,
}

pub struct QueueManager {
    inner: Mutex<QueueInner>,
    data_dir: PathBuf,
}

pub(crate) fn validate_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let path_part = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
        if path_part.to_ascii_lowercase().ends_with(".torrent") {
            return Err("Torrents and magnet links arrive in a later release.".to_string());
        }
        return Ok(trimmed.to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("ytsearch") {
        // App-constructed YouTube search (e.g. "ytsearch5:query"). Passed to
        // yt-dlp as a single argument; it is never run through a shell.
        return Ok(trimmed.to_string());
    }
    if trimmed.starts_with("magnet:") || lower.ends_with(".torrent") {
        return Err("Torrents and magnet links arrive in a later release.".to_string());
    }
    Err("Only http(s) links are supported right now.".to_string())
}

impl QueueManager {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            inner: Mutex::new(QueueInner { items: Vec::new() }),
            data_dir,
        }
    }

    pub fn snapshot(&self) -> Vec<QueueItemInfo> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).items.iter().map(QueueItem::info).collect()
    }

    /// Returns the item id, whether it was inserted and its recovery entry.
    /// When `defer_io` is true the caller flushes recovery and emits once.
    fn start_inner(
        &self,
        app: &tauri::AppHandle,
        url: &str,
        options: &crate::models::StartOptions,
        defer_io: bool,
    ) -> Result<(u64, bool, Option<RecoveryEntry>), String> {
        let trimmed = validate_url(url)?;
        let now = now_secs();
        let scheduled = options.start_at.filter(|at| *at > now);
        // Site profiles can override quality and mode for matching links.
        let profile = app
            .try_state::<AppState>()
            .and_then(|state| {
                state
                    .settings
                    .lock()
                    .ok()
                    .and_then(|settings| crate::settings::resolve_profile(&settings, &trimmed).cloned())
            });
        let quality = profile
            .as_ref()
            .filter(|p| !p.quality.trim().is_empty())
            .map(|p| p.quality.trim().to_string())
            .unwrap_or_else(|| {
                if options.quality.trim().is_empty() {
                    "best".to_string()
                } else {
                    options.quality.trim().to_string()
                }
            });
        let mode = profile
            .as_ref()
            .filter(|p| !p.mode.trim().is_empty())
            .map(|p| DownloadMode::parse(&p.mode))
            .unwrap_or_else(|| DownloadMode::parse(&options.download_mode));
        let mode_text = mode.as_str().to_string();
        let trimmed_lc = trimmed.to_ascii_lowercase();
        let is_search = trimmed_lc.starts_with("ytsearch");
        let platform_name = if is_search {
            "YouTube Search".to_string()
        } else {
            let platform_info = platform::detect(&trimmed);
            if !platform_info.supported {
                return Err(format!("{} links are not supported yet.", platform_info.display_name));
            }
            platform_info.display_name
        };

        let item = QueueItem {
            id: next_id(),
            url: trimmed.to_string(),
            platform: platform_name,
            title: title_from_url(&trimmed),
            download_mode: mode,
            quality: quality.clone(),
            format_id: options.format_id.clone(),
            status: QueueStatus::Queued,
            percent: 0.0,
            speed_bps: 0,
            downloaded_bytes: 0,
            total_bytes: None,
            eta_seconds: None,
            phase: None,
            file_path: None,
            file_count: None,
            thumbnail_url: None,
            author: None,
            duration_seconds: None,
            error_message: None,
            retryable: false,
            retry_count: 0,
            cancelled: false,
            pid: None,
            generation: next_generation(),
            next_attempt_at: None,
            file_paths: Vec::new(),
            started_at: None,
            not_before: scheduled,
            output_dir: options.output_dir.clone().filter(|d| !d.trim().is_empty()),
            playlist_items: options
                .playlist_items
                .clone()
                .filter(|s| !s.trim().is_empty())
                .filter(|s| s.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '-' | ' '))),
            priority: options.priority,
            speed_limit_mbps: options.speed_limit_mbps,
            expected_sha256: options.expected_sha256.clone().filter(|s| !s.trim().is_empty()),
            group_id: options.group_id.clone().filter(|s| !s.trim().is_empty()),
            after_id: options.after_id,
            preset_id: options.preset_id.clone().filter(|s| !s.trim().is_empty()),
            direct: options.direct,
            part_path: None,
            filename_template: options
                .filename_template
                .clone()
                .filter(|s| !s.trim().is_empty()),
        };
        // Coalesce a double click or repeated enqueue of the same link while
        // it is still active or queued. Two jobs writing the same file is a
        // corruption risk, and --no-overwrites does not serialise them.
        if let Some(existing) = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .items
            .iter()
            .find(|i| {
                i.url == trimmed
                    && matches!(i.status, QueueStatus::Queued | QueueStatus::Active)
                    && i.download_mode == mode
                    && scheduled.is_none()
                    && i.not_before.is_none()
            })
            .map(|i| i.id)
        {
            return Ok((existing, false, None));
        }
        let item_title = item.title.clone();
        let id = item.id;
        {
            self.inner.lock().unwrap_or_else(|e| e.into_inner()).items.push(item);
        }
        // Remember it: if the process dies mid-download, launch can offer it back.
        let recovery_entry = RecoveryEntry {
            id,
            url: trimmed.to_string(),
            title: item_title,
            download_mode: mode_text,
            quality,
            format_id: options.format_id.clone(),
            playlist_items: options.playlist_items.clone(),
            output_dir: options.output_dir.clone(),
            start_at: scheduled,
        };
        if defer_io {
            return Ok((id, true, Some(recovery_entry)));
        }
        let _ = recovery::push(&self.data_dir, recovery_entry);
        emit_queue(app);
        self.try_start_next(app);
        Ok((id, true, None))
    }

    /// Admit one item from a bulk import without per-item disk writes or emits.
    pub fn start_batch_item(
        &self,
        app: &tauri::AppHandle,
        options: &crate::models::StartOptions,
    ) -> Result<(u64, bool, Option<RecoveryEntry>), String> {
        self.start_inner(app, &options.url, options, true)
    }

    /// Flush recovery and notify the UI once after a bulk import.
    pub fn finish_batch(&self, app: &tauri::AppHandle, entries: Vec<RecoveryEntry>) {
        if !entries.is_empty() {
            let _ = recovery::push_many(&self.data_dir, entries);
        }
        emit_queue(app);
        self.try_start_next(app);
    }

    /// Returns the item id and whether a new item was actually inserted.
    pub fn start_counted(&self, app: &tauri::AppHandle, url: &str, options: &crate::models::StartOptions) -> Result<(u64, bool), String> {
        self.start_inner(app, url, options, false)
            .map(|(id, inserted, _)| (id, inserted))
    }

    pub fn start(&self, app: &tauri::AppHandle, url: &str, options: &crate::models::StartOptions) -> Result<u64, String> {
        self.start_counted(app, url, options).map(|(id, _)| id)
    }

    pub fn try_start_next(&self, app: &tauri::AppHandle) {
        let (max_concurrent, quiet, disk_guard) = app
            .try_state::<AppState>()
            .and_then(|state| {
                state.settings.lock().ok().map(|s| {
                    (
                        s.max_concurrent.max(1),
                        s.quiet_hours_enabled && in_quiet_hours(s.quiet_start_hour, s.quiet_end_hour),
                        s.disk_guard_gb,
                    )
                })
            })
            .unwrap_or((2, false, 0));
        if quiet {
            return;
        }
        if disk_guard > 0 {
            if let Some(state) = app.try_state::<AppState>() {
                let needed = disk_guard as u64 * 1024 * 1024 * 1024;
                let output = state
                    .settings
                    .lock()
                    .map(|s| std::path::PathBuf::from(&s.output_dir))
                    .unwrap_or_else(|_| state.data_dir.clone());
                let free = crate::features::disk_free_cached(&output);
                // Zero means the platform could not answer; allow the start.
                if free > 0 && free < needed {
                    return;
                }
            }
        }
        let to_spawn = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let running = inner.items.iter().filter(|i| i.status == QueueStatus::Active).count() as u32;
            let free = max_concurrent.saturating_sub(running);
            let now = now_secs();
            let finished: std::collections::HashSet<u64> = inner
                .items
                .iter()
                .filter(|i| matches!(i.status, QueueStatus::Done | QueueStatus::Error))
                .map(|i| i.id)
                .collect();
            let selected =
                select_runnable(inner.items.iter().map(Runnable::from), &finished, now, free);
            let mut to_spawn = Vec::with_capacity(selected.len());
            for (id, generation) in selected {
                if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                    item.status = QueueStatus::Active;
                    item.phase = Some("starting".to_string());
                    item.started_at = Some(now);
                    item.pid = None;
                    to_spawn.push((id, generation));
                }
            }
            to_spawn
        };
        for (id, generation) in to_spawn {
            spawn_job(app.clone(), id, generation);
        }
        sync_prevent_sleep(app);
    }

    /// Apply priority and group to many items at once.
    pub fn batch_update(&self, app: &tauri::AppHandle, ids: &[u64], priority: Option<i32>, group: Option<String>) -> usize {
        let changed = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let mut count = 0usize;
            for item in inner.items.iter_mut() {
                if !ids.contains(&item.id) {
                    continue;
                }
                if let Some(value) = priority {
                    item.priority = value;
                }
                if let Some(value) = &group {
                    let trimmed = value.trim();
                    item.group_id = if trimmed.is_empty() { None } else { Some(trimmed.chars().take(40).collect()) };
                }
                count += 1;
            }
            count
        };
        if changed > 0 {
            emit_queue(app);
            self.try_start_next(app);
        }
        changed
    }

    /// Turn a scheduled item into an ordinary queued item.
    pub fn clear_schedule(&self, app: &tauri::AppHandle, id: u64) {
        let changed = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                if item.status == QueueStatus::Queued && item.not_before.is_some() {
                    item.not_before = None;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if changed {
            emit_queue(app);
            self.try_start_next(app);
        }
    }

    pub fn tick_scheduled(&self, app: &tauri::AppHandle) {
        let now = now_secs();
        let due = {
            let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.items.iter().any(|i| {
                i.status == QueueStatus::Queued && i.not_before.map_or(false, |at| at <= now)
            })
        };
        if due {
            self.try_start_next(app);
            emit_queue(app);
        }
    }

    pub fn pause(&self, app: &tauri::AppHandle, id: u64) -> Result<(), String> {
        let (pid, direct) = {
            let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let item = inner.items.iter().find(|i| i.id == id).ok_or("item not found")?;
            if item.status != QueueStatus::Active {
                return Err("Only running downloads can be paused.".to_string());
            }
            (item.pid, item.direct)
        };
        if let Some(pid) = pid {
            suspend_process(pid, true).map_err(|e| format!("Could not pause the download: {e}"))?;
        }
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                // The native downloader has no child process to suspend. Its
                // job checks the generation between chunks, so a new one stops
                // it; resume queues a fresh attempt over the same .part file.
                if direct && item.pid.is_none() {
                    item.generation = next_generation();
                }
                item.status = QueueStatus::Paused;
                item.speed_bps = 0;
                item.phase = Some("paused".to_string());
            }
        }
        emit_queue(app);
        self.try_start_next(app);
        sync_prevent_sleep(app);
        Ok(())
    }

    pub fn resume(&self, app: &tauri::AppHandle, id: u64) -> Result<(), String> {
        // Read settings before taking the queue lock. The reverse order can
        // deadlock when a settings write holds the settings lock while a
        // download completion waits on the queue lock.
        let max_concurrent = app
            .try_state::<AppState>()
            .and_then(|state| state.settings.lock().ok().map(|s| s.max_concurrent))
            .unwrap_or(2)
            .max(1);
        let (pid, active_now) = {
            let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let item = inner.items.iter().find(|i| i.id == id).ok_or("item not found")?;
            if item.status != QueueStatus::Paused {
                return Err("Only paused downloads can be resumed.".to_string());
            }
            let active = inner.items.iter().filter(|i| i.status == QueueStatus::Active).count() as u32;
            (item.pid, active)
        };

        // Pause freezing frees the concurrency slot; try_start_next fills it.
        // So on resume: continue in place only if a slot is free; otherwise kill
        // the frozen process and re-queue it (yt-dlp resumes from .part files).
        if pid.is_some() && active_now < max_concurrent {
            if let Some(pid) = pid {
                suspend_process(pid, false).map_err(|e| format!("Could not resume the download: {e}"))?;
            }
            {
                let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                    item.status = QueueStatus::Active;
                    item.phase = Some("downloading".to_string());
                }
            }
            emit_queue(app);
            sync_prevent_sleep(app);
        } else {
            if let Some(pid) = pid {
                kill_process(pid);
            }
            {
                let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                    // yt-dlp picks up from the .part file in the output dir.
                    item.pid = None;
                    // Invalidate the suspended job: it will be killed below.
                    item.generation = next_generation();
                    item.status = QueueStatus::Queued;
                    item.phase = Some("resuming".to_string());
                    item.speed_bps = 0;
                }
            }
            emit_queue(app);
            self.try_start_next(app);
        }
        Ok(())
    }

    pub fn cancel(&self, app: &tauri::AppHandle, id: u64) {
        let (pid, was_running, part_path) = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(index) = inner.items.iter().position(|i| i.id == id) else {
                return;
            };
            inner.items[index].cancelled = true;
            let running = matches!(inner.items[index].status, QueueStatus::Active | QueueStatus::Paused);
            let pid = if running { inner.items[index].pid } else { None };
            let part = inner.items[index].part_path.clone();
            inner.items.remove(index);
            (pid, running, part)
        };
        if was_running {
            if let Some(pid) = pid {
                kill_process(pid);
            }
        }
        if let Some(path) = part_path {
            let _ = std::fs::remove_file(path);
        }
        let _ = recovery::remove(&self.data_dir, id);
        emit_queue(app);
        self.try_start_next(app);
        sync_prevent_sleep(app);
    }

    pub fn retry(&self, app: &tauri::AppHandle, id: u64) {
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                if item.status != QueueStatus::Error {
                    return;
                }
                item.generation = next_generation();
                item.next_attempt_at = None;
                item.status = QueueStatus::Queued;
                item.error_message = None;
                item.retryable = false;
                item.percent = 0.0;
                item.speed_bps = 0;
                item.downloaded_bytes = 0;
                item.total_bytes = None;
                item.eta_seconds = None;
                item.phase = None;
                item.cancelled = false;
                item.retry_count = 0;
            }
        }
        emit_queue(app);
        self.try_start_next(app);
        sync_prevent_sleep(app);
    }

    pub fn remove(&self, app: &tauri::AppHandle, id: u64, delete_file: bool) {
        let (pid, running, paths) = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(index) = inner.items.iter().position(|i| i.id == id) else {
                return;
            };
            let item = inner.items.remove(index);
            let running = matches!(item.status, QueueStatus::Active | QueueStatus::Paused);
            let pid = if running { item.pid } else { None };
            let mut paths = item.file_paths;
            if let Some(path) = item.file_path {
                if !paths.contains(&path) {
                    paths.push(path);
                }
            }
            // A native direct download keeps its .part file outside the
            // finished paths. Clean it up together with the item.
            if let Some(part) = item.part_path {
                if !paths.contains(&part) {
                    paths.push(part);
                }
            }
            (pid, running, if delete_file { paths } else { Vec::new() })
        };
        if running {
            if let Some(pid) = pid {
                kill_process(pid);
            }
        }
        for path in paths {
            let _ = std::fs::remove_file(&path);
        }
        let _ = recovery::remove(&self.data_dir, id);
        emit_queue(app);
        self.try_start_next(app);
        sync_prevent_sleep(app);
    }

    pub fn move_item(&self, app: &tauri::AppHandle, id: u64, delta: i32) -> Result<(), String> {
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let len = inner.items.len();
            let index = inner.items.iter().position(|i| i.id == id).ok_or("item not found")?;
            if inner.items[index].status != QueueStatus::Queued {
                return Err("Only queued items can be reordered".to_string());
            }
            if delta < 0 {
                let mut i = index;
                while i > 0 {
                    i -= 1;
                    if inner.items[i].status == QueueStatus::Queued {
                        inner.items.swap(i, index);
                        break;
                    }
                }
            } else {
                let mut i = index;
                while i + 1 < len {
                    i += 1;
                    if inner.items[i].status == QueueStatus::Queued {
                        inner.items.swap(i, index);
                        break;
                    }
                }
            }
        }
        emit_queue(app);
        Ok(())
    }

    pub fn move_item_to(&self, app: &tauri::AppHandle, id: u64, target_index: u32) -> Result<(), String> {
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let queued: Vec<QueueItem> = inner
                .items
                .iter()
                .filter(|i| i.status == QueueStatus::Queued)
                .cloned()
                .collect();
            let from = queued
                .iter()
                .position(|i| i.id == id)
                .ok_or("item not found or not queued")?;
            if queued.is_empty() {
                return Ok(());
            }
            let target = (target_index as usize).min(queued.len() - 1);
            if from == target {
                return Ok(());
            }
            let mut reordered = queued;
            let item = reordered.remove(from);
            reordered.insert(target, item);
            let mut slot = 0;
            for entry in inner.items.iter_mut().filter(|i| i.status == QueueStatus::Queued) {
                *entry = reordered[slot].clone();
                slot += 1;
            }
        }
        emit_queue(app);
        Ok(())
    }

    /// Requeue every failed item. Returns how many were requeued.
    pub fn retry_all_failed(&self, app: &tauri::AppHandle) -> usize {
        let mut count = 0usize;
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            for item in inner.items.iter_mut() {
                if item.status != QueueStatus::Error {
                    continue;
                }
                count += 1;
                item.generation = next_generation();
                item.next_attempt_at = None;
                item.status = QueueStatus::Queued;
                item.error_message = None;
                item.retryable = false;
                item.retry_count = 0;
                item.percent = 0.0;
                item.speed_bps = 0;
                item.downloaded_bytes = 0;
                item.total_bytes = None;
                item.eta_seconds = None;
                item.phase = None;
                item.cancelled = false;
            }
        }
        emit_queue(app);
        self.try_start_next(app);
        count
    }

    pub fn clear_finished(&self, app: &tauri::AppHandle) {
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.items.retain(|i| !matches!(i.status, QueueStatus::Done | QueueStatus::Error));
        }
        emit_queue(app);
        sync_prevent_sleep(app);
    }

    /// Internal test hook: read a consistent item view.
    #[doc(hidden)]
    #[allow(dead_code)]
    pub fn items_len(&self) -> usize {
        self.inner.lock().map(|inner| inner.items.len()).unwrap_or(0)
    }
}

fn pause_all_impl(app: &tauri::AppHandle) -> Result<(), String> {
    let Some(state) = app.try_state::<AppState>() else {
        return Ok(());
    };
    // Mark every active item paused under one lock. Pausing one by one would
    // free a concurrency slot and let try_start_next spawn a queued job.
    let pids: Vec<u32> = {
        let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut pids = Vec::new();
        for item in inner.items.iter_mut() {
            if item.status != QueueStatus::Active {
                continue;
            }
            if let Some(pid) = item.pid {
                pids.push(pid);
            }
            if item.direct && item.pid.is_none() {
                // No process to suspend: invalidate the job so it stops at
                // the next chunk boundary.
                item.generation = next_generation();
            }
            item.status = QueueStatus::Paused;
            item.speed_bps = 0;
            item.phase = Some("paused".to_string());
        }
        pids
    };
    for pid in pids {
        let _ = suspend_process(pid, true);
    }
    emit_queue(app);
    sync_prevent_sleep(app);
    Ok(())
}

pub fn pause_all(app: &tauri::AppHandle) -> Result<(), String> {
    pause_all_impl(app)
}

pub fn resume_all(app: &tauri::AppHandle) -> Result<(), String> {
    let ids: Vec<u64> = app
        .try_state::<AppState>()
        .map(|state| {
            state
                .queue
                .snapshot()
                .into_iter()
                .filter(|i| i.status == "paused")
                .map(|i| i.id)
                .collect()
        })
        .unwrap_or_default();
    if let Some(state) = app.try_state::<AppState>() {
        for id in ids {
            let _ = state.queue.resume(app, id);
        }
    }
    Ok(())
}

/* ========== job execution ========== */

/// Keep the machine awake only while a download is actually running and
/// the user asked us to. Drops the guard as soon as the queue drains.
fn sync_prevent_sleep(app: &tauri::AppHandle) {
    let should = app
        .try_state::<AppState>()
        .map(|state| {
            let enabled = state.settings.lock().map(|s| s.prevent_sleep).unwrap_or(false);
            let active = state.queue.snapshot().into_iter().any(|i| i.status == "active");
            enabled && active
        })
        .unwrap_or(false);

    static GUARD: std::sync::OnceLock<std::sync::Mutex<Option<keepawake::KeepAwake>>> = std::sync::OnceLock::new();
    let slot = GUARD.get_or_init(|| std::sync::Mutex::new(None));
    let mut guard = match slot.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    if should {
        if guard.is_none() {
            match keepawake::Builder::default()
                .idle(true)
                .reason("Getta is downloading")
                .app_name("Getta")
                .app_reverse_domain("com.getta.app")
                .create()
            {
                Ok(created) => *guard = Some(created),
                Err(e) => tracing::warn!("prevent_sleep unavailable: {e}"),
            }
        }
    } else {
        *guard = None;
    }
}

fn emit_queue(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let snapshot = state.queue.snapshot();
    if let Some(tray) = app.tray_by_id("main-tray") {
        let active = snapshot.iter().filter(|i| i.status == "active").count();
        let tooltip = if active == 0 {
            "Getta".to_string()
        } else {
            format!("Getta · {active} downloading")
        };
        let _ = tray.set_tooltip(Some(&tooltip));
    }
    let _ = app.emit("queue-changed", snapshot);
}

fn title_from_url(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("ytsearch") {
        let query = url.splitn(2, ':').nth(1).unwrap_or("search").trim();
        let query = if query.is_empty() { "search" } else { query };
        return sanitize_filename::sanitize(query.chars().take(80).collect::<String>());
    }
    if let Ok(parsed) = url::Url::parse(url) {
        let host = parsed.host_str().unwrap_or("download").to_string();
        let tail = parsed
            .path_segments()
            .and_then(|mut segs| segs.next_back())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        return match tail {
            Some(t) if t.len() > 3 => sanitize_filename::sanitize(t.chars().take(80).collect::<String>()),
            _ => host,
        };
    }
    url.chars().take(80).collect()
}

/// Keep only paths that still exist as files. yt-dlp reports a Destination
/// for intermediate streams too, and those are deleted after a merge.
fn existing_files(paths: impl IntoIterator<Item = String>) -> Vec<String> {
    paths
        .into_iter()
        .filter(|path| std::path::Path::new(path).is_file())
        .collect()
}

/// Hash a file in bounded chunks so large downloads never load into RAM.
async fn hash_file_async(path: String) -> Result<Option<String>, tokio::task::JoinError> {
    tokio::task::spawn_blocking(move || hash_file(&path)).await
}

fn hash_file(path: &str) -> Option<String> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut reader = std::io::BufReader::new(file);
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let read = reader.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Some(hex::encode(hasher.finalize()))
}

/// A checksum mismatch is deterministic: record one failure and do not retry.
fn checksum_failure(app: &tauri::AppHandle, id: u64, message: &str) {
    finalize_error(app, id, message, false);
    emit_queue(app);
}

/// Fire an opt-in webhook for a queue event. The request is spawned and
/// never blocks a download. Failures are ignored by design.
fn notify_webhook(app: &tauri::AppHandle, event: &str, title: &str, url: &str, error: Option<&str>) {
    let (endpoint, events, enabled) = app
        .try_state::<AppState>()
        .and_then(|state| {
            state.settings.lock().ok().map(|s| {
                (s.webhook_url.trim().to_string(), s.webhook_events.clone(), !s.webhook_url.trim().is_empty())
            })
        })
        .unwrap_or_default();
    if !enabled || !events.split(',').any(|e| e.trim() == event) {
        return;
    }
    let payload = serde_json::json!({
        "event": event,
        "title": title,
        "url": url,
        "error": error,
        "at": now_secs(),
    });
    static WEBHOOK_CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    static WEBHOOK_SEM: std::sync::OnceLock<std::sync::Arc<tokio::sync::Semaphore>> =
        std::sync::OnceLock::new();
    let sem = WEBHOOK_SEM.get_or_init(|| std::sync::Arc::new(tokio::sync::Semaphore::new(4)));
    let Ok(permit) = sem.clone().try_acquire_owned() else {
        // Too many webhook deliveries in flight. Drop this one rather than
        // accumulating detached tasks forever.
        return;
    };
    let client = WEBHOOK_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
    .clone();
    tauri::async_runtime::spawn(async move {
        let _permit = permit;
        let _ = client.post(&endpoint).json(&payload).send().await;
    });
}

fn in_quiet_hours(start: u32, end: u32) -> bool {
    in_quiet_hours_at(chrono::Local::now().hour(), start, end)
}

/// Pure half-open check, [start, end), that also handles a window crossing
/// midnight (for example 23 to 7).
fn in_quiet_hours_at(hour: u32, start: u32, end: u32) -> bool {
    if start == end {
        return false;
    }
    if start < end {
        hour >= start && hour < end
    } else {
        hour >= start || hour < end
    }
}

pub(crate) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Cookie and proxy arguments shared by downloads, analysis and follow checks.
/// The same login context must be used everywhere or previews fail while
/// downloads succeed.
pub(crate) fn metadata_args(settings: &crate::settings::AppSettings) -> Vec<String> {
    let mut args = Vec::new();
    let cookie_file = settings.cookie_file.trim();
    let cookie_browser = settings.cookies_from_browser.trim();
    // A cookies file takes precedence: Chrome 127+ blocks DPAPI access,
    // so --cookies-from-browser fails the whole download on Windows.
    if !cookie_file.is_empty() && std::path::PathBuf::from(cookie_file).is_file() {
        args.push("--cookies".to_string());
        args.push(cookie_file.to_string());
    } else if !cookie_browser.is_empty() {
        args.push("--cookies-from-browser".to_string());
        args.push(cookie_browser.to_string());
    }
    if !settings.proxy.trim().is_empty() {
        args.push("--proxy".to_string());
        args.push(settings.proxy.trim().to_string());
    }
    args
}

fn build_args(
    item_url: &str,
    mode: DownloadMode,
    quality: &str,
    format_id: Option<&str>,
    playlist_items: Option<&str>,
    settings: &crate::settings::AppSettings,
    output_dir: &str,
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--newline".to_string(),
        // --print makes yt-dlp quiet by default, which disables its progress
        // bar. Force it back on so percent, speed, ETA and size reach the UI.
        "--progress".to_string(),
        "--no-colors".to_string(),
        "--print".to_string(),
        "after_move:GettaFile:%(filepath)s".to_string(),
    ];

    // yt-dlp expands %(...)s in -o, so a literal % in the folder name must
    // be escaped or "Video 50%" would corrupt or change the template.
    let safe_dir = output_dir.replace('%', "%%");
    let template = if settings.organize_by_platform {
        format!("{safe_dir}/%(extractor_key)s/{}", settings.filename_template)
    } else {
        format!("{safe_dir}/{}", settings.filename_template)
    };
    args.push("-o".to_string());
    args.push(template);

    if let Some(items) = playlist_items.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--playlist-items".to_string());
        args.push(items.to_string());
    }

    if settings.skip_existing {
        args.push("--no-overwrites".to_string());
    }
    if settings.download_archive {
        // yt-dlp records video ids and skips links already downloaded.
        let archive = crate::storage::data_dir().join("download-archive.txt");
        args.push("--download-archive".to_string());
        args.push(archive.to_string_lossy().into_owned());
    }

    match mode {
        DownloadMode::Audio => {
            args.push("-x".to_string());
            args.push("--audio-format".to_string());
            args.push("m4a".to_string());
        }
        DownloadMode::Subs => {
            // Subtitles only: no media is fetched, just the SRT/VTT tracks.
            args.push("--skip-download".to_string());
            args.push("--write-subs".to_string());
            if !settings.subtitle_lang.trim().is_empty() {
                args.push("--sub-langs".to_string());
                args.push(settings.subtitle_lang.clone());
            } else {
                args.push("--all-subs".to_string());
            }
        }
        DownloadMode::Auto | DownloadMode::Mute => {
            if let Some(fmt) = format_id.filter(|f| !f.trim().is_empty()) {
                args.push("-f".to_string());
                args.push(fmt.to_string());
            } else if mode == DownloadMode::Mute {
                args.push("-f".to_string());
                args.push(match quality {
                    "best" => "bv*".to_string(),
                    h => format!("bv*[height<={h}]/bv*"),
                });
            } else {
                args.push("-f".to_string());
                args.push(match quality {
                    "best" => "bv*+ba/b".to_string(),
                    h => format!("bv*[height<={h}]+ba/b[height<={h}]/bv*+ba/b"),
                });
            }
        }
    }

    if settings.embed_metadata {
        args.push("--embed-metadata".to_string());
    }
    if settings.embed_thumbnail {
        args.push("--embed-thumbnail".to_string());
    }
    if settings.write_subtitles && !settings.subtitle_lang.trim().is_empty() {
        args.push("--write-subs".to_string());
        args.push("--sub-langs".to_string());
        args.push(settings.subtitle_lang.clone());
    }
    if settings.sponsorblock {
        args.push("--sponsorblock-remove".to_string());
        args.push("sponsor,selfpromo,interaction".to_string());
    }
    if settings.split_by_chapters {
        args.push("--split-chapters".to_string());
    }
    if settings.live_from_start {
        args.push("--live-from-start".to_string());
    }
    if settings.speed_limit_mbps > 0 {
        args.push("--limit-rate".to_string());
        args.push(format!("{}M", settings.speed_limit_mbps));
    }
    if settings.concurrent_fragments > 0 {
        args.push("--concurrent-fragments".to_string());
        args.push(settings.concurrent_fragments.to_string());
    }
    args.extend(metadata_args(settings));

    let lower_url = item_url.to_ascii_lowercase();
    let single_video = lower_url.contains("/watch?") || lower_url.contains("youtu.be/");
    // A watch URL with &list= is still one video unless the user picked
    // playlist entries; forcing --yes-playlist downloads the whole list.
    if playlist_items.is_none() && single_video {
        args.push("--no-playlist".to_string());
    } else {
        args.push("--yes-playlist".to_string());
    }
    // End of options: a URL that somehow starts with '-' can never be read
    // as a yt-dlp flag.
    args.push("--".to_string());
    args.push(item_url.to_string());
    args
}

/// True only while this background job is still the current attempt.
fn is_current(app: &tauri::AppHandle, id: u64, generation: u64) -> bool {
    app.try_state::<AppState>()
        .map(|state| {
            state
                .queue
                .inner
                .lock()
                .map(|inner| {
                    inner
                        .items
                        .iter()
                        .find(|i| i.id == id)
                        .map_or(false, |i| i.generation == generation)
                })
                .unwrap_or(false)
        })
        .unwrap_or(false)
}

fn spawn_job(app: tauri::AppHandle, id: u64, generation: u64) {
    tauri::async_runtime::spawn(async move {
        let direct = app
            .try_state::<AppState>()
            .and_then(|state| {
                state
                    .queue
                    .inner
                    .lock()
                    .ok()
                    .and_then(|inner| inner.items.iter().find(|i| i.id == id).map(|i| i.direct))
            })
            .unwrap_or(false);
        if direct {
            run_direct_job(app, id, generation).await;
        } else {
            run_job(app, id, generation).await;
        }
    });
}

/// Native http(s) downloader for direct file links. Streams to a `.part`
/// file, resumes an existing partial file with a Range request, and reports
/// progress through the same queue snapshot as yt-dlp jobs.
async fn run_direct_job(app: tauri::AppHandle, id: u64, generation: u64) {
    let (url, output_dir, limit, proxy, expected_sha256) = {
        let Some(state) = app.try_state::<AppState>() else { return };
        let settings = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(item) = state
            .queue
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .items
            .iter()
            .find(|i| i.id == id)
            .cloned()
        else {
            return;
        };
        let dir = item.output_dir.clone().unwrap_or_else(|| settings.output_dir.clone());
        (
            item.url,
            dir,
            if item.speed_limit_mbps > 0 { item.speed_limit_mbps } else { settings.speed_limit_mbps },
            settings.proxy.trim().to_string(),
            item.expected_sha256.clone(),
        )
    };
    if tokio::fs::create_dir_all(&output_dir).await.is_err() {
        finalize_error(&app, id, "The download folder cannot be created.", false);
        return;
    }
    let name = crate::direct::filename_from_url(&url);
    let final_path =
        crate::direct::unique_path(std::path::Path::new(&output_dir), &name);
    let part_path = crate::direct::part_path(&final_path, id);
    if let Some(state) = app.try_state::<AppState>() {
        let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
            item.part_path = Some(part_path.to_string_lossy().into_owned());
        }
    }
    let existing = tokio::fs::metadata(&part_path).await.ok().map(|m| m.len()).unwrap_or(0);
    let mut builder = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .user_agent(concat!("Getta/", env!("CARGO_PKG_VERSION")));
    if !proxy.is_empty() {
        if let Ok(proxy_obj) = reqwest::Proxy::all(&proxy) {
            builder = builder.proxy(proxy_obj);
        }
    }
    let client = builder.build().unwrap_or_else(|_| reqwest::Client::new());
    let mut request = client.get(&url);
    if existing > 0 {
        request = request.header("Range", format!("bytes={existing}-"));
    }
    let response = match request.send().await {
        Ok(response) => response,
        Err(e) => {
            finalize_maybe_retry(&app, id, &format!("Network error: {e}"));
            return;
        }
    };
    if !response.status().is_success() && response.status().as_u16() != 206 {
        finalize_error(
            &app,
            id,
            &format!("Server returned HTTP {}", response.status().as_u16()),
            false,
        );
        return;
    }
    let resumed = response.status().as_u16() == 206 && existing > 0;
    let total = response
        .content_length()
        .map(|n| if resumed { n + existing } else { n });
    let mut file = match tokio::fs::OpenOptions::new()
        .create(true)
        .append(resumed)
        .truncate(!resumed)
        .open(&part_path)
        .await
    {
        Ok(file) => file,
        Err(e) => {
            finalize_error(&app, id, &format!("Cannot write file: {e}"), false);
            return;
        }
    };
    let mut stream = response.bytes_stream();
    let mut downloaded = if resumed { existing } else { 0u64 };
    let mut last_emit = std::time::Instant::now();
    loop {
        // A total request timeout would kill long downloads, so only a
        // stalled stream (no chunk for 60s) aborts the transfer.
        let next = tokio::time::timeout(
            Duration::from_secs(60),
            futures::StreamExt::next(&mut stream),
        )
        .await;
        let chunk = match next {
            Ok(chunk) => chunk,
            Err(_) => {
                if is_current(&app, id, generation) {
                    finalize_maybe_retry(&app, id, "The connection stalled.");
                }
                return;
            }
        };
        let Some(chunk) = chunk else { break };
        if !is_current(&app, id, generation) {
            return;
        }
        let Ok(bytes) = chunk else {
            if is_current(&app, id, generation) {
                finalize_maybe_retry(&app, id, "The connection was interrupted.");
            }
            return;
        };
        if file.write_all(&bytes).await.is_err() {
            if is_current(&app, id, generation) {
                finalize_error(&app, id, "Could not write the downloaded file.", false);
            }
            return;
        }
        downloaded = downloaded.saturating_add(bytes.len() as u64);
        if limit > 0 {
            let delay = Duration::from_millis((bytes.len() as f64 / (limit as f64 * 1_048_576.0) * 1000.0).ceil() as u64);
            if delay > Duration::from_millis(1) {
                tokio::time::sleep(delay).await;
            }
        }
        if last_emit.elapsed() >= Duration::from_millis(250) {
            last_emit = std::time::Instant::now();
            if let Some(state) = app.try_state::<AppState>() {
                let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                    item.downloaded_bytes = downloaded;
                    item.total_bytes = total;
                    item.percent = total
                        .map(|t| if t > 0 { ((downloaded as f64 / t as f64) * 100.0).min(100.0) } else { 0.0 })
                        .unwrap_or(0.0);
                    item.phase = Some("downloading".to_string());
                }
            }
            emit_queue(&app);
        }
    }
    // A pause, cancel or retry may have invalidated this attempt while the
    // last chunks were arriving. Never finalize an attempt that is no longer
    // current: the item may already belong to a fresh job.
    if !is_current(&app, id, generation) {
        return;
    }
    if file.flush().await.is_err() {
        finalize_error(&app, id, "Could not write the downloaded file.", false);
        return;
    }
    drop(file);
    if let Some(expected) = expected_sha256.as_ref() {
        let hash_path = part_path.to_string_lossy().into_owned();
        let actual = match hash_file_async(hash_path).await {
            Ok(value) => value,
            Err(e) => {
                finalize_error(&app, id, &format!("Checksum verification failed: {e}"), false);
                return;
            }
        };
        let matched = actual
            .as_deref()
            .map(|digest| digest.eq_ignore_ascii_case(expected.trim()))
            .unwrap_or(false);
        if !matched {
            let message = format!(
                "Checksum mismatch. Expected {}, got {}.",
                expected,
                actual.unwrap_or_else(|| "no readable file".to_string())
            );
            checksum_failure(&app, id, &message);
            return;
        }
    }
    // Hashing can take a while on a big file. Do not rename a file for an
    // attempt that was paused or cancelled in the meantime.
    if !is_current(&app, id, generation) {
        return;
    }
    if tokio::fs::rename(&part_path, &final_path).await.is_err() {
        finalize_error(&app, id, "Could not finalize the downloaded file.", false);
        return;
    }
    if let Some(state) = app.try_state::<AppState>() {
        let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
            item.part_path = None;
        }
    }
    let size = tokio::fs::metadata(&final_path).await.ok().map(|m| m.len());
    let (title, platform, thumbnail, quality) = {
        let Some(state) = app.try_state::<AppState>() else { return };
        let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(item) = inner.items.iter_mut().find(|i| i.id == id) else { return };
        item.status = QueueStatus::Done;
        item.percent = 100.0;
        item.downloaded_bytes = size.unwrap_or(downloaded);
        item.total_bytes = size.or(total);
        item.speed_bps = 0;
        item.eta_seconds = None;
        item.phase = None;
        item.pid = None;
        (
            item.title.clone(),
            item.platform.clone(),
            item.thumbnail_url.clone(),
            item.quality.clone(),
        )
    };
    if let Some(state) = app.try_state::<AppState>() {
        let _ = app.asset_protocol_scope().allow_file(&final_path);
        history::push(
            &state.data_dir,
            crate::models::HistoryEntry {
                id: uuid::Uuid::new_v4().to_string(),
                url: url.clone(),
                platform,
                title: title.clone(),
                file_path: Some(final_path.to_string_lossy().into_owned()),
                file_size_bytes: size,
                success: true,
                error: None,
                completed_at: now_secs(),
                thumbnail_url: thumbnail,
                quality: Some(quality),
                download_mode: Some("auto".to_string()),
                tags: Vec::new(),
                rating: 0,
                note: String::new(),
                favorite: false,
                watch_later: false,
            },
        );
        let _ = recovery::remove(&state.data_dir, id);
        crate::features::audit(&state.data_dir, "direct_download", &url);
    }
    emit_queue(&app);
    notify_webhook(&app, "done", &title, &url, None);
    state_queue_start(&app);
}

fn state_queue_start(app: &tauri::AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.queue.try_start_next(app);
    }
}

async fn run_job(app: tauri::AppHandle, id: u64, generation: u64) {
    let (output_dir, args, ytdlp_path) = {
        let Some(state) = app.try_state::<AppState>() else { return };
        let mut settings = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(item) = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner()).items.iter().find(|i| i.id == id).cloned() else {
            return;
        };
        // A per-item cap overrides the global one without mutating settings.
        if item.speed_limit_mbps > 0 {
            settings.speed_limit_mbps = item.speed_limit_mbps;
        }
        if let Some(template) = item.filename_template.as_ref() {
            settings.filename_template = template.clone();
        }
        // Rules redirect the folder only when the user did not pick one for this item.
        let output_dir = item
            .output_dir
            .clone()
            .filter(|d| !d.trim().is_empty())
            .unwrap_or_else(|| crate::settings::resolve_download_dir(&settings, &item.url, &settings.output_dir));
        let ytdlp_path = ytdlp::locate_ytdlp(settings.ytdlp_path.as_deref(), &state.data_dir);
        let args = build_args(&item.url, item.download_mode, &item.quality, item.format_id.as_deref(), item.playlist_items.as_deref(), &settings, &output_dir);
        (output_dir, args, ytdlp_path)
    };

    if tokio::fs::create_dir_all(&output_dir).await.is_err() {
        if is_current(&app, id, generation) {
            finalize_error(&app, id, "The download folder cannot be created.", false);
        }
        return;
    }
    let Some(ytdlp_path) = ytdlp_path else {
        if is_current(&app, id, generation) {
            finalize_error(&app, id, "The download engine is not installed. Install it in Settings, Engine.", false);
        }
        return;
    };

    let mut command = Command::new(&ytdlp_path);
    command
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PYTHONUTF8", "1")
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH")
        .kill_on_drop(true);
    // Own process group so pause and cancel reach yt-dlp's children
    // (ffmpeg, the PyInstaller helper) on Unix.
    #[cfg(unix)]
    command.process_group(0);
    ytdlp::hide_console_tokio(&mut command);

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) => {
            if is_current(&app, id, generation) {
                finalize_error(&app, id, &format!("Could not start yt-dlp: {e}"), false);
            }
            return;
        }
    };

    {
        if let Some(state) = app.try_state::<AppState>() {
            let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                if item.generation != generation {
                    return;
                }
                item.pid = child.id();
                item.phase = Some("fetching info".to_string());
            }
        }
    }

    let stderr = child.stderr.take();
    let stderr_task = tokio::spawn(async move {
        let mut tail: Vec<String> = Vec::new();
        if let Some(stream) = stderr {
            let mut lines = BufReader::new(stream).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                tail.push(line);
                if tail.len() > 60 {
                    tail.remove(0);
                }
            }
        }
        tail
    });

    let mut last_emit = Instant::now();
    if let Some(stdout) = child.stdout.take() {
        let mut lines = BufReader::new(stdout).lines();
        let mut structural_emit = false;
        while let Ok(Some(line)) = lines.next_line().await {
            match ytdlp::parse_line(&line) {
                ytdlp::LineEvent::Progress { percent, total_bytes, downloaded_bytes, speed_bps, eta_seconds } => {
                    if let Some(state) = app.try_state::<AppState>() {
                        let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                            if item.generation != generation || item.cancelled {
                                continue;
                            }
                            item.percent = percent;
                            item.total_bytes = total_bytes.or(item.total_bytes);
                            if let Some(bytes) = downloaded_bytes {
                                item.downloaded_bytes = bytes.max(item.downloaded_bytes);
                            }
                            item.speed_bps = speed_bps.unwrap_or(0);
                            item.eta_seconds = eta_seconds;
                            item.phase = Some("downloading".to_string());
                            if let Some(total) = item.total_bytes {
                                item.downloaded_bytes = ((percent / 100.0) * total as f64) as u64;
                            }
                        }
                    }
                    structural_emit = false;
                }
                ytdlp::LineEvent::Bytes { downloaded_bytes, speed_bps, eta_seconds } => {
                    if let Some(state) = app.try_state::<AppState>() {
                        let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                            if item.generation != generation || item.cancelled {
                                structural_emit = false;
                                continue;
                            }
                            item.downloaded_bytes = downloaded_bytes.max(item.downloaded_bytes);
                            item.speed_bps = speed_bps.unwrap_or(0);
                            item.eta_seconds = eta_seconds;
                        }
                    }
                    structural_emit = false;
                }
                ytdlp::LineEvent::Destination(path) => {
                    if let Some(state) = app.try_state::<AppState>() {
                        let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                            if item.generation != generation {
                                structural_emit = false;
                                continue;
                            }
                            if !item.file_paths.contains(&path) {
                                item.file_paths.push(path.clone());
                            }
                            item.file_path = Some(path);
                            item.file_count = Some(item.file_count.unwrap_or(0) + 1);
                            item.phase = Some("saving".to_string());
                        }
                    }
                    structural_emit = true;
                }
                ytdlp::LineEvent::PostProcess(phase) => {
                    if let Some(state) = app.try_state::<AppState>() {
                        let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                            if item.generation == generation {
                                item.phase = Some(phase);
                            }
                        }
                    }
                    structural_emit = true;
                }
                ytdlp::LineEvent::Ignored => {}
            }
            if structural_emit || last_emit.elapsed() >= Duration::from_millis(250) {
                last_emit = Instant::now();
                emit_queue(&app);
            }
        }
    }

    let exit = child.wait().await;
    let stderr_tail = stderr_task.await.unwrap_or_default();
    if !is_current(&app, id, generation) {
        // Cancelled, removed, paused into a new attempt, or retried.
        emit_queue(&app);
        return;
    }

    match exit {
        Ok(status) if status.success() => {
            let (title, url, file_paths, fallback_path, file_size, platform, thumbnail_url, quality, mode, expected_sha256) = {
                let Some(state) = app.try_state::<AppState>() else { return };
                let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
                let Some(item) = inner.items.iter_mut().find(|i| i.id == id) else { return };
                if item.generation != generation {
                    return;
                }
                item.status = QueueStatus::Done;
                item.percent = 100.0;
                item.speed_bps = 0;
                item.eta_seconds = None;
                item.phase = None;
                item.pid = None;
                let size = item.file_path.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len());
                item.downloaded_bytes = size
                    .or(item.total_bytes)
                    .unwrap_or(item.downloaded_bytes);
                let paths = item.file_paths.clone();
                let fallback_path = item.file_path.clone();
                (
                    item.title.clone(),
                    item.url.clone(),
                    paths,
                    fallback_path,
                    size,
                    item.platform.clone(),
                    item.thumbnail_url.clone(),
                    item.quality.clone(),
                    item.download_mode.as_str().to_string(),
                    item.expected_sha256.clone(),
                )
            };
            if let Some(expected) = expected_sha256.as_ref() {
                let target = file_paths.first().or(fallback_path.as_ref());
                let actual = match target {
                    Some(path) => match hash_file_async(path.clone()).await {
                        Ok(value) => value,
                        Err(e) => {
                            finalize_error(
                                &app,
                                id,
                                &format!("Checksum verification failed: {e}"),
                                false,
                            );
                            return;
                        }
                    },
                    None => None,
                };
                let matched = actual
                    .as_deref()
                    .map(|digest| digest.eq_ignore_ascii_case(expected.trim()))
                    .unwrap_or(false);
                if !matched {
                    let message = format!(
                        "Checksum mismatch. Expected {}, got {}.",
                        expected,
                        actual.unwrap_or_else(|| "no readable file".to_string())
                    );
                    checksum_failure(&app, id, &message);
                    return;
                }
            }
            if let Some(state) = app.try_state::<AppState>() {
                // A playlist can produce several files. Record all of them so
                // "remove and delete file" cleans up the whole download.
                // Intermediate streams (for example video.f137.mp4 before a
                // merge) also print a Destination and are then deleted, so
                // only paths that still exist become history rows.
                let paths = existing_files(if file_paths.is_empty() {
                    fallback_path.into_iter().collect()
                } else {
                    file_paths
                });
                if paths.is_empty() {
                    // Subtitle-only downloads produce no after_move print.
                    // Keep a history row even without a file path.
                    history::push(
                        &state.data_dir,
                        crate::models::HistoryEntry {
                            id: uuid::Uuid::new_v4().to_string(),
                            url: url.clone(),
                            platform: platform.clone(),
                            title: title.clone(),
                            file_path: None,
                            file_size_bytes: None,
                            success: true,
                            error: None,
                            completed_at: now_secs(),
                            thumbnail_url: thumbnail_url.clone(),
                            quality: Some(quality.clone()),
                            download_mode: Some(mode.clone()),
                            tags: Vec::new(),
                            rating: 0,
                            note: String::new(),
                            favorite: false,
                            watch_later: false,
                        },
                    );
                }
                // Optional post-download move or copy runs first so every
                // history row points at the file's real location.
                let (post_action, post_dir) = state
                    .settings
                    .lock()
                    .map(|s| (s.post_action.clone(), s.post_action_dir.clone()))
                    .unwrap_or_default();
                let relocate = matches!(post_action.as_str(), "move" | "copy")
                    && !post_dir.trim().is_empty();
                if relocate {
                    let _ = std::fs::create_dir_all(post_dir.trim());
                }
                for path in &paths {
                    let mut path = path.clone();
                    if relocate {
                        let source = std::path::PathBuf::from(&path);
                        if let Some(name) = source
                            .file_name()
                            .and_then(|n| n.to_str())
                            .map(str::to_string)
                        {
                            let base = std::path::PathBuf::from(post_dir.trim());
                            let target = crate::direct::unique_path(&base, &name);
                            let action = post_action.clone();
                            let moved = tokio::task::spawn_blocking(move || {
                                if action == "move" {
                                    if std::fs::rename(&source, &target).is_ok() {
                                        return Some(target);
                                    }
                                    // Different drive or volume: copy, then
                                    // remove the source only on success.
                                    if std::fs::copy(&source, &target).is_ok()
                                        && std::fs::remove_file(&source).is_ok()
                                    {
                                        return Some(target);
                                    }
                                    None
                                } else if std::fs::copy(&source, &target).is_ok() {
                                    Some(target)
                                } else {
                                    None
                                }
                            })
                            .await
                            .ok()
                            .flatten();
                            if let Some(moved) = moved {
                                let _ = app.asset_protocol_scope().allow_file(&moved);
                                path = moved.to_string_lossy().into_owned();
                            }
                        }
                    }
                    if std::path::Path::new(&path).is_file() {
                        let _ = app.asset_protocol_scope().allow_file(&path);
                    }
                    let size = std::fs::metadata(&path).ok().map(|m| m.len());
                    history::push(
                        &state.data_dir,
                        crate::models::HistoryEntry {
                            id: uuid::Uuid::new_v4().to_string(),
                            url: url.clone(),
                            platform: platform.clone(),
                            title: title.clone(),
                            file_path: Some(path.clone()),
                            file_size_bytes: size.or(file_size),
                            success: true,
                            error: None,
                            completed_at: now_secs(),
                            thumbnail_url: thumbnail_url.clone(),
                            quality: Some(quality.clone()),
                            download_mode: Some(mode.clone()),
                            tags: Vec::new(),
                            rating: 0,
                            note: String::new(),
                            favorite: false,
                            watch_later: false,
                        },
                    );
                }
                let _ = recovery::remove(&state.data_dir, id);
            }
            emit_queue(&app);
            notify_webhook(&app, "done", &title, &url, None);
            if let Some(state) = app.try_state::<AppState>() {
                state.queue.try_start_next(&app);
            }
        }
        Ok(status) => {
            let tail = stderr_tail.join("\n");
            let message = if tail.trim().is_empty() {
                format!("yt-dlp exited with code {}", status.code().unwrap_or(-1))
            } else {
                tail.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("unknown error").to_string()
            };
            if is_current(&app, id, generation) {
                finalize_maybe_retry(&app, id, &message);
            }
        }
        Err(e) => {
            if is_current(&app, id, generation) {
                finalize_error(&app, id, &format!("yt-dlp failed to run: {e}"), false);
            }
        }
    }
}

/// Exponential backoff for a retry, with a 10 minute ceiling.
fn retry_delay_secs(base_delay: u64, multiplier: f64, retry_count: u32) -> u64 {
    ((base_delay as f64) * multiplier.powi(retry_count.min(6) as i32))
        .round()
        .max(1.0)
        .min(600.0) as u64
}

fn finalize_maybe_retry(app: &tauri::AppHandle, id: u64, message: &str) {
    let (max_retries, base_delay, multiplier, storm_cap) = app
        .try_state::<AppState>()
        .and_then(|state| {
            state.settings.lock().ok().map(|s| {
                (
                    s.max_retries,
                    s.retry_delay_secs.max(1),
                    s.retry_multiplier.max(1.0),
                    s.retry_storm_cap.max(1),
                )
            })
        })
        .unwrap_or((3, 2, 2.0, 3));

    let (category, retryable) = ytdlp::classify_error(message);
    let retry_count = {
        let Some(state) = app.try_state::<AppState>() else { return };
        let inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
        match inner.items.iter().find(|i| i.id == id) {
            Some(item) => item.retry_count,
            None => return,
        }
    };

    let can_retry = retryable && (category == "rate_limited" || category == "unknown")
        && retry_count < max_retries;

    if can_retry {
        let delay_secs = retry_delay_secs(base_delay, multiplier, retry_count);
        // Count and claim the retry slot under one lock. Checking first and
        // writing later lets several failures all see a free slot.
        let claimed = app
            .try_state::<AppState>()
            .map(|state| {
                let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
                let in_flight = inner
                    .items
                    .iter()
                    .filter(|i| {
                        i.status == QueueStatus::Queued
                            && i.phase
                                .as_deref()
                                .map(|p| p.starts_with("retrying"))
                                .unwrap_or(false)
                    })
                    .count() as u32;
                if in_flight >= storm_cap {
                    return false;
                }
                if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                    item.generation = next_generation();
                    item.next_attempt_at = Some(now_secs() + delay_secs as i64);
                    item.status = QueueStatus::Queued;
                    item.retry_count += 1;
                    item.pid = None;
                    item.phase = Some(format!("retrying in {delay_secs}s"));
                    item.speed_bps = 0;
                    item.eta_seconds = None;
                    true
                } else {
                    false
                }
            })
            .unwrap_or(false);
        if !claimed {
            // The retry cap is full. Never leave the item Active with no
            // process behind it: mark it failed so it frees its slot.
            finalize_error(app, id, message, retryable);
            return;
        }
        emit_queue(app);
        let retry_app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(delay_secs)).await;
            if let Some(state) = retry_app.try_state::<AppState>() {
                if let Ok(mut inner) = state.queue.inner.lock() {
                    if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                        item.next_attempt_at = None;
                    }
                }
                state.queue.try_start_next(&retry_app);
            }
        });
        return;
    }

    finalize_error(app, id, message, retryable);
}

fn finalize_error(app: &tauri::AppHandle, id: u64, message: &str, retryable: bool) {
    let (url, title, platform, quality, mode) = {
        let Some(state) = app.try_state::<AppState>() else { return };
        let mut inner = state.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(item) = inner.items.iter_mut().find(|i| i.id == id) else { return };
        item.status = QueueStatus::Error;
        item.error_message = Some(message.to_string());
        item.retryable = retryable;
        item.pid = None;
        item.speed_bps = 0;
        item.phase = None;
        (
            item.url.clone(),
            item.title.clone(),
            item.platform.clone(),
            item.quality.clone(),
            item.download_mode.as_str().to_string(),
        )
    };
    notify_webhook(app, "error", &title, &url, Some(message));
    if let Some(state) = app.try_state::<AppState>() {
        history::push(
            &state.data_dir,
            crate::models::HistoryEntry {
                id: uuid::Uuid::new_v4().to_string(),
                url,
                platform,
                title,
                file_path: None,
                file_size_bytes: None,
                success: false,
                error: Some(message.to_string()),
                completed_at: now_secs(),
                thumbnail_url: None,
                quality: Some(quality),
                download_mode: Some(mode),
                tags: Vec::new(),
                rating: 0,
                note: String::new(),
                favorite: false,
                watch_later: false,
            },
        );
        let _ = recovery::remove(&state.data_dir, id);
    }
    emit_queue(app);
    if let Some(state) = app.try_state::<AppState>() {
        state.queue.try_start_next(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_settings() -> crate::settings::AppSettings {
        crate::settings::AppSettings::default()
    }

    #[test]
    fn quiet_hours_window_wraps_midnight() {
        // 23:00 to 07:00
        assert!(in_quiet_hours_at(23, 23, 7));
        assert!(in_quiet_hours_at(0, 23, 7));
        assert!(in_quiet_hours_at(6, 23, 7));
        assert!(!in_quiet_hours_at(7, 23, 7));
        assert!(!in_quiet_hours_at(12, 23, 7));
        // A daytime window does not wrap.
        assert!(in_quiet_hours_at(9, 9, 17));
        assert!(!in_quiet_hours_at(17, 9, 17));
        assert!(!in_quiet_hours_at(8, 9, 17));
        // Equal bounds disable quiet hours.
        assert!(!in_quiet_hours_at(10, 10, 10));
    }

    #[test]
    fn build_args_audio_mode_extracts() {
        let args = build_args("https://example.com/v", DownloadMode::Audio, "best", None, None, &test_settings(), "/tmp/out");
        let joined = args.join(" ");
        assert!(joined.contains("-x"));
        assert!(joined.contains("--audio-format m4a"));
        assert!(joined.contains("/tmp/out/"));
    }

    #[test]
    fn build_args_forces_progress_output() {
        let args = build_args("https://example.com/v", DownloadMode::Auto, "best", None, None, &test_settings(), "/tmp/out");
        let joined = args.join(" ");
        assert!(joined.contains("--progress"), "progress must be enabled even with --print");
        assert!(joined.contains("--newline"));
        assert!(joined.contains("after_move:GettaFile:%(filepath)s"));
    }

    #[test]
    fn build_args_download_archive_when_enabled() {
        let mut settings = test_settings();
        settings.download_archive = true;
        let args = build_args("https://example.com/v", DownloadMode::Auto, "best", None, None, &settings, "/tmp/out");
        let joined = args.join(" ");
        assert!(joined.contains("--download-archive"));
        assert!(joined.contains("download-archive.txt"));
    }

    #[test]
    fn build_args_metadata_args_shared() {
        let mut settings = test_settings();
        settings.proxy = "http://127.0.0.1:8080".to_string();
        let parsed = metadata_args(&settings);
        assert_eq!(parsed, vec!["--proxy".to_string(), "http://127.0.0.1:8080".to_string()]);
    }

    #[test]
    fn build_args_quality_cap() {
        let args = build_args("https://example.com/v", DownloadMode::Auto, "1080", None, None, &test_settings(), "/tmp/out");
        let joined = args.join(" ");
        assert!(joined.contains("bv*[height<=1080]+ba/b[height<=1080]/bv*+ba/b"));
    }

    #[test]
    fn build_args_mute_video_only() {
        let args = build_args("https://example.com/v", DownloadMode::Mute, "720", None, None, &test_settings(), "/tmp/out");
        let joined = args.join(" ");
        assert!(joined.contains("bv*[height<=720]/bv*"));
        assert!(!joined.contains("+ba"));
    }

    #[test]
    fn build_args_respects_speed_and_cookies() {
        let mut settings = test_settings();
        settings.speed_limit_mbps = 5;
        settings.cookies_from_browser = "firefox".to_string();
        let args = build_args("https://example.com/v", DownloadMode::Auto, "best", None, None, &settings, "/tmp/out");
        let joined = args.join(" ");
        assert!(joined.contains("--limit-rate 5M"));
        assert!(joined.contains("--cookies-from-browser firefox"));
    }

    #[test]
    fn build_args_organize_by_platform_prefixes_template() {
        let mut settings = test_settings();
        settings.organize_by_platform = true;
        let args = build_args("https://example.com/v", DownloadMode::Auto, "best", None, None, &settings, "/tmp/out");
        let joined = args.join(" ");
        assert!(joined.contains("/tmp/out/%(extractor_key)s/"));
    }

    #[test]
    fn validate_url_accepts_http_only() {
        assert_eq!(validate_url("https://example.com/watch?v=1").unwrap(), "https://example.com/watch?v=1");
        assert_eq!(validate_url("  https://example.com/  ").unwrap(), "https://example.com/");
        assert!(validate_url("ftp://example.com/file").is_err());
        assert!(validate_url("javascript:alert(1)").is_err());
        assert!(validate_url("magnet:?xt=urn:btih:abc").is_err());
        assert_eq!(validate_url("https://example.com/file.torrent").unwrap_err(), "Torrents and magnet links arrive in a later release.");
    }
    #[test]
    fn title_from_url_falls_back_to_host() {
        assert_eq!(title_from_url("https://example.com/path/to/file.mp4"), "file.mp4");
        assert_eq!(title_from_url("https://example.com/"), "example.com");
    }

    #[test]
    fn build_args_terminates_options_before_url() {
        let args = build_args("https://example.com/v", DownloadMode::Auto, "best", None, None, &test_settings(), "/tmp/out");
        let pos = args.iter().position(|a| a == "--").expect("-- separator");
        assert_eq!(args.get(pos + 1).map(String::as_str), Some("https://example.com/v"));
    }

    #[test]
    fn retry_delay_grows_and_caps() {
        assert_eq!(retry_delay_secs(2, 2.0, 0), 2);
        assert_eq!(retry_delay_secs(2, 2.0, 2), 8);
        assert_eq!(retry_delay_secs(2, 2.0, 6), 128);
        // The exponent is capped at 6, and the delay at 10 minutes.
        assert_eq!(retry_delay_secs(2, 2.0, 20), 128);
        assert_eq!(retry_delay_secs(100, 2.0, 6), 600);
        // A zero base delay still waits at least a second.
        assert_eq!(retry_delay_secs(0, 2.0, 0), 1);
    }

    #[test]
    fn existing_files_drops_vanished_intermediates() {
        let dir = std::env::temp_dir().join(format!("getta-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let kept = dir.join("final.mp4");
        std::fs::write(&kept, b"x").unwrap();
        let gone = dir.join("video.f137.mp4");
        let kept = kept.to_string_lossy().into_owned();
        let paths = vec![kept.clone(), gone.to_string_lossy().into_owned()];
        assert_eq!(existing_files(paths), vec![kept]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn runnable(id: u64, priority: i32) -> Runnable {
        Runnable {
            id,
            generation: id * 10,
            priority,
            status: QueueStatus::Queued,
            next_attempt_at: None,
            not_before: None,
            after_id: None,
        }
    }

    #[test]
    fn select_runnable_orders_by_priority_and_limits_slots() {
        let items = vec![runnable(1, 0), runnable(2, 5), runnable(3, 3)];
        let selected = select_runnable(items, &std::collections::HashSet::new(), 100, 2);
        assert_eq!(selected, vec![(2, 20), (3, 30)]);
    }

    #[test]
    fn select_runnable_is_stable_within_a_priority() {
        let items = vec![runnable(1, 1), runnable(2, 1), runnable(3, 1)];
        let selected = select_runnable(items, &std::collections::HashSet::new(), 100, 2);
        assert_eq!(selected, vec![(1, 10), (2, 20)]);
    }

    #[test]
    fn select_runnable_respects_schedule_and_retry_time() {
        let mut later = runnable(1, 0);
        later.not_before = Some(200);
        let mut retry = runnable(2, 0);
        retry.next_attempt_at = Some(200);
        let mut due = runnable(3, 0);
        due.not_before = Some(50);
        due.next_attempt_at = Some(50);
        let selected = select_runnable(vec![later, retry, due], &std::collections::HashSet::new(), 100, 5);
        assert_eq!(selected, vec![(3, 30)]);
    }

    #[test]
    fn select_runnable_waits_for_after_id() {
        let mut dependent = runnable(2, 0);
        dependent.after_id = Some(1);
        assert!(select_runnable(vec![dependent], &std::collections::HashSet::new(), 100, 5).is_empty());
        let finished: std::collections::HashSet<u64> = [1].into_iter().collect();
        assert_eq!(select_runnable(vec![dependent], &finished, 100, 5), vec![(2, 20)]);
    }

    #[test]
    fn select_runnable_skips_items_that_are_not_queued() {
        let mut active = runnable(1, 9);
        active.status = QueueStatus::Active;
        let mut paused = runnable(2, 9);
        paused.status = QueueStatus::Paused;
        let selected = select_runnable(
            vec![active, paused, runnable(3, 0)],
            &std::collections::HashSet::new(),
            100,
            5,
        );
        assert_eq!(selected, vec![(3, 30)]);
    }
}
