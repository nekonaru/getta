//! Local FFmpeg workbench: the media tools offered on the Tools page.

use std::path::PathBuf;
use std::process::Stdio;

use tauri::{Emitter, Manager};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::ytdlp;
use crate::AppState;

#[derive(serde::Serialize, Clone)]
pub struct ToolProgressEvent {
    pub tool: String,
    pub percent: f64,
}

fn unique_output(path: std::path::PathBuf) -> std::path::PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("out").to_string();
    let ext = path.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    for n in 1..100 {
        let candidate = path.with_file_name(format!("{stem}-{n}{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    path.with_file_name(format!("{stem}-x{ext}"))
}

/// Numeric param with fallback; blanks and junk fall back to the default.
fn param_num(params: &std::collections::HashMap<String, String>, key: &str, default: f64) -> f64 {
    params.get(key).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

/// Lowercased string param with fallback.
fn param_str(params: &std::collections::HashMap<String, String>, key: &str, default: &str) -> String {
    params
        .get(key)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// Whitelisted extension param: a crafted `target` can never escape the
/// output folder or masquerade as another file type.
fn ext_in(params: &std::collections::HashMap<String, String>, key: &str, default: &str, allowed: &[&str]) -> String {
    let value = param_str(params, key, default);
    if allowed.contains(&value.as_str()) {
        value
    } else {
        default.to_string()
    }
}

fn param_file(params: &std::collections::HashMap<String, String>, key: &str, allowed_ext: &[&str], label: &str) -> Result<String, String> {
    let raw = params
        .get(key)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Choose the {label} first."))?;
    let path = std::path::PathBuf::from(&raw);
    let ext_ok = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| allowed_ext.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false);
    if !ext_ok || !path.is_file() {
        return Err(format!("That {label} file does not exist or is not supported."));
    }
    Ok(raw)
}

fn image_out_ext(params: &std::collections::HashMap<String, String>, input: &std::path::Path) -> String {
    let target = param_str(params, "target", "original");
    if ["jpg", "png", "webp"].contains(&target.as_str()) {
        return target;
    }
    input
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .map(|e| if e == "jpeg" { "jpg".to_string() } else { e })
        .filter(|e| ["jpg", "png", "webp", "bmp", "gif"].contains(&e.as_str()))
        .unwrap_or_else(|| "png".to_string())
}

fn tool_args(request: &crate::models::ToolRequest, output: &std::path::Path) -> Result<Vec<String>, String> {
    let input = request.input.clone();
    let out = output.to_string_lossy().to_string();
    let p = &request.params;
    let mut args: Vec<String> = vec!["-y".to_string()];
    match request.tool.as_str() {
        "audio_mp3" => {
            args.extend(["-i".to_string(), input, "-vn".to_string(), "-codec:a".to_string(), "libmp3lame".to_string(), "-q:a".to_string(), "2".to_string()]);
            args.push(out);
            Ok(args)
        }
        "gif" => {
            let start = param_num(p, "start", 0.0).max(0.0);
            let duration = param_num(p, "duration", 5.0).clamp(0.2, 600.0);
            let fps = param_num(p, "fps", 10.0).clamp(1.0, 50.0).round() as u32;
            let width = param_num(p, "width", 480.0).clamp(64.0, 1920.0).round() as u32;
            args.extend(["-ss".to_string(), format!("{start}"), "-t".to_string(), format!("{duration}"), "-i".to_string(), input, "-vf".to_string(), format!("fps={fps},scale={width}:-1:flags=lanczos"), "-loop".to_string(), "0".to_string()]);
            args.push(out);
            Ok(args)
        }
        "compress" => {
            let crf = param_num(p, "crf", 30.0).clamp(18.0, 45.0).round() as u32;
            args.extend(["-i".to_string(), input, "-c:v".to_string(), "libx264".to_string(), "-crf".to_string(), crf.to_string(), "-preset".to_string(), "medium".to_string(), "-c:a".to_string(), "aac".to_string(), "-b:a".to_string(), "128k".to_string()]);
            args.push(out);
            Ok(args)
        }
        "trim" => {
            let start = param_num(p, "start", 0.0).max(0.0);
            let duration = param_num(p, "duration", 10.0).clamp(0.1, 24.0 * 3600.0);
            args.extend(["-ss".to_string(), format!("{start}"), "-t".to_string(), format!("{duration}"), "-i".to_string(), input, "-c:v".to_string(), "libx264".to_string(), "-crf".to_string(), "23".to_string(), "-preset".to_string(), "fast".to_string(), "-c:a".to_string(), "aac".to_string(), "-b:a".to_string(), "128k".to_string(), "-movflags".to_string(), "+faststart".to_string()]);
            args.push(out);
            Ok(args)
        }
        "audio_convert" => {
            let format = ext_in(p, "format", "mp3", &["mp3", "flac", "ogg", "opus", "m4a", "wav"]);
            let bitrate = param_num(p, "bitrate", 192.0).clamp(32.0, 320.0).round() as u32;
            args.extend(["-i".to_string(), input, "-vn".to_string()]);
            match format.as_str() {
                "mp3" => args.extend(["-codec:a".to_string(), "libmp3lame".to_string(), "-b:a".to_string(), format!("{bitrate}k")]),
                "flac" => args.extend(["-codec:a".to_string(), "flac".to_string()]),
                "ogg" => args.extend(["-codec:a".to_string(), "libvorbis".to_string(), "-q:a".to_string(), "4".to_string()]),
                "opus" => args.extend(["-codec:a".to_string(), "libopus".to_string(), "-b:a".to_string(), format!("{bitrate}k")]),
                "m4a" => args.extend(["-codec:a".to_string(), "aac".to_string(), "-b:a".to_string(), format!("{bitrate}k")]),
                "wav" => args.extend(["-codec:a".to_string(), "pcm_s16le".to_string()]),
                _ => return Err("Unsupported audio format.".to_string()),
            }
            args.push(out);
            Ok(args)
        }
        "audio_lossless" => {
            // Matroska audio: every codec fits, copy always works.
            args.extend(["-i".to_string(), input, "-vn".to_string(), "-c:a".to_string(), "copy".to_string()]);
            args.push(out);
            Ok(args)
        }
        "audio_normalize" => {
            args.extend(["-i".to_string(), input, "-vn".to_string(), "-af".to_string(), "loudnorm=I=-16:TP=-1.5:LRA=11".to_string(), "-codec:a".to_string(), "libmp3lame".to_string(), "-q:a".to_string(), "2".to_string()]);
            args.push(out);
            Ok(args)
        }
        "audio_speed" => {
            let speed = param_num(p, "speed", 1.0).clamp(0.5, 4.0);
            let mut remaining = speed;
            let mut chain = String::new();
            while remaining > 2.0 {
                chain.push_str("atempo=2.0,");
                remaining /= 2.0;
            }
            chain.push_str(&format!("atempo={remaining}"));
            args.extend(["-i".to_string(), input, "-vn".to_string(), "-af".to_string(), chain, "-codec:a".to_string(), "libmp3lame".to_string(), "-q:a".to_string(), "2".to_string()]);
            args.push(out);
            Ok(args)
        }
        "video_convert" => {
            let target = ext_in(p, "target", "mp4", &["mp4", "mkv", "webm", "mov"]);
            let mode = param_str(p, "mode", "remux");
            if mode != "encode" && target != "webm" {
                // Stream copy: lossless, fast. WebM containers reject non-VP codecs.
                args.extend(["-i".to_string(), input, "-c".to_string(), "copy".to_string()]);
            } else if target == "webm" {
                args.extend(["-i".to_string(), input, "-c:v".to_string(), "libvpx-vp9".to_string(), "-crf".to_string(), "32".to_string(), "-b:v".to_string(), "0".to_string(), "-c:a".to_string(), "libopus".to_string(), "-b:a".to_string(), "128k".to_string()]);
            } else {
                args.extend(["-i".to_string(), input, "-c:v".to_string(), "libx264".to_string(), "-crf".to_string(), "23".to_string(), "-preset".to_string(), "fast".to_string(), "-c:a".to_string(), "aac".to_string(), "-b:a".to_string(), "128k".to_string(), "-movflags".to_string(), "+faststart".to_string()]);
            }
            args.push(out);
            Ok(args)
        }
        "video_resize" => {
            let mut height = param_num(p, "height", 720.0).clamp(144.0, 4320.0).round() as u32;
            if height % 2 == 1 {
                height += 1;
            }
            args.extend(["-i".to_string(), input, "-vf".to_string(), format!("scale=-2:{height}"), "-c:v".to_string(), "libx264".to_string(), "-crf".to_string(), "23".to_string(), "-preset".to_string(), "fast".to_string(), "-c:a".to_string(), "aac".to_string(), "-b:a".to_string(), "128k".to_string(), "-movflags".to_string(), "+faststart".to_string()]);
            args.push(out);
            Ok(args)
        }
        "video_rotate" => {
            let angle = param_num(p, "angle", 90.0) as u32;
            let vf = match angle {
                180 => "transpose=1,transpose=1",
                270 => "transpose=2",
                _ => "transpose=1",
            };
            args.extend(["-i".to_string(), input, "-vf".to_string(), vf.to_string(), "-c:v".to_string(), "libx264".to_string(), "-crf".to_string(), "23".to_string(), "-preset".to_string(), "fast".to_string(), "-c:a".to_string(), "copy".to_string()]);
            args.push(out);
            Ok(args)
        }
        "mute_video" => {
            args.extend(["-i".to_string(), input, "-c:v".to_string(), "copy".to_string(), "-an".to_string()]);
            args.push(out);
            Ok(args)
        }
        "extract_frame" => {
            let time = param_num(p, "time", 0.0).max(0.0);
            args.extend(["-ss".to_string(), format!("{time}"), "-i".to_string(), input, "-frames:v".to_string(), "1".to_string()]);
            args.push(out);
            Ok(args)
        }
        "subtitle_convert" => {
            args.extend(["-i".to_string(), input]);
            args.push(out);
            Ok(args)
        }
        "image_resize" => {
            let width = param_num(p, "width", 1280.0).clamp(16.0, 8192.0).round() as u32;
            args.extend(["-i".to_string(), input, "-vf".to_string(), format!("scale={width}:-1")]);
            args.push(out);
            Ok(args)
        }
        "image_convert" => {
            args.extend(["-i".to_string(), input]);
            args.push(out);
            Ok(args)
        }
        "waveform_png" => {
            args.extend(["-i".to_string(), input, "-filter_complex".to_string(), "aformat=channel_layouts=mono,showwavespic=s=1280x360:colors=0x4F8CFF".to_string(), "-frames:v".to_string(), "1".to_string()]);
            args.push(out);
            Ok(args)
        }
        "contact_sheet" => {
            // 20 frames spread across the duration, tiled 5 x 4.
            let fps = param_num(p, "fps", 1.0 / 3.0).max(0.01);
            args.extend(["-i".to_string(), input, "-vf".to_string(), format!("fps={fps},scale=320:-1,tile=5x4"), "-frames:v".to_string(), "1".to_string()]);
            args.push(out);
            Ok(args)
        }
        "volume_boost" => {
            let factor = param_num(p, "factor", 1.5).clamp(0.1, 10.0);
            args.extend(["-i".to_string(), input, "-vn".to_string(), "-af".to_string(), format!("volume={factor}"), "-codec:a".to_string(), "libmp3lame".to_string(), "-q:a".to_string(), "2".to_string()]);
            args.push(out);
            Ok(args)
        }
        "silence_trim" => {
            args.extend(["-i".to_string(), input, "-vn".to_string(), "-af".to_string(), "silenceremove=start_periods=1:start_threshold=-50dB:stop_periods=1:stop_threshold=-50dB".to_string(), "-codec:a".to_string(), "libmp3lame".to_string(), "-q:a".to_string(), "2".to_string()]);
            args.push(out);
            Ok(args)
        }
        "square_crop" => {
            args.extend(["-i".to_string(), input, "-vf".to_string(), "crop=ih:ih".to_string(), "-c:v".to_string(), "libx264".to_string(), "-crf".to_string(), "23".to_string(), "-preset".to_string(), "fast".to_string(), "-c:a".to_string(), "aac".to_string(), "-b:a".to_string(), "128k".to_string(), "-movflags".to_string(), "+faststart".to_string()]);
            args.push(out);
            Ok(args)
        }
        "mux" => {
            let audio = param_file(p, "audio", &["mp3", "m4a", "wav", "flac", "ogg", "opus", "aac", "mka"], "audio")?;
            args.extend(["-i".to_string(), input, "-i".to_string(), audio, "-map".to_string(), "0:v?".to_string(), "-map".to_string(), "1:a?".to_string(), "-c:v".to_string(), "copy".to_string(), "-c:a".to_string(), "aac".to_string(), "-b:a".to_string(), "192k".to_string(), "-map_metadata".to_string(), "0".to_string(), "-movflags".to_string(), "+faststart".to_string()]);
            args.push(out);
            Ok(args)
        }
        "mp3_cover" => {
            let cover = param_file(p, "cover", &["jpg", "jpeg", "png", "webp"], "cover image")?;
            args.extend(["-i".to_string(), input, "-i".to_string(), cover, "-map".to_string(), "0:a".to_string(), "-map".to_string(), "1:0".to_string(), "-c:a".to_string(), "copy".to_string(), "-c:v".to_string(), "mjpeg".to_string(), "-id3v2_version".to_string(), "3".to_string(), "-metadata:s:v".to_string(), "title=Album cover".to_string(), "-metadata:s:v".to_string(), "comment=Cover (front)".to_string()]);
            args.push(out);
            Ok(args)
        }
        other => Err(format!("Unknown tool '{other}'.")),
    }
}

fn default_output(request: &crate::models::ToolRequest) -> std::path::PathBuf {
    let input = std::path::Path::new(&request.input);
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("output").to_string();
    let parent = input.parent().unwrap_or(std::path::Path::new(".")).to_path_buf();
    let p = &request.params;
    match request.tool.as_str() {
        "audio_mp3" => parent.join(format!("{stem}.mp3")),
        "gif" => parent.join(format!("{stem}.gif")),
        "trim" => parent.join(format!("{stem}-trimmed.mp4")),
        "audio_convert" => parent.join(format!("{stem}.{}", ext_in(p, "format", "mp3", &["mp3", "flac", "ogg", "opus", "m4a", "wav"]))),
        "audio_lossless" => parent.join(format!("{stem}.mka")),
        "audio_normalize" => parent.join(format!("{stem}-normalized.mp3")),
        "audio_speed" => parent.join(format!("{stem}-speed.mp3")),
        "video_convert" => parent.join(format!("{stem}.{}", ext_in(p, "target", "mp4", &["mp4", "mkv", "webm", "mov"]))),
        "video_resize" => parent.join(format!("{stem}-{}p.mp4", param_num(p, "height", 720.0).clamp(144.0, 4320.0).round() as u32)),
        "video_rotate" => parent.join(format!("{stem}-rotated.mp4")),
        "mute_video" => parent.join(format!("{stem}-mute.mp4")),
        "extract_frame" => parent.join(format!("{stem}.{}", ext_in(p, "target", "jpg", &["jpg", "png", "webp"]))),
        "subtitle_convert" => parent.join(format!("{stem}.{}", ext_in(p, "target", "vtt", &["srt", "vtt", "ass"]))),
        "image_resize" => parent.join(format!("{stem}-resized.{}", image_out_ext(p, input))),
        "image_convert" => parent.join(format!("{stem}.{}", image_out_ext(p, input))),
        "waveform_png" => parent.join(format!("{stem}-waveform.png")),
        "contact_sheet" => parent.join(format!("{stem}-sheet.png")),
        "volume_boost" => parent.join(format!("{stem}-boosted.mp3")),
        "silence_trim" => parent.join(format!("{stem}-nosilence.mp3")),
        "square_crop" => parent.join(format!("{stem}-square.mp4")),
        "mux" => parent.join(format!("{stem}-merged.mp4")),
        "mp3_cover" => parent.join(format!("{stem}-cover.mp3")),
        _ => parent.join(format!("{stem}-compressed.mp4")),
    }
}

async fn probe_duration_secs(app_ffprobe: &std::path::Path, input: &std::path::Path) -> Option<f64> {
    let probe = app_ffprobe.to_path_buf();
    let file = input.to_path_buf();
    // A hanging ffprobe must not hold an async worker forever. The blocking
    // process call runs on the blocking pool under a hard timeout.
    let output = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        tokio::task::spawn_blocking(move || {
            let mut command = std::process::Command::new(&probe);
            command
                .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
                .arg(&file)
                .stdin(Stdio::null());
            ytdlp::hide_console_std(&mut command);
            command.output()
        }),
    )
    .await
    .ok()?
    .ok()?
    .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|d| *d > 0.0)
}

pub async fn run_tool(app: &tauri::AppHandle, mut request: crate::models::ToolRequest) -> Result<String, String> {
    let input = std::path::PathBuf::from(&request.input);
    if !input.is_file() {
        return Err("That file no longer exists.".to_string());
    }
    if !matches!(
        request.tool.as_str(),
        "audio_mp3" | "gif" | "trim" | "compress"
            | "audio_convert" | "audio_lossless" | "audio_normalize" | "audio_speed"
            | "video_convert" | "video_resize" | "video_rotate" | "mute_video"
            | "extract_frame" | "subtitle_convert" | "image_resize" | "image_convert"
            | "waveform_png" | "volume_boost" | "silence_trim" | "square_crop" | "mux" | "mp3_cover" | "contact_sheet"
    ) {
        return Err(format!("Unknown tool '{}'.", request.tool));
    }
    let settings = app
        .try_state::<AppState>()
        .and_then(|state| state.settings.lock().ok().map(|guard| guard.clone()))
        .unwrap_or_default();
    let data_dir = app
        .try_state::<AppState>()
        .map(|state| state.data_dir.clone())
        .unwrap_or_else(|| PathBuf::from("."));
    let ffmpeg = ytdlp::locate_ffmpeg(settings.ffmpeg_path.as_deref(), &data_dir)
        .ok_or_else(|| "FFmpeg is not installed yet. Install it in Settings, Engine.".to_string())?;
    let ffprobe = ytdlp::locate_ffprobe(settings.ffmpeg_path.as_deref(), &data_dir);

    let output = match &request.output {
        Some(custom) if !custom.trim().is_empty() => std::path::PathBuf::from(custom),
        _ => unique_output(default_output(&request)),
    };
    if output == input {
        return Err("The output path must differ from the input file.".to_string());
    }

    let duration = match &ffprobe {
        Some(probe) => probe_duration_secs(probe, &input).await,
        None => None,
    };

    // Contact sheet: spread 20 frames evenly across the whole file.
    if request.tool.as_str() == "contact_sheet" {
        if let Some(d) = duration {
            if d > 0.0 {
                request.params.insert("fps".to_string(), (20.0 / d).to_string());
            }
        }
    }

    let mut args = tool_args(&request, &output)?;
    // Machine-readable progress goes to stdout; we parse it line by line.
    args.insert(0, "-nostats".to_string());
    args.insert(0, "-hide_banner".to_string());
    args.push("-progress".to_string());
    args.push("pipe:1".to_string());

    let mut ffmpeg_command = tokio::process::Command::new(&ffmpeg);
    ffmpeg_command
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    ytdlp::hide_console_tokio(&mut ffmpeg_command);
    let mut child = ffmpeg_command
        .spawn()
        .map_err(|e| format!("Could not start FFmpeg: {e}"))?;

    let tool_name = request.tool.clone();
    if let Some(stdout) = child.stdout.take() {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(value) = line.trim().strip_prefix("out_time_us=") {
                if let Ok(us) = value.parse::<f64>() {
                    let percent = duration.map(|d| ((us / 1_000_000.0) / d * 100.0).clamp(0.0, 99.9));
                    if let Some(percent) = percent {
                        let _ = app.emit(
                            "tool-progress",
                            ToolProgressEvent { tool: tool_name.clone(), percent },
                        );
                    }
                }
            }
        }
    }
    // Drain stderr so the child can exit; keep the tail for the error report.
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

    let status = child.wait().await.map_err(|e| format!("FFmpeg failed: {e}"))?;
    let stderr_tail = stderr_task.await.unwrap_or_default();

    let (success, message) = if status.success() {
        (true, None)
    } else {
        let message = stderr_tail
            .iter()
            .rev()
            .find(|l| !l.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| format!("FFmpeg exited with code {}", status.code().unwrap_or(-1)));
        (false, Some(message))
    };

    let _ = app.emit(
        "tool-finished",
        crate::models::ToolFinishedEvent {
            tool: tool_name,
            success,
            output: if success {
                Some(output.to_string_lossy().into_owned())
            } else {
                None
            },
            message,
        },
    );

    if success {
        Ok(output.to_string_lossy().into_owned())
    } else {
        Err(stderr_tail
            .iter()
            .rev()
            .find(|l| !l.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| "FFmpeg failed.".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn ext_in_only_allows_known_values() {
        let mut params = HashMap::new();
        params.insert("format".to_string(), "mp3".to_string());
        assert_eq!(ext_in(&params, "format", "wav", &["mp3", "wav"]), "mp3");
        params.insert("format".to_string(), "exe".to_string());
        assert_eq!(ext_in(&params, "format", "wav", &["mp3", "wav"]), "wav");
    }

    #[test]
    fn param_file_rejects_missing_and_unknown_files() {
        let mut params = HashMap::new();
        assert!(param_file(&params, "audio", &["mp3"], "audio").is_err());
        params.insert("audio".to_string(), "C:/does-not-exist.mp3".to_string());
        assert!(param_file(&params, "audio", &["mp3"], "audio").is_err());
    }
}
