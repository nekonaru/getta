//! IPC commands. Every command returns `Result<T, String>`; errors are
//! already sanitized for display.

use std::process::Command;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::history;
use crate::models::{Analysis, DependencyInfo, EngineStatus, StartOptions};
use crate::settings::AppSettings;
use crate::ytdlp;
use crate::AppState;

#[tauri::command]
pub async fn analyze_url(app: AppHandle, url: String) -> Result<Analysis, String> {
    let resolved = maybe_resolve(&app, &url).await;
    crate::analyze::analyze(&app, &resolved).await
}

async fn maybe_resolve(app: &AppHandle, url: &str) -> String {
    let enabled = app
        .try_state::<AppState>()
        .and_then(|state| state.settings.lock().ok().map(|s| s.resolve_shortlinks))
        .unwrap_or(true);
    if enabled {
        crate::automation::resolve(url).await
    } else {
        url.to_string()
    }
}

#[tauri::command]
pub async fn run_tool(
    app: AppHandle,
    request: crate::models::ToolRequest,
) -> Result<String, String> {
    crate::tools::run_tool(&app, request).await
}

#[tauri::command]
pub async fn start_download(app: AppHandle, mut options: StartOptions) -> Result<u64, String> {
    options.url = maybe_resolve(&app, &options.url).await;
    app.try_state::<AppState>()
        .ok_or_else(|| "App is not ready yet.".to_string())?
        .queue
        .start(&app, &options.url, &options)
}

#[tauri::command]
pub async fn pause_download(app: AppHandle, id: u64) -> Result<(), String> {
    app.try_state::<AppState>()
        .ok_or_else(|| "App is not ready yet.".to_string())?
        .queue
        .pause(&app, id)
}

#[tauri::command]
pub async fn resume_download(app: AppHandle, id: u64) -> Result<(), String> {
    app.try_state::<AppState>()
        .ok_or_else(|| "App is not ready yet.".to_string())?
        .queue
        .resume(&app, id)
}

#[tauri::command]
pub async fn cancel_download(app: AppHandle, id: u64) -> Result<(), String> {
    if let Some(state) = app.try_state::<AppState>() {
        state.queue.cancel(&app, id);
    }
    Ok(())
}

#[tauri::command]
pub async fn clear_schedule(app: AppHandle, state: State<'_, AppState>, id: u64) -> Result<(), String> {
    state.queue.clear_schedule(&app, id);
    Ok(())
}

#[tauri::command]
pub async fn retry_download(app: AppHandle, id: u64) -> Result<(), String> {
    if let Some(state) = app.try_state::<AppState>() {
        state.queue.retry(&app, id);
    }
    Ok(())
}

#[tauri::command]
pub async fn remove_download(app: AppHandle, id: u64, delete_file: bool) -> Result<(), String> {
    if let Some(state) = app.try_state::<AppState>() {
        state.queue.remove(&app, id, delete_file);
    }
    Ok(())
}

#[tauri::command]
pub async fn retry_all_failed(state: State<'_, AppState>, app: AppHandle) -> Result<usize, String> {
    Ok(state.queue.retry_all_failed(&app))
}

#[tauri::command]
pub async fn clear_finished(app: AppHandle) -> Result<(), String> {
    if let Some(state) = app.try_state::<AppState>() {
        state.queue.clear_finished(&app);
    }
    Ok(())
}

#[tauri::command]
pub async fn pause_all(app: AppHandle) -> Result<(), String> {
    crate::queue::pause_all(&app)
}

#[tauri::command]
pub async fn resume_all(app: AppHandle) -> Result<(), String> {
    crate::queue::resume_all(&app)
}

#[tauri::command]
pub async fn move_item(state: State<'_, AppState>, app: AppHandle, id: u64, delta: i32) -> Result<(), String> {
    state.queue.move_item(&app, id, delta)
}

#[tauri::command]
pub async fn move_item_to(state: State<'_, AppState>, app: AppHandle, id: u64, target_index: u32) -> Result<(), String> {
    state.queue.move_item_to(&app, id, target_index)
}

#[tauri::command]
pub async fn get_recovery_items(state: State<'_, AppState>) -> Result<Vec<crate::models::RecoveryEntry>, String> {
    Ok(crate::recovery::list(&state.data_dir))
}

#[tauri::command]
pub async fn restore_recovery(app: AppHandle, state: State<'_, AppState>) -> Result<u64, String> {
    let entries = crate::recovery::list(&state.data_dir);
    let mut restored = 0u64;
    for entry in entries {
        let mut options = StartOptions::for_url(entry.url.clone());
        options.download_mode = entry.download_mode.clone();
        options.quality = entry.quality.clone();
        options.format_id = entry.format_id.clone();
        options.playlist_items = entry.playlist_items.clone();
        options.output_dir = entry.output_dir.clone();
        options.start_at = entry.start_at;
        if state
            .queue
            .start_counted(&app, &options.url, &options)
            .map(|(_, inserted)| inserted)
            .unwrap_or(false)
        {
            // start() pushes a fresh RecoveryEntry for the new attempt, so
            // remove only the original id. A clear-all here would delete the
            // fresh intents too.
            let _ = crate::recovery::remove(&state.data_dir, entry.id);
            restored += 1;
        }
        // Failed starts keep their original recovery entry for next launch.
    }
    Ok(restored)
}

#[tauri::command]
pub async fn dismiss_recovery(state: State<'_, AppState>) -> Result<(), String> {
    crate::recovery::clear(&state.data_dir).map_err(|e| e.to_string())
}

/// Drain links forwarded by a second instance that arrived before mount.
#[tauri::command]
pub async fn take_pending_links(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let links = state
        .pending_links
        .lock()
        .map_err(|_| "pending links locked".to_string())?
        .drain(..)
        .collect();
    Ok(links)
}

/// Queue every http(s) link found in a UTF-8 text file. One link per line or
/// separated by whitespace. At most 500 links per file.
#[tauri::command]
pub async fn import_links_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<usize, String> {
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("Could not read the link file: {e}"))?;
    let mut links: Vec<String> = Vec::new();
    for token in text.split_whitespace() {
        let token = token.trim().trim_matches(['\'', '"', ',', ';']);
        if (token.starts_with("http://") || token.starts_with("https://"))
            && !links.iter().any(|l| l == token)
        {
            links.push(token.to_string());
        }
    }
    if links.len() > 500 {
        return Err("This file has more than 500 links. Split it first.".to_string());
    }
    let quality = state
        .settings
        .lock()
        .map(|s| s.video_quality.clone())
        .unwrap_or_else(|_| "best".to_string());
    let mut added = 0usize;
    for url in links {
        let mut options = StartOptions::for_url(url.clone());
        options.quality = quality.clone();
        if state
            .queue
            .start_counted(&app, &url, &options)
            .map(|(_, inserted)| inserted)
            .unwrap_or(false)
        {
            added += 1;
        }
    }
    Ok(added)
}

#[tauri::command]
pub async fn queue_snapshot(state: State<'_, AppState>, app: AppHandle) -> Result<Vec<crate::models::QueueItemInfo>, String> {
    // Heal the queue: if an item is queued but capacity is free, spawn it.
    // Idempotent and safe to call on every snapshot.
    state.queue.try_start_next(&app);
    Ok(state.queue.snapshot())
}

#[tauri::command]
pub async fn history_list(app: AppHandle, state: State<'_, AppState>) -> Result<Vec<crate::models::HistoryEntry>, String> {
    let data_dir = state.data_dir.clone();
    let (entries, existing) = tokio::task::spawn_blocking(move || {
        let entries = history::list(&data_dir);
        let existing = entries
            .iter()
            .filter_map(|entry| entry.file_path.clone())
            .filter(|path| std::path::Path::new(path).is_file())
            .collect::<Vec<_>>();
        (entries, existing)
    })
    .await
    .map_err(|e| e.to_string())?;
    // Files saved in a custom output folder are not in the static asset
    // scope. Allow each known file explicitly so inline playback works.
    let mut allowed = state
        .allowed_assets
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    for path in &existing {
        if !allowed.contains(path) {
            let _ = app.asset_protocol_scope().allow_file(path);
            allowed.insert(path.clone());
        }
    }
    Ok(entries)
}

#[tauri::command]
pub async fn follow_list(state: State<'_, AppState>) -> Result<Vec<crate::models::FollowChannel>, String> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || crate::follows::list(&data_dir))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn follow_add(app: AppHandle, url: String) -> Result<crate::models::FollowChannel, String> {
    crate::follows::follow_add(&app, &url).await
}

#[tauri::command]
pub async fn follow_remove(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || crate::follows::remove(&data_dir, &id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn follow_set_auto(state: State<'_, AppState>, id: String, auto: bool) -> Result<bool, String> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || crate::follows::set_auto(&data_dir, &id, auto))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn follow_set_interval(
    state: State<'_, AppState>,
    id: String,
    secs: Option<i64>,
) -> Result<bool, String> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || crate::follows::set_interval(&data_dir, &id, secs))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn follow_check_now(app: AppHandle, id: String) -> Result<usize, String> {
    crate::follows::check_and_enqueue(&app, &id).await
}

#[tauri::command]
pub async fn follow_check_all(app: AppHandle) -> Result<usize, String> {
    let data_dir = app
        .try_state::<AppState>()
        .map(|state| state.data_dir.clone())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let list_dir = data_dir.clone();
    let follows = tokio::task::spawn_blocking(move || crate::follows::list(&list_dir))
        .await
        .map_err(|e| e.to_string())?;
    let mut total = 0usize;
    for follow in follows {
        match crate::follows::check_and_enqueue(&app, &follow.id).await {
            Ok(count) => total += count,
            Err(e) => tracing::warn!("follow check failed for {}: {e}", follow.title),
        }
    }
    Ok(total)
}

#[tauri::command]
pub async fn get_clipboard_text(app: AppHandle) -> Result<String, String> {
    app.clipboard()
        .read_text()
        .map_err(|e| format!("clipboard unreadable: {e}"))
}

#[tauri::command]
pub async fn set_clipboard_text(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard()
        .write_text(text)
        .map_err(|e| format!("clipboard unreadable: {e}"))
}

#[tauri::command]
pub async fn export_history_csv(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let data_dir = state.data_dir.clone();
    let target = std::path::PathBuf::from(path);
    tokio::task::spawn_blocking(move || history::export_csv(&data_dir, &target))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_diagnostics(state: State<'_, AppState>) -> Result<crate::maintenance::Diagnostics, String> {
    let data_dir = state.data_dir.clone();
    let settings = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    tokio::task::spawn_blocking(move || {
        crate::maintenance::diagnostics_from(&data_dir, &settings)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn export_queue(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let entries = crate::maintenance::queue_backup_entries(&state);
    let target = std::path::PathBuf::from(path);
    tokio::task::spawn_blocking(move || crate::maintenance::write_queue_backup(&entries, &target))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn import_queue(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<usize, String> {
    let target = std::path::PathBuf::from(path);
    let entries = tokio::task::spawn_blocking(move || crate::maintenance::read_queue_backup(&target))
        .await
        .map_err(|e| e.to_string())??;
    crate::maintenance::import_queue_entries(&app, &state, entries)
}

#[tauri::command]
pub async fn export_history_json(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let data_dir = state.data_dir.clone();
    let target = std::path::PathBuf::from(path);
    tokio::task::spawn_blocking(move || history::export_json(&data_dir, &target))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn cookie_bucket_check(path: String) -> Result<crate::cookies::CookieReport, String> {
    tokio::task::spawn_blocking(move || crate::cookies::check_path(&path))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn probe_chapters(state: State<'_, AppState>, path: String) -> Result<Vec<crate::models::ChapterMarker>, String> {
    let settings = state.settings.lock().map_err(|_| "settings locked".to_string())?.clone();
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || -> Result<Vec<crate::models::ChapterMarker>, String> {
        let input = std::path::PathBuf::from(&path);
        if !input.is_file() {
            return Err("That file no longer exists.".to_string());
        }
        let Some(ffprobe) = ytdlp::locate_ffprobe(settings.ffmpeg_path.as_deref(), &data_dir) else {
            return Err("ffprobe is not installed. Install FFmpeg in Settings, Engine.".to_string());
        };
        let mut command = std::process::Command::new(&ffprobe);
        command
            .args(["-v", "error", "-show_chapters", "-of", "json"])
            .arg(&input)
            .stdin(std::process::Stdio::null());
        ytdlp::hide_console_std(&mut command);
        let output = command.output().map_err(|e| format!("Could not run ffprobe: {e}"))?;
        let value: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|e| format!("Could not parse the ffprobe response: {e}"))?;
        let chapters = value.get("chapters").and_then(|c| c.as_array()).cloned().unwrap_or_default();
        let mut markers = Vec::with_capacity(chapters.len());
        for chapter in chapters {
            let read_time = |key: &str| -> f64 {
                chapter
                    .get(key)
                    .and_then(|v| {
                        v.as_str()
                            .and_then(|s| s.parse::<f64>().ok())
                            .or_else(|| v.as_f64())
                    })
                    .unwrap_or(0.0)
            };
            let title = chapter
                .get("tags")
                .and_then(|t| t.get("title"))
                .and_then(|t| t.as_str())
                .map(String::from);
            let start = read_time("start_time");
            let end = read_time("end_time").max(start);
            markers.push(crate::models::ChapterMarker {
                title,
                start_seconds: start,
                end_seconds: end,
            });
        }
        Ok(markers)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn find_duplicates(state: State<'_, AppState>) -> Result<Vec<Vec<String>>, String> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || {
        fn sha256_file(path: &std::path::Path) -> Option<String> {
            use sha2::Digest;
            let mut file = std::fs::File::open(path).ok()?;
            let mut hasher = sha2::Sha256::new();
            let mut buffer = vec![0u8; 1024 * 1024];
            loop {
                match std::io::Read::read(&mut file, &mut buffer) {
                    Ok(0) => break,
                    Ok(n) => hasher.update(&buffer[..n]),
                    Err(_) => return None,
                }
            }
            Some(hex::encode(hasher.finalize()))
        }

        let mut by_size: std::collections::HashMap<u64, Vec<(String, std::path::PathBuf)>> =
            std::collections::HashMap::new();
        for entry in history::list(&data_dir) {
            if !entry.success {
                continue;
            }
            let Some(path) = entry.file_path else { continue };
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            if meta.len() == 0 {
                continue;
            }
            by_size.entry(meta.len()).or_default().push((entry.id, std::path::PathBuf::from(path)));
        }

        let mut by_hash: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
        for (_, candidates) in by_size {
            if candidates.len() < 2 {
                continue;
            }
            for (id, path) in candidates {
                if let Some(hash) = sha256_file(&path) {
                    by_hash.entry(hash).or_default().push(id);
                }
            }
        }

        Ok(by_hash.into_values().filter(|ids| ids.len() >= 2).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn delete_files(state: State<'_, AppState>, paths: Vec<String>) -> Result<Vec<String>, String> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || {
        // Only files known to the library can be deleted through this command.
        let known: std::collections::HashSet<String> = history::list(&data_dir)
            .into_iter()
            .filter_map(|entry| entry.file_path)
            .collect();
        let mut removed = Vec::new();
        for raw in paths {
            if !known.contains(raw.trim()) {
                continue;
            }
            let path = std::path::PathBuf::from(raw.trim());
            if !path.is_file() {
                continue;
            }
            if std::fs::remove_file(&path).is_ok() {
                removed.push(raw.trim().to_string());
            }
        }
        Ok(removed)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn history_restore(
    state: State<'_, AppState>,
    entry: crate::models::HistoryEntry,
) -> Result<(), String> {
    let stored = state
        .removed_history
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&entry.id)
        .cloned()
        .ok_or_else(|| "This entry can no longer be restored.".to_string())?;
    let id = stored.id.clone();
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || crate::history::push(&data_dir, stored))
        .await
        .map_err(|e| e.to_string())?;
    state
        .removed_history
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id);
    Ok(())
}

#[tauri::command]
pub async fn reset_safe_mode(state: State<'_, AppState>) -> Result<AppSettings, String> {
    let _write = state.settings_write.lock().await;
    let updated = {
        let mut settings = state
            .settings
            .lock()
            .map_err(|_| "settings locked".to_string())?
            .clone();
        settings.safe_mode = false;
        settings.automation_errors = 0;
        settings
    };
    let save_dir = state.data_dir.clone();
    let save_settings = updated.clone();
    tokio::task::spawn_blocking(move || crate::settings::save(&save_dir, &save_settings))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    if let Ok(mut current) = state.settings.lock() {
        *current = updated.clone();
    }
    Ok(updated)
}

#[tauri::command]
pub async fn create_diagnostic_bundle(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    let output = state
        .settings
        .lock()
        .map(|s| std::path::PathBuf::from(&s.output_dir))
        .unwrap_or_else(|_| state.data_dir.clone());
    let _ = &app;
    let data_dir = state.data_dir.clone();
    let target = std::path::PathBuf::from(path);
    tokio::task::spawn_blocking(move || {
        let report = crate::features::health(&data_dir, &output, 0);
        crate::features::diagnostic_bundle(&data_dir, &target, &report)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn history_clear(state: State<'_, AppState>) -> Result<(), String> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || history::clear(&data_dir))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn history_remove(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let data_dir = state.data_dir.clone();
    let lookup_id = id.clone();
    let (removed, entry) = tokio::task::spawn_blocking(move || {
        let entry = history::list(&data_dir)
            .into_iter()
            .find(|e| e.id == lookup_id);
        let removed = history::remove(&data_dir, &lookup_id).map_err(|e| e.to_string())?;
        Ok::<_, String>((removed, entry))
    })
    .await
    .map_err(|e| e.to_string())??;
    if removed {
        if let Some(entry) = entry {
            // Undo may restore exactly the rows removed in this session,
            // never an arbitrary entry supplied by the webview.
            let mut stash = state.removed_history.lock().unwrap_or_else(|e| e.into_inner());
            if stash.len() >= 200 {
                stash.clear();
            }
            stash.insert(entry.id.clone(), entry);
        }
    }
    Ok(removed)
}

#[tauri::command]
pub async fn history_patch(
    state: State<'_, AppState>,
    id: String,
    tags: Option<Vec<String>>,
    rating: Option<u8>,
    note: Option<String>,
    favorite: Option<bool>,
    watch_later: Option<bool>,
) -> Result<bool, String> {
    let data_dir = state.data_dir.clone();
    let audit_id = id.clone();
    tokio::task::spawn_blocking(move || {
        let ok = crate::features::patch_history(
            &data_dir, &id, tags, rating, note, favorite, watch_later,
        )?;
        if ok {
            crate::features::audit(&data_dir, "history_patch", &audit_id);
        }
        Ok(ok)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn batch_rename(
    state: State<'_, AppState>,
    ids: Vec<String>,
    template: String,
) -> Result<usize, String> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || {
        let count = crate::features::batch_rename(&data_dir, &ids, &template)?;
        crate::features::audit(&data_dir, "batch_rename", &count.to_string());
        Ok(count)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_health(
    app: AppHandle,
    state: State<'_, AppState>,
    needed_bytes: u64,
) -> Result<crate::features::HealthReport, String> {
    let output = state
        .settings
        .lock()
        .map(|s| std::path::PathBuf::from(&s.output_dir))
        .unwrap_or_else(|_| crate::storage::data_dir());
    let _ = &app;
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || crate::features::health(&data_dir, &output, needed_bytes))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn read_audit(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || crate::features::read_audit(&data_dir))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn export_library_html(
    state: State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    let data_dir = state.data_dir.clone();
    let target = std::path::PathBuf::from(path);
    tokio::task::spawn_blocking(move || crate::features::export_library_html(&data_dir, &target))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn create_backup(
    state: State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    let data_dir = state.data_dir.clone();
    let target = std::path::PathBuf::from(&path);
    let audit_path = path.clone();
    tokio::task::spawn_blocking(move || {
        let result = crate::features::create_backup(&data_dir, &target);
        if result.is_ok() {
            crate::features::audit(&data_dir, "backup", &audit_path);
        }
        result
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn restore_backup(
    state: State<'_, AppState>,
    path: String,
) -> Result<usize, String> {
    let _write = state.settings_write.lock().await;
    let data_dir = state.data_dir.clone();
    let source = std::path::PathBuf::from(path.clone());
    let (count, restored) = tokio::task::spawn_blocking(move || -> Result<(usize, AppSettings), String> {
        let _guard = crate::history::lock();
        let count = crate::features::restore_backup(&data_dir, &source)?;
        drop(_guard);
        crate::features::audit(&data_dir, "restore", &count.to_string());
        Ok((count, crate::settings::load(&data_dir)))
    })
    .await
    .map_err(|e| e.to_string())??;
    // A backup is a local file, but it can still carry engine paths that
    // point anywhere. Never adopt them: a restored setting could make Getta
    // run an arbitrary executable. The user picks custom paths again in
    // Settings.
    let mut restored = restored;
    restored.ytdlp_path = None;
    restored.ffmpeg_path = None;
    if !std::path::Path::new(restored.output_dir.trim()).is_dir() {
        restored.output_dir = dirs::download_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".to_string());
    }
    if let Err(e) = crate::settings::save(&state.data_dir, &restored) {
        tracing::warn!("could not persist sanitised restored settings: {e}");
    }
    if let Ok(mut current) = state.settings.lock() {
        *current = restored;
    }
    Ok(count)
}

#[tauri::command]
pub async fn list_profiles(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || crate::features::list_profiles(&data_dir))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_profile(
    state: State<'_, AppState>,
    name: String,
) -> Result<(), String> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| "settings locked".to_string())?
        .clone();
    crate::features::save_profile(&state.data_dir, &name, &settings)
}

#[tauri::command]
pub async fn load_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<AppSettings, String> {
    let _write = state.settings_write.lock().await;
    let mut loaded = crate::features::load_profile(&state.data_dir, &name)?;
    loaded.active_profile = name.clone();
    crate::settings::save(&state.data_dir, &loaded).map_err(|e| e.to_string())?;
    {
        let mut current = state
            .settings
            .lock()
            .map_err(|_| "settings locked".to_string())?;
        *current = loaded.clone();
    }
    crate::tray::rebuild(&app, &loaded.language);
    Ok(loaded)
}

#[tauri::command]
pub async fn import_link_file(
    app: AppHandle,
    path: String,
) -> Result<usize, String> {
    let links = crate::batch::extract_links(std::path::Path::new(&path))?;
    let added = crate::batch::enqueue_links(&app, links);
    if let Some(state) = app.try_state::<AppState>() {
        crate::features::audit(&state.data_dir, "batch_import", &added.to_string());
    }
    Ok(added)
}

#[tauri::command]
pub async fn batch_queue_update(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<u64>,
    priority: Option<i32>,
    group: Option<String>,
) -> Result<usize, String> {
    Ok(state.queue.batch_update(&app, &ids, priority, group))
}

#[tauri::command]
pub async fn settings_get(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.settings.lock().map_err(|_| "settings locked".to_string())?.clone())
}

#[tauri::command]
pub async fn settings_update(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: serde_json::Value,
) -> Result<AppSettings, String> {
    // One writer at a time across the whole read-merge-save cycle. The disk
    // write happens without the settings mutex, so progress updates never
    // wait on an fsync.
    let _write = state.settings_write.lock().await;
    let merged: AppSettings = {
        let settings = state.settings.lock().map_err(|_| "settings locked".to_string())?;
        // Merge over a JSON value of the current settings so old clients and
        // future fields degrade gracefully.
        let mut current = serde_json::to_value(&*settings).map_err(|e| e.to_string())?;
        if let (Some(target), Some(source)) = (current.as_object_mut(), patch.as_object()) {
            for (key, value) in source {
                target.insert(key.clone(), value.clone());
            }
        }
        serde_json::from_value(current).map_err(|e| e.to_string())?
    };
    let save_dir = state.data_dir.clone();
    let to_save = merged.clone();
    tokio::task::spawn_blocking(move || crate::settings::save(&save_dir, &to_save))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    {
        let mut settings = state.settings.lock().map_err(|_| "settings locked".to_string())?;
        *settings = merged.clone();
    }
    // Keep the OS autostart entry in step with the persisted setting.
    if patch.get("autostart").is_some() {
        use tauri_plugin_autostart::ManagerExt;
        if merged.autostart {
            let _ = app.autolaunch().enable();
        } else {
            let _ = app.autolaunch().disable();
        }
    }
    crate::tray::rebuild(&app, &merged.language);
    // Apply local API changes immediately: the toggle and the token must not
    // wait for a restart.
    if patch.get("api_enabled").is_some() || patch.get("api_token").is_some() {
        if merged.api_enabled {
            let mut token = merged.api_token.clone();
            if token.trim().is_empty() {
                token = uuid::Uuid::new_v4().to_string();
                if let Ok(mut current) = state.settings.lock() {
                    current.api_token = token.clone();
                    let snapshot = current.clone();
                    let data_dir = state.data_dir.clone();
                    let _ = crate::settings::save(&data_dir, &snapshot);
                }
            }
            crate::api_server::start(app.clone(), token);
        } else {
            crate::api_server::stop();
        }
    }
    if let Some(state) = app.try_state::<AppState>() {
        state.queue.try_start_next(&app);
    }
    Ok(merged)
}

#[tauri::command]
pub async fn settings_reset(app: AppHandle, state: State<'_, AppState>) -> Result<AppSettings, String> {
    let _write = state.settings_write.lock().await;
    let fresh = crate::settings::reset(&state.data_dir).map_err(|e| e.to_string())?;
    {
        let mut settings = state.settings.lock().map_err(|_| "settings locked".to_string())?;
        *settings = fresh.clone();
    }
    use tauri_plugin_autostart::ManagerExt;
    if fresh.autostart {
        let _ = app.autolaunch().enable();
    } else {
        let _ = app.autolaunch().disable();
    }
    crate::tray::rebuild(&app, &fresh.language);
    state.queue.try_start_next(&app);
    Ok(fresh)
}

fn dependency_info(
    name: &str,
    found: Option<std::path::PathBuf>,
    managed: std::path::PathBuf,
    override_path: Option<&str>,
) -> DependencyInfo {
    match found {
        Some(path) => {
            let version = if name == "yt-dlp" {
                ytdlp::version_of(&path, &["--version"])
            } else {
                ytdlp::version_of(&path, &["-version"])
            };
            let is_custom = override_path.map(str::trim).filter(|s| !s.is_empty()).is_some();
            let source = if is_custom {
                "custom"
            } else if path == managed {
                "managed"
            } else {
                "system"
            };
            DependencyInfo {
                name: name.to_string(),
                found: true,
                version,
                source: Some(source.to_string()),
                path: Some(path.to_string_lossy().into_owned()),
            }
        }
        None => DependencyInfo {
            name: name.to_string(),
            found: false,
            version: None,
            source: None,
            path: None,
        },
    }
}

#[tauri::command]
pub async fn engine_status(state: State<'_, AppState>) -> Result<EngineStatus, String> {
    let settings = state.settings.lock().map_err(|_| "settings locked".to_string())?.clone();
    let ytdlp_found = ytdlp::locate_ytdlp(settings.ytdlp_path.as_deref(), &state.data_dir);
    let ffmpeg_found = ytdlp::locate_ffmpeg(settings.ffmpeg_path.as_deref(), &state.data_dir);
    Ok(EngineStatus {
        ytdlp: dependency_info(
            "yt-dlp",
            ytdlp_found,
            ytdlp::managed_binary(&state.data_dir),
            settings.ytdlp_path.as_deref(),
        ),
        ffmpeg: dependency_info(
            "ffmpeg",
            ffmpeg_found,
            ytdlp::managed_ffmpeg(&state.data_dir),
            settings.ffmpeg_path.as_deref(),
        ),
    })
}

#[tauri::command]
pub async fn engine_install(state: State<'_, AppState>, name: String) -> Result<(), String> {
    match name.as_str() {
        "ytdlp" => {
            ytdlp::install_ytdlp(&state.data_dir).await.map_err(|e| e.to_string())?;
            Ok(())
        }
        "ffmpeg" => {
            #[cfg(target_os = "linux")]
            {
                return Err("On Linux install FFmpeg from your distro, for example apt install ffmpeg.".to_string());
            }
            #[cfg(not(target_os = "linux"))]
            {
                ytdlp::install_ffmpeg(&state.data_dir).await.map_err(|e| e.to_string())?;
                Ok(())
            }
        }
        other => Err(format!("Unknown engine '{other}'.")),
    }
}

#[tauri::command]
pub async fn reveal_in_folder(path: String) -> Result<(), String> {
    let target = std::path::PathBuf::from(&path);
    if !target.exists() {
        return Err("That file no longer exists.".to_string());
    }
    if cfg!(target_os = "windows") {
        // explorer /select highlights the file; fall back to opening the parent.
        let mut explorer = Command::new("explorer");
        explorer.arg(format!("/select,{}", target.display()));
        ytdlp::hide_console_std(&mut explorer);
        let status = explorer
            .status()
            .map_err(|e| format!("Could not open the folder: {e}"))?;
        if status.success() {
            return Ok(());
        }
    }
    let parent = target.parent().map(|p| p.to_path_buf()).unwrap_or(target);
    open::that_detached(parent).map_err(|e| format!("Could not open the folder: {e}"))
}

#[tauri::command]
pub async fn open_with_default(path: String) -> Result<(), String> {
    let target = std::path::PathBuf::from(&path);
    if !target.exists() {
        return Err("That file no longer exists.".to_string());
    }
    // A download can be a program or script. Handing it to the OS opener
    // would run it, so executables are refused here and left to the file
    // manager.
    let ext = target
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    const EXECUTABLE_EXT: &[&str] = &[
        "exe", "msi", "bat", "cmd", "com", "scr", "pif", "ps1", "vbs", "vbe", "js", "jse",
        "wsf", "wsh", "jar", "lnk", "sh", "bash", "zsh", "app",
    ];
    if EXECUTABLE_EXT.contains(&ext.as_str()) {
        return Err("This is an executable file. Open it from your file manager if you trust it.".to_string());
    }
    open::that_detached(target).map_err(|e| format!("Could not open the file: {e}"))
}

#[tauri::command]
pub async fn default_output_dir() -> Result<String, String> {
    Ok(dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Downloads")))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".to_string()))
}
