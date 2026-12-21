//! yt-dlp and FFmpeg: locating, verifying and installing the engines, plus
//! parsing yt-dlp's newline-delimited output.

use std::path::{Path, PathBuf};

use reqwest::Client;

const RELEASE_BASE: &str = "https://github.com/yt-dlp/yt-dlp/releases";
const LATEST_RELEASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineError {
    /// Only constructed on Linux, where the FFmpeg installer is unsupported.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    NotFound,
    DownloadFailed,
    ChecksumMismatch,
    VerificationFailed,
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => write!(f, "engine not installed"),
            Self::DownloadFailed => write!(f, "download failed"),
            Self::ChecksumMismatch => write!(f, "checksum verification failed"),
            Self::VerificationFailed => write!(f, "downloaded binary does not run"),
        }
    }
}

pub fn managed_ffprobe(data_dir: &Path) -> PathBuf {
    data_dir.join("bin").join(if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" })
}

/// Locate ffprobe: alongside a custom FFmpeg, the managed copy, then PATH.
pub fn locate_ffprobe(ffmpeg_override: Option<&str>, data_dir: &Path) -> Option<PathBuf> {
    if let Some(custom) = ffmpeg_override {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if let Some(parent) = path.parent() {
                let sibling = parent.join(if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" });
                if sibling.is_file() {
                    return Some(sibling);
                }
            }
        }
    }
    let managed = managed_ffprobe(data_dir);
    if managed.is_file() {
        return Some(managed);
    }
    which::which("ffprobe").ok()
}

/* ---------- spawn without a console window (Windows) ---------- */

#[cfg(windows)]
pub(crate) fn hide_console_std(cmd: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
pub(crate) fn hide_console_std(_cmd: &mut std::process::Command) {}

#[cfg(windows)]
pub(crate) fn hide_console_tokio(cmd: &mut tokio::process::Command) {
    cmd.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
pub(crate) fn hide_console_tokio(_cmd: &mut tokio::process::Command) {}

fn managed_binary_name() -> &'static str {
    if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}

pub fn managed_binary(data_dir: &Path) -> PathBuf {
    data_dir.join("bin").join(managed_binary_name())
}

/// A sibling path for an in-progress install. It keeps the target's
/// extension on purpose: Windows only executes files that end in `.exe`, so
/// a staging name without it fails the `-version`/`--version` check.
fn staging_path(target: &Path, tag: &str) -> PathBuf {
    let stem = target
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("engine");
    let name = match target.extension().and_then(|e| e.to_str()) {
        Some(ext) if !ext.is_empty() => format!("{stem}-{tag}.{ext}"),
        _ => format!("{stem}-{tag}"),
    };
    target.with_file_name(name)
}

/// Locate a usable yt-dlp: custom override, then the managed copy, then PATH.
pub fn locate_ytdlp(override_path: Option<&str>, data_dir: &Path) -> Option<PathBuf> {
    if let Some(custom) = override_path {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    let managed = managed_binary(data_dir);
    if managed.is_file() {
        return Some(managed);
    }
    which::which("yt-dlp").ok()
}

fn ffmpeg_binary_name() -> &'static str {
    if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

pub fn managed_ffmpeg(data_dir: &Path) -> PathBuf {
    data_dir.join("bin").join(ffmpeg_binary_name())
}

/// Locate a usable FFmpeg: custom override, then the managed copy, then PATH.
pub fn locate_ffmpeg(override_path: Option<&str>, data_dir: &Path) -> Option<PathBuf> {
    if let Some(custom) = override_path {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    let managed = managed_ffmpeg(data_dir);
    if managed.is_file() {
        return Some(managed);
    }
    which::which("ffmpeg").ok()
}

fn engine_client() -> Client {
    Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .user_agent(concat!("getta/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("engine HTTP client must build")
}

fn parse_sums(sums: &str, wanted_file: &str) -> Option<String> {
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(file)) = (parts.next(), parts.next()) else {
            continue;
        };
        if file.trim_start_matches("./") == wanted_file {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

async fn fetch_bytes(url: &str) -> Result<Vec<u8>, EngineError> {
    let response = engine_client()
        .get(url)
        .send()
        .await
        .map_err(|e| {
            tracing::warn!("engine download failed for {url}: {e}");
            EngineError::DownloadFailed
        })?;
    if !response.status().is_success() {
        tracing::warn!("engine download for {url} returned {}", response.status());
        return Err(EngineError::DownloadFailed);
    }
    response
        .bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|_| EngineError::DownloadFailed)
}

/// Stream a URL to a file while hashing it, so a large engine archive never
/// has to fit in memory. Returns the byte count and SHA-256.
async fn fetch_to_file(url: &str, path: &Path) -> Result<(u64, String), EngineError> {
    use futures::StreamExt;
    use sha2::Digest;
    use tokio::io::AsyncWriteExt;

    let response = engine_client().get(url).send().await.map_err(|e| {
        tracing::warn!("engine download failed for {url}: {e}");
        EngineError::DownloadFailed
    })?;
    if !response.status().is_success() {
        tracing::warn!("engine download for {url} returned {}", response.status());
        return Err(EngineError::DownloadFailed);
    }
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|_| EngineError::DownloadFailed)?;
    let mut hasher = sha2::Sha256::new();
    let mut size = 0u64;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| EngineError::DownloadFailed)?;
        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|_| EngineError::DownloadFailed)?;
        size += chunk.len() as u64;
    }
    file.flush().await.map_err(|_| EngineError::DownloadFailed)?;
    Ok((size, hex::encode(hasher.finalize())))
}

/// Resolve "latest" once, so the sums file and the binary come from the same
/// release even when a new one is published mid-install.
async fn latest_ytdlp_tag() -> Option<String> {
    let response = engine_client().get(LATEST_RELEASE).send().await.ok()?;
    tag_from_release_url(response.url().as_str())
}

fn tag_from_release_url(url: &str) -> Option<String> {
    let tag = url.trim_end_matches('/').rsplit('/').next()?.trim();
    if tag.is_empty() || tag == "latest" {
        None
    } else {
        Some(tag.to_string())
    }
}

/// Download and verify the latest yt-dlp release into `data_dir/bin`.
/// Refuses to install when the checksum cannot be verified.
pub async fn install_ytdlp(data_dir: &Path) -> Result<PathBuf, EngineError> {
    #[cfg(target_arch = "aarch64")]
    let asset = if cfg!(windows) {
        "yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "yt-dlp_macos"
    } else {
        "yt-dlp_linux_aarch64"
    };
    #[cfg(not(target_arch = "aarch64"))]
    let asset = if cfg!(windows) {
        "yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "yt-dlp_macos"
    } else {
        "yt-dlp_linux"
    };

    let base = match latest_ytdlp_tag().await {
        Some(tag) => format!("{RELEASE_BASE}/download/{tag}"),
        None => format!("{RELEASE_BASE}/latest/download"),
    };
    let sums = String::from_utf8(fetch_bytes(&format!("{base}/SHA2-256SUMS")).await?)
        .map_err(|_| EngineError::VerificationFailed)?;
    let expected = parse_sums(&sums, asset).ok_or(EngineError::ChecksumMismatch)?;

    let target = managed_binary(data_dir);
    std::fs::create_dir_all(target.parent().expect("bin dir")).map_err(|_| EngineError::DownloadFailed)?;
    // Download straight to a sibling temp file while hashing, then verify
    // before the binary is made executable or run.
    static TMP_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let suffix = TMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = staging_path(&target, &format!("tmp-{}-{nanos}-{suffix}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let (_size, actual) = fetch_to_file(&format!("{base}/{asset}"), &tmp).await?;
    if !actual.eq_ignore_ascii_case(&expected) {
        tracing::warn!("checksum mismatch for {asset}: expected {expected}, got {actual}");
        let _ = std::fs::remove_file(&tmp);
        return Err(EngineError::ChecksumMismatch);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&tmp).map_err(|_| EngineError::DownloadFailed)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&tmp, perms).map_err(|_| EngineError::DownloadFailed)?;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("xattr")
            .args(["-d", "com.apple.quarantine"])
            .arg(&tmp)
            .output();
    }

    // Refuse an unusable binary: it must print a version.
    let mut verify = std::process::Command::new(&tmp);
    verify.arg("--version");
    hide_console_std(&mut verify);
    let output = verify
        .output()
        .map_err(|_| EngineError::VerificationFailed)?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim().is_empty() {
        let _ = std::fs::remove_file(&tmp);
        return Err(EngineError::VerificationFailed);
    }
    std::fs::rename(&tmp, &target).map_err(|_| EngineError::DownloadFailed)?;

    Ok(target)
}

/// Install FFmpeg (and ffprobe) on Windows and macOS. On Linux we use the
/// distro package; the in-app installer explains how.
pub async fn install_ffmpeg(data_dir: &Path) -> Result<PathBuf, EngineError> {
    #[cfg(target_os = "linux")]
    {
        let _ = data_dir;
        return Err(EngineError::NotFound);
    }

    #[cfg(not(target_os = "linux"))]
    {
    let bin_dir = data_dir.join("bin");
    std::fs::create_dir_all(&bin_dir).map_err(|_| EngineError::DownloadFailed)?;

    #[cfg(windows)]
    let urls = vec![
        "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
    ];
    // The Windows publisher ships a checksum manifest next to every asset.
    #[cfg(windows)]
    const FFMPEG_SUMS_URL: &str =
        "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/checksums.sha256";
    // evermeet.cx publishes GPG signatures, not checksums, so the release
    // version and SHA-256 are pinned here. Update both when moving to a new
    // release.
    #[cfg(target_os = "macos")]
    let urls = vec![
        "https://evermeet.cx/ffmpeg/ffmpeg-9.1.zip",
        "https://evermeet.cx/ffmpeg/ffprobe-9.1.zip",
    ];
    #[cfg(target_os = "macos")]
    const PINNED_SHA256: [&str; 2] = [
        "9962f7b3c01af9ac89673c91df9ef998343a280ac0857c295e2d2a301820598a",
        "fe81b028c213d6387a5c6b315692b3ceddcd31eb6dae55bbcae257a862573918",
    ];

    #[cfg(windows)]
    let sums = String::from_utf8(fetch_bytes(FFMPEG_SUMS_URL).await?)
        .map_err(|_| EngineError::VerificationFailed)?;

    for (index, url) in urls.into_iter().enumerate() {
        // Stream the archive to disk: a full FFmpeg zip is large and does not
        // belong in memory.
        let zip_path = bin_dir.join(format!("ffmpeg-download-{index}.zip"));
        let _ = std::fs::remove_file(&zip_path);
        let (size, checksum) = fetch_to_file(url, &zip_path).await?;
        tracing::debug!("downloaded {url}: {size} bytes, sha256 {checksum}");
        #[cfg(windows)]
        {
            // Verify before anything is extracted or executed.
            let asset = url.rsplit('/').next().unwrap_or_default();
            let expected = parse_sums(&sums, asset).ok_or(EngineError::ChecksumMismatch)?;
            if !checksum.eq_ignore_ascii_case(&expected) {
                tracing::warn!("FFmpeg checksum mismatch: expected {expected}, got {checksum}");
                let _ = std::fs::remove_file(&zip_path);
                return Err(EngineError::ChecksumMismatch);
            }
        }
        #[cfg(target_os = "macos")]
        {
            let expected = PINNED_SHA256[index];
            if !checksum.eq_ignore_ascii_case(expected) {
                tracing::warn!("FFmpeg checksum mismatch for {url}: expected {expected}, got {checksum}");
                let _ = std::fs::remove_file(&zip_path);
                return Err(EngineError::ChecksumMismatch);
            }
        }
        // A valid FFmpeg archive is several megabytes. A tiny response is
        // treated as a bad mirror or an error page rather than executed.
        if size < 1_000_000 {
            tracing::warn!("implausibly small FFmpeg archive from {url}");
            let _ = std::fs::remove_file(&zip_path);
            continue;
        }
        let reader = std::fs::File::open(&zip_path).map_err(|_| EngineError::DownloadFailed)?;
        let mut archive = zip::ZipArchive::new(reader).map_err(|_| EngineError::DownloadFailed)?;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).map_err(|_| EngineError::DownloadFailed)?;
            let Some(name) = file.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let leaf = name
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let wanted = leaf == "ffmpeg.exe" || leaf == "ffprobe.exe"
                || leaf == "ffmpeg" || leaf == "ffprobe";
            if !wanted {
                continue;
            }
            let dest = bin_dir.join(&leaf);
            let staging = staging_path(&dest, "install");
            let mut out = std::fs::File::create(&staging).map_err(|_| EngineError::DownloadFailed)?;
            std::io::copy(&mut file, &mut out).map_err(|_| EngineError::DownloadFailed)?;
            drop(out);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&staging).map_err(|_| EngineError::DownloadFailed)?.permissions();
                perms.set_mode(0o755);
                let _ = std::fs::set_permissions(&staging, perms);
            }
            let mut check = std::process::Command::new(&staging);
            check.arg("-version");
            hide_console_std(&mut check);
            let ok = check
                .output()
                .map(|out| out.status.success())
                .unwrap_or(false);
            if !ok {
                let _ = std::fs::remove_file(&staging);
                continue;
            }
            std::fs::rename(&staging, &dest).map_err(|_| EngineError::DownloadFailed)?;
        }
        let _ = std::fs::remove_file(&zip_path);
    }

    let ffmpeg = managed_ffmpeg(data_dir);
    if !ffmpeg.is_file() {
        return Err(EngineError::VerificationFailed);
    }
    let mut ffmpeg_check = std::process::Command::new(&ffmpeg);
    ffmpeg_check.arg("-version");
    hide_console_std(&mut ffmpeg_check);
    let output = ffmpeg_check
        .output()
        .map_err(|_| EngineError::VerificationFailed)?;
    if !output.status.success() {
        return Err(EngineError::VerificationFailed);
    }
    Ok(ffmpeg)
    }
}

pub fn version_of(path: &Path, args: &[&str]) -> Option<String> {
    let mut command = std::process::Command::new(path);
    command.args(args);
    hide_console_std(&mut command);
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    let version = ytdlp_version_line(&text).or_else(|| ffmpeg_version_line(&text));
    version.map(|v| v.trim().to_string())
}

fn ytdlp_version_line(text: &str) -> Option<String> {
    let first = text.lines().next()?.trim();
    if first.chars().next()?.is_ascii_digit() {
        Some(first.to_string())
    } else {
        None
    }
}

fn ffmpeg_version_line(text: &str) -> Option<String> {
    let first = text.lines().next()?;
    first.strip_prefix("ffmpeg version ").map(|rest| {
        rest.split_whitespace().next().unwrap_or(rest).to_string()
    })
}

/* ---------- progress output parsing ---------- */

#[derive(Debug, Clone, PartialEq)]
pub enum LineEvent {
    Progress {
        percent: f64,
        downloaded_bytes: Option<u64>,
        total_bytes: Option<u64>,
        speed_bps: Option<u64>,
        eta_seconds: Option<u64>,
    },
    /// A progress line without a percent, used by streams with no total size.
    Bytes {
        downloaded_bytes: u64,
        speed_bps: Option<u64>,
        eta_seconds: Option<u64>,
    },
    Destination(String),
    PostProcess(String),
    Ignored,
}

const DOWNLOAD_RE: &str = r"^\[download\]\s+([0-9]+(?:\.[0-9]+)?)%";

const ETA_RE: &str = r"ETA\s+([0-9:]+)";

static DOWNLOAD_RE_STATIC: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
static UNIT_OF_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
static UNIT_AT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
static ETA_RE_STATIC: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
static LEADING_BYTES_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();

pub fn parse_line(line: &str) -> LineEvent {
    let line = line.trim();
    if line.is_empty() {
        return LineEvent::Ignored;
    }

    if let Some(rest) = line.strip_prefix("GettaFile:") {
        // --print after_move:GettaFile:%(filepath)s, machine readable.
        let path = rest.trim();
        return LineEvent::Destination(path.to_string());
    }
    if let Some(rest) = line.strip_prefix("[download] Destination:") {
        return LineEvent::Destination(rest.trim().to_string());
    }
    if let Some(rest) = line.strip_prefix("[ExtractAudio] Destination:") {
        return LineEvent::Destination(rest.trim().to_string());
    }
    if let Some(rest) = line.strip_prefix("[info] Writing video subtitles to") {
        // yt-dlp prints "...to: /path" on some versions, "...to /path" on others.
        let dest = rest.trim().trim_start_matches(':').trim().to_string();
        return LineEvent::Destination(dest);
    }
    if let Some(rest) = line.strip_prefix("[Merger] Merging formats into") {
        return LineEvent::PostProcess(format!("merging {}", rest.trim_matches(['"', ' '])));
    }
    if let Some(rest) = line.strip_prefix("[Merger] Merging") {
        return LineEvent::PostProcess(format!("merging {}", rest.trim()));
    }
    if line.starts_with("[EmbedSubtitle]") {
        return LineEvent::PostProcess("embedding subtitles".to_string());
    }
    if line.contains("has already been downloaded") {
        return LineEvent::PostProcess("already exists".to_string());
    }

    let leading_bytes = capture_unit(
        LEADING_BYTES_RE.get_or_init(|| {
            regex::Regex::new(r"^\[download\]\s+([0-9]+(?:\.[0-9]+)?)\s*([KMGTPE]?i?B)")
                .expect("LEADING_BYTES_RE is valid")
        }),
        line,
    );
    let percent = DOWNLOAD_RE_STATIC
        .get_or_init(|| regex::Regex::new(DOWNLOAD_RE).expect("DOWNLOAD_RE is valid"))
        .captures(line)
        .and_then(|caps| caps.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok());

    if let Some(percent) = percent {
        let total_bytes = capture_unit(UNIT_OF_RE
            .get_or_init(|| regex::Regex::new(r"of\s+(?:~\s*)?([0-9]+(?:\.[0-9]+)?)\s*([KMGTPE]?i?B)").expect("OF_RE is valid")), line);
        let speed_bps = capture_unit(UNIT_AT_RE
            .get_or_init(|| regex::Regex::new(r"at\s+([0-9]+(?:\.[0-9]+)?)\s*([KMGTPE]?i?B)/s").expect("AT_RE is valid")), line);
        let eta_seconds = capture_eta(line);
        return LineEvent::Progress {
            percent,
            downloaded_bytes: leading_bytes,
            total_bytes,
            speed_bps,
            eta_seconds,
        };
    }

    if let Some(downloaded_bytes) = leading_bytes {
        return LineEvent::Bytes {
            downloaded_bytes,
            speed_bps: capture_unit(
                UNIT_AT_RE
                    .get_or_init(|| regex::Regex::new(r"at\s+([0-9]+(?:\.[0-9]+)?)\s*([KMGTPE]?i?B)/s").expect("AT_RE is valid")),
                line,
            ),
            eta_seconds: capture_eta(line),
        };
    }

    LineEvent::Ignored
}

fn capture_unit(re: &regex::Regex, line: &str) -> Option<u64> {
    let caps = re.captures(line)?;
    let value: f64 = caps.get(1)?.as_str().parse().ok()?;
    let unit = caps.get(2)?.as_str().to_ascii_lowercase();
    let multiplier = match unit.as_str() {
        "b" => 1_f64,
        "kb" | "kib" => 1024_f64,
        "mb" | "mib" => 1024_f64 * 1024.0,
        "gb" | "gib" => 1024_f64 * 1024.0 * 1024.0,
        "tb" | "tib" => 1024_f64 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((value * multiplier) as u64)
}

fn capture_eta(line: &str) -> Option<u64> {
    let re = ETA_RE_STATIC.get_or_init(|| regex::Regex::new(ETA_RE).expect("ETA_RE is valid"));
    let value = re.captures(line)?.get(1)?.as_str();
    let parts: Vec<&str> = value.split(':').collect();
    match parts.as_slice() {
        [m, s] => Some(m.parse::<u64>().ok()? * 60 + s.parse::<u64>().ok()?),
        [h, m, s] => Some(h.parse::<u64>().ok()? * 3600 + m.parse::<u64>().ok()? * 60 + s.parse::<u64>().ok()?),
        _ => None,
    }
}

/* ---------- error classification ---------- */

pub fn classify_error(message: &str) -> (&'static str, bool) {
    let lower = message.to_ascii_lowercase();
    // Anchor on phrases: a URL containing "/404/" or a warning containing
    // "login" must not change the retry decision.
    let retryable_rate = |m: &str| {
        m.contains("too many requests")
            || m.contains("rate limit")
            || m.contains("rate-limited")
            || (m.contains("429") && (m.contains("http") || m.contains("error")))
    };
    let auth = |m: &str| {
        m.contains("sign in")
            || m.contains("login required")
            || m.contains("authentication required")
            || m.contains("403 forbidden")
            || m.contains("401 unauthorized")
    };
    let not_found = |m: &str| {
        m.contains("http error 404")
            || m.contains("not found")
            || m.contains("does not exist")
            || (m.contains("video unavailable") && m.contains("404"))
    };
    let restricted = |m: &str| {
        m.contains("copyright")
            || m.contains("private video")
            || m.contains("this video is private")
            || m.contains("geo restricted")
            || m.contains("blocked")
    };

    if retryable_rate(&lower) {
        ("rate_limited", true)
    } else if auth(&lower) {
        ("auth_required", false)
    } else if lower.contains("dpapi") {
        // Chrome 127+ app-bound encryption: cookie decryption always fails on Windows.
        ("auth_required", false)
    } else if not_found(&lower) {
        ("not_found", false)
    } else if restricted(&lower) {
        ("restricted", false)
    } else if lower.contains("ffmpeg") || lower.contains("postprocess") || lower.contains("merger") {
        ("postprocess_failed", false)
    } else {
        ("unknown", true)
    }
}

/// Trivial unit test hook: exposed for tests only.
#[cfg(test)]
#[doc(hidden)]
pub fn parse_sums_for_test(sums: &str, file: &str) -> Option<String> {
    parse_sums(sums, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staging_path_keeps_the_executable_extension() {
        let target = PathBuf::from("bin").join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
        let staging = staging_path(&target, "tmp-1");
        if cfg!(windows) {
            assert_eq!(staging.extension().and_then(|e| e.to_str()), Some("exe"));
        }
        assert_eq!(staging.parent(), target.parent());
        assert_ne!(staging, target);
    }

    #[test]
    fn parse_line_extracts_percent_and_totals() {
        let line = "[download]  45.6% of ~104.23MiB at 2.5MiB/s ETA 00:26";
        match parse_line(line) {
            LineEvent::Progress { percent, total_bytes, speed_bps, eta_seconds, .. } => {
                assert!((percent - 45.6).abs() < f64::EPSILON);
                assert_eq!(total_bytes, Some((104.23 * 1024.0 * 1024.0) as u64));
                assert_eq!(speed_bps, Some((2.5 * 1024.0 * 1024.0) as u64));
                assert_eq!(eta_seconds, Some(26));
            }
            other => panic!("expected progress, got {other:?}"),
        }
    }

    #[test]
    fn parse_line_reads_bytes_without_total() {
        match parse_line("[download] 12.30MiB at 2.5MiB/s ETA 00:12") {
            LineEvent::Bytes { downloaded_bytes, .. } => {
                assert_eq!(downloaded_bytes, (12.30 * 1024.0 * 1024.0) as u64);
            }
            other => panic!("expected progress, got {other:?}"),
        }
    }

    #[test]
    fn classify_error_ignores_numbers_in_urls() {
        assert_eq!(
            classify_error("ERROR: unable to download https://cdn.example.com/404/video.mp4"),
            ("unknown", true)
        );
    }

    #[test]
    fn parse_line_reads_forceprint_destination() {
        match parse_line("GettaFile:/tmp/video [abc123].mp4") {
            LineEvent::Destination(path) => assert_eq!(path, "/tmp/video [abc123].mp4"),
            other => panic!("expected destination, got {other:?}"),
        }
    }

    #[test]
    fn parse_line_reads_destination() {
        match parse_line("[download] Destination: /tmp/video [abc123].mp4") {
            LineEvent::Destination(path) => assert!(path.ends_with("abc123].mp4")),
            other => panic!("expected destination, got {other:?}"),
        }
    }

    #[test]
    fn parse_line_flags_merge_step() {
        match parse_line("[Merger] Merging formats into \"/tmp/merged.mkv\"") {
            LineEvent::PostProcess(phase) => assert!(phase.starts_with("merging")),
            other => panic!("expected post-process, got {other:?}"),
        }
    }

    #[test]
    fn classify_error_maps_categories() {
        assert_eq!(classify_error("HTTP Error 429: Too Many Requests"), ("rate_limited", true));
        assert_eq!(classify_error("Sign in to confirm you are not a bot"), ("auth_required", false));
        assert_eq!(classify_error("Video unavailable 404"), ("not_found", false));
        assert_eq!(classify_error("This video is private"), ("restricted", false));
        assert_eq!(classify_error("ffmpeg postprocessing failed"), ("postprocess_failed", false));
        assert_eq!(classify_error("some odd network blip"), ("unknown", true));
    }

    #[test]
    fn release_tag_parses_tag_url() {
        assert_eq!(
            tag_from_release_url("https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.01"),
            Some("2026.12.01".to_string())
        );
        assert_eq!(
            tag_from_release_url("https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.01/"),
            Some("2026.12.01".to_string())
        );
        assert_eq!(
            tag_from_release_url("https://github.com/yt-dlp/yt-dlp/releases/latest"),
            None
        );
    }

    #[test]
    fn sums_parser_finds_exact_asset() {
        let sums = "abc123  yt-dlp\ndef456  yt-dlp.exe\n";
        assert_eq!(parse_sums_for_test(sums, "yt-dlp.exe"), Some("def456".to_string()));
        assert_eq!(parse_sums_for_test(sums, "yt-dlp"), Some("abc123".to_string()));
        assert_eq!(parse_sums_for_test(sums, "missing"), None);
    }

    #[test]
    fn eta_and_units() {
        assert_eq!(capture_eta("x ETA 01:02:03 y"), Some(3723));
        assert_eq!(capture_eta("x ETA 07:30 y"), Some(450));
        let re = regex::Regex::new(r"of\s+(?:~\s*)?([0-9]+(?:\.[0-9]+)?)\s*([KMGTPE]?i?B)").unwrap();
        assert_eq!(
            capture_unit(&re, "of 1.5GiB"),
            Some((1.5 * 1024.0 * 1024.0 * 1024.0) as u64)
        );
    }
}
