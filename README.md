<div align="center">
  <img src="assets/logo/getta-app-icon.svg" alt="Getta" width="120" />
  <h1>Getta: Every link, delivered.</h1>
  <p><b>Paste a link. Getta saves the video, audio, image or file straight to your folder.<br/>Free, open source, no account, no terminal.</b></p>
  <a href="https://github.com/nekonaru/getta/releases/latest"><img src="https://img.shields.io/github/v/release/nekonaru/getta?style=flat-square&color=00C896" alt="Latest release" /></a>
  <a href="https://github.com/nekonaru/getta/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/nekonaru/getta/ci.yml?branch=main&style=flat-square&label=CI&color=00C896" alt="CI status" /></a>
  <img src="https://img.shields.io/badge/Tauri%202%20%7C%20Rust%20%7C%20Svelte%205-00C896?style=flat-square" alt="Stack: Tauri 2, Rust, Svelte 5" />
  <img src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-desktop-00C896?style=flat-square" alt="Platforms" />
  <a href="https://github.com/nekonaru/getta/blob/main/LICENSE"><img src="https://img.shields.io/github/license/nekonaru/getta?style=flat-square" alt="License: MIT" /></a>
</div>

<br />

**English** | [Bahasa Indonesia](README.id.md)

> [!NOTE]
> Core downloads work today. Native extractors, torrents, courses and Telegram are on the roadmap below, not in this build.

---

## Table of Contents

- [About](#about)
- [Features](#features)
- [Requirements](#requirements)
- [Installation](#installation)
- [Usage](#usage)
- [Configuration](#configuration)
- [Project Structure](#project-structure)
- [Development](#development)
- [Testing](#testing)
- [Security](#security)
- [Continuous Integration](#continuous-integration)
- [Roadmap](#roadmap)
- [FAQ](#faq)
- [Support](#support)
- [Author](#author)
- [License](#license)

---

## About

Getta is a free, open source app for fetching media and files from across the web. You paste a link, Getta shows you what it found, and the file lands in your folder. Downloads run locally through [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [FFmpeg](https://ffmpeg.org/), plus a built-in downloader for plain files. No account, no telemetry about what you fetch, no terminal.

Getta is an original implementation under the MIT license.

---

## Features

### Fetch anything

| Feature | Description |
|---------|-------------|
| **Getup** | One input for links, multiple pasted links, direct file URLs and plain YouTube search |
| **Drop a link** | Drag a URL from your browser onto Getta to fetch it anywhere in the app |
| **Platform detection** | Recognizes YouTube, Instagram, TikTok, X, Reddit, Twitch, Vimeo, Bilibili, SoundCloud and more, plus generic web pages and direct files |
| **Media preview** | Title, author, duration, thumbnail and an on-demand quality list before you download |
| **Playlist picker** | Playlists analyze with a checkbox list; download everything or only the entries you want |
| **Modes** | Video + audio, audio only (m4a), video only, or subtitles only |
| **Batch pastes** | Many links at once: Getta queues them all |
| **Channel following** | Follow any public channel; Getta spots new uploads and queues them. Optional background auto-download |
| **RSS feeds** | Queue new feed entries automatically with a local seen list |
| **Clipboard monitor** | Optional automatic enqueue when a new link appears on the clipboard |
| **Download rules** | Route links to folders by pattern, first match wins |
| **Site profiles** | Per-link rules also override quality and mode, for example audio only from one site |
| **Native direct download** | Plain http(s) files stream with resume and per-item speed caps, no yt-dlp needed |
| **Priority and quiet hours** | Higher priority items start first; new starts can pause during quiet hours |
| **Presets** | Save quality, mode, folder and speed as a reusable configuration |
| **Checksum** | Optional SHA-256 verification before a download is marked complete |
| **Scheduled downloads** | Pick a start time on Home; the item waits in the queue and can be released early |
| **Import links from a file** | Read a UTF-8 text, JSON, or HTML file and queue up to 500 unique links at once |
| **Filename template** | yt-dlp field template with live defaults, e.g. `%(title).200s [%(id)s].%(ext)s` |

### A queue that behaves

| Feature | Description |
|---------|-------------|
| **Pause and resume** | Process-level pause on Windows and Linux/macOS; downloads pick up where they stopped |
| **Search** | Filter transit, queued, delivered and failed by title, link or site |
| **Queue stats** | Active, queued, done, failed and transferred bytes above the list |
| **Copy source URL** | Copy a queued link directly from its row |
| **Retry with backoff** | Automatic retry for rate limits and transient errors with exponential backoff |
| **Concurrency** | Configurable simultaneous downloads, connections per download and retry count |
| **Speed limit** | Cap the download rate globally (MB/s), changeable from the Queue screen |
| **Live progress** | Speed sparkline, ETA countdown, transfer phases and an aggregate strip over the queue |
| **Download archive** | Optional ID archive skips links already saved, including playlist entries |
| **Retry all failed** | Requeue every failed item in one click |
| **History** | Finished downloads with size, actions to re-download, reveal, export to CSV/JSON or delete |
| **Queue portability** | Export the manifest to JSON and import it back, up to 500 links per file |

### Your files, one place

| Feature | Description |
|---------|-------------|
| **Library** | Grid of your completed downloads; play media inline (0.5x-3x speed), sort by date/name/size, bulk select and remove, filter by type, copy the source URL, find and delete duplicate files |
| **Library metadata** | Tags, ratings, notes, favorites, watch later, batch rename and storage analytics |
| **Backup and audit** | One ZIP backup of local data, an audit log, health check and offline HTML export |
| **Tools** | Local workbench: 23 tools for audio, video, images and subtitles, powered by FFmpeg |
| **Command palette** | Ctrl/Cmd+K fuzzy launcher: jump anywhere or run actions like pause all and resume all |
| **Global hotkey** | Ctrl/Cmd+Shift+D fetches from the clipboard from anywhere |
| **Tray download** | Right-click the tray icon to download from the clipboard without opening the window |
| **Deep links** | `getta://<url>` opens Getta and queues the link |
| **CLI and local API** | Queue links from a second instance or an authenticated loopback server |
| **Onboarding** | First-run wizard: language, theme, engine install, download folder |

### Made to be used

| Feature | Description |
|---------|-------------|
| **Bilingual UI** | English and Bahasa Indonesia everywhere |
| **Light, dark and system themes** | Follows the OS, switchable in Settings |
| **Editorial design** | Warm bone-paper canvas, cobalt accent, manifest-style queue list, numbered sidebar |
| **System tray** | Left click toggles the window; right click shows Show / Quit in your language |
| **Autostart** | Optional start with the system in Settings |
| **Close to tray** | Optional: close hides to tray instead of quitting; bring it back via the tray icon |
| **Interrupted recovery** | Crash or kill mid-download? Launch offers to resume from the `.part` files |
| **Safe mode** | Automation disables itself after repeated failures until reset |
| **Undo and disk guard** | Undo library removals and pause new downloads when disk space is low |
| **Manual queue order** | Move queued items up and down with buttons or by dragging a grip; the scheduler spawns them in your order |
| **Bulk queue edits** | Apply priority and group to several selected rows in one action |
| **No account, no telemetry** | Getta does not collect anything about what you download |
| **Self-updating engine** | Optional managed install of yt-dlp and FFmpeg; yt-dlp is SHA-256 verified before use |
| **Auto-update** | Check from About; Getta downloads and installs the signed release and relaunches. AppImage only on Linux |
| **Cookie buckets** | Reusable per-site cookies.txt files with local integrity checks, rename and trash bin |
| **Chapter markers** | Jump through chapters in the inline library player |
| **Duplicate detector** | SHA-256 duplicate scan in the library; keeps the first copy |
| **Engine self-check** | Getta verifies yt-dlp at launch and warns you when it does not run; FFmpeg status is shown in Settings |

---

## Requirements

### To use Getta

| Dependency | Minimum Version | Notes |
|------------|-----------------|-------|
| **Windows** | 10 (x64) | WebView2 runtime, preinstalled on Windows 11 |
| **macOS** | 12 (Monterey) | Apple Silicon and Intel |
| **Linux** | Ubuntu 22.04+ / Fedora 37+ | WebKitGTK 4.1 (`libwebkit2gtk-4.1-0`) |

> [!TIP]
> No build tools required for the installers. Linux users with an older distro can try the AppImage instead of the deb or rpm.

### To build from source

| Dependency | Minimum Version | Notes |
|------------|-----------------|-------|
| **Node.js** | 22 LTS or newer | npm included |
| **Rust** | stable (via rustup) | MSVC on Windows, system toolchain on macOS/Linux |
| **Linux headers** | Ubuntu 22.04+ | `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev` |

### Never used a terminal? Start here

<details><summary><b>Open a terminal on your system</b></summary>

1. **Windows.** Press `Win + R`, type `cmd`, press Enter. Or search "Terminal" in the Start menu.
2. **macOS.** Press `Cmd + Space`, type "Terminal", press Enter.
3. **Linux.** Press `Ctrl + Alt + T`, or find "Terminal" in your apps.

</details>

---

## Installation

### Option A: Download (easiest)

1. Go to the [Releases page](https://github.com/nekonaru/getta/releases/latest).
2. Download the file for your system:
   - **Windows.** `Getta_x.y.z_x64-setup.exe` (installer) or the `.msi` for IT deployments.
   - **macOS.** `Getta_x.y.z_aarch64.dmg` (Apple Silicon) or `Getta_x.y.z_x64.dmg` (Intel).
   - **Linux.** `.deb` (Debian/Ubuntu), `.rpm` (Fedora/openSUSE) or `.AppImage` (everything else).
3. Open the file and follow the prompts.

> [!IMPORTANT]
> Getta is not signed with a paid certificate. On Windows, SmartScreen shows a warning: click **More info**, then **Run anyway**. On macOS, if Gatekeeper says the app is damaged, run `xattr -dr com.apple.quarantine /Applications/Getta.app` once after dragging it into Applications.

### Option B: Build from source (for development / to read or change the code)

#### 1. Get the code

<details><summary><b>I have Git installed</b></summary>

```bash
git clone https://github.com/nekonaru/getta.git
cd getta
```

</details>

<details><summary><b>I don't have Git</b></summary>

1. Click **Code** on the repository page, then **Download ZIP**.
2. Extract it and open a terminal in the extracted folder.

</details>

#### 2. Install dependencies and verify

```bash
npm ci
npm run check
npm test
```

#### 3. Build or run

```bash
npx tauri dev      # run the app in development mode (compiles Rust first)
npx tauri build    # produce installers in src-tauri/target/release/bundle
```

---

## Usage

### First launch

1. Open Getta. The home screen asks for a single URL; a banner at the top tells you if the download engine is missing, with a button to install it.
2. Paste a link (try a public video). Getta reads it and shows a preview.
3. Pick a quality and a mode, then press **Download**.
4. Watch it in the Downloads tab.

> [!NOTE]
> On first run, Getta may ask where to save files. Default is your system Downloads folder; change it in Settings, Output.

### Everyday use

- **Paste many links at once.** Getta detects them and queues every one.
- **Audio only.** Switch the mode to "Audio only" before downloading.
- **Pause.** Use the pause button on an item; resume when you want. On Windows, process-level suspend keeps partial files byte-consistent.
- **Limit the rate.** Use the speed limit select on Downloads, or the setting in Settings, Transfer.
- **Login-only sites.** In Settings, Engine, set the browser Getta should read cookies from (e.g. `chrome`, `firefox`).
- **Clear the queue.** "Clear finished" removes completed and failed items from the list.

---

## Configuration

Getta stores its data in one folder:

| Platform | Location |
|----------|----------|
| Windows | `%APPDATA%\getta` |
| macOS | `~/Library/Application Support/getta` |
| Linux | `~/.local/share/getta` |

Inside it: `settings.json`, `history.json` (last 200 entries), `follows.json`, `recovery.json`, `audit.jsonl`, `profiles/`, `download-archive.txt` (optional), and `bin/` (managed yt-dlp and FFmpeg). The four JSON state files are written atomically; the audit log is appended and the optional download archive is maintained by yt-dlp. Set `GETTA_DATA_DIR` to override the location.

Settings live in **Settings** inside the app: output folder and file name template, concurrency, speed limit, engine paths, cookies and proxy.

---

## Project Structure

```
getta/
├── src/                    # SvelteKit frontend (Svelte 5)
│   ├── routes/             # Home, Queue, Follows, Library, Tools, Settings, About, Support
│   ├── lib/                # API bridge, stores, i18n (en/id), formatting
│   └── app.css             # design tokens and base styles
├── src-tauri/              # Rust backend (Tauri 2)
│   ├── src/                # queue, yt-dlp management, settings, history
│   ├── icons/              # application icons (all targets)
│   └── tauri.conf.json
├── static/                 # favicon and web manifest
├── assets/logo/            # Getta logo source files
├── README.md               # this file
└── README.id.md            # Indonesian translation
```

---

## Development

### Adding a user-facing string

1. Add the key to `src/lib/i18n/en.json` and `src/lib/i18n/id.json` in the same commit.
2. Use `t("section.key")` in components. English is the source; Indonesian mirrors it.

### Releasing

1. Bump `version` in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and `src-tauri/tauri.conf.json` in the same commit. Keep the JavaScript and Rust Tauri minor versions aligned; `npm test` guards this.
2. Update `CHANGELOG.md` and `CHANGELOG.id.md`.
3. Push a `vX.Y.Z` tag. CI builds and attaches installers to the GitHub release.

---

## Testing

```bash
npm test
```

| Check | Requirement |
|-------|-------------|
| `npm run check` | Zero errors, zero warnings (svelte-check, fail-on-warnings) |
| `npm test` | Unit tests pass (vitest) |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Rust unit tests pass (in CI; needs a C toolchain locally) |
| `npm run build` | Vite production build succeeds |

---

## Security

Getta downloads its engines from their official publishers and verifies yt-dlp's SHA-256 against the upstream sums file before installing; it refuses to install when verification fails. Settings, history, follows, and recovery are written atomically with a file sync before rename; corrupt files are kept as `.bad`, valid list records are salvaged, and corrupt settings reset to defaults. There is no telemetry and no account; the only network calls go to the sites you download from and to the engine publishers when you install or update. Queue and library thumbnails load from the source site's CDN, and a local backup ZIP contains your settings, including the proxy URL (the local API token is never included), unencrypted, so keep it somewhere private. See [`SECURITY.md`](SECURITY.md) for how to report a vulnerability.

---

## Continuous Integration

| Workflow | Purpose |
|----------|---------|
| `ci.yml` | Frontend check, tests and build; `cargo check` and `cargo test` on Linux, Windows and macOS |
| `release.yml` | On `v*` tags: builds installers for Linux, Windows and macOS and publishes them to the GitHub release |

---

## Roadmap

Planned, not shipped: native extractors for the big platforms (faster, cookie-aware), bittorrent support, course downloaders, and Telegram integration. Nothing here is promised until a release tag ships it.

---

## FAQ

<details><summary><b>Does Getta need Python?</b></summary>

No. Getta downloads and runs the official yt-dlp binary. Python is not involved.

</details>

<details><summary><b>Downloads from Instagram or X just say "Failed to decrypt with DPAPI"?</b></summary>

Chrome and Edge (version 127 and newer) block other programs from reading their cookies. Either use Firefox for the "Browser for cookies" setting, or export a `cookies.txt` file from the browser, then pick it in Settings, Engine, Cookie file.

</details>

<details><summary><b>Can Getta download DRM-protected videos?</b></summary>

No. Getta does not bypass DRM, paywalls or access controls.

</details>

<details><summary><b>Where do files go?</b></summary>

Your system Downloads folder by default, or whatever you pick in Settings. With "Sort into folders per site" on, files land in per-platform subfolders.

</details>

<details><summary><b>Why does Windows warn about the installer?</b></summary>

Getta is open source and not signed with a paid certificate. That is normal for free desktop apps. See Installation for how to proceed.

</details>

<details><summary><b>Does Getta work on phones?</b></summary>

No. Getta is a desktop app (Windows, macOS, Linux). There is no mobile build and none is planned right now.

</details>

---

## Support

Getta is free and open source, with no ads and no account. If it saves you time, you can support its development:

- [GitHub Sponsors](https://github.com/sponsors/nekonaru)
- [Saweria](https://saweria.co/nekonaruu)
- [SociaBuzz](https://sociabuzz.com/nekonaru/donate)
- [BagiBagi](https://bagibagi.co/Nekonaru)

---

## Author

<div align="center">

| |
|:-:|
| [![Nicolas Dwi Dharma](https://github.com/nekonaru.png?size=100)](https://github.com/nekonaru) |
| **[Nicolas Dwi Dharma](https://github.com/nekonaru)** |

</div>

---

## License

Distributed under the **MIT License**. See [`LICENSE`](LICENSE) for more information.


