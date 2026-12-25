# Changelog

All notable changes to Getta are documented here and in `CHANGELOG.id.md`.
Newest version on top.

## v1.4.0

A complete interface redesign with calmer motion and a native feel.

## New features

- **Field station interface.** Every screen now uses one fog, ink and mint token system in light and dark, with Fraunces headings and hairline structure.
- **Command palette in the sidebar.** Search and actions open from a visible sidebar button that shows its shortcut.

## Improvements

- **Staggered, calmer motion.** Sections rise in sequence on every screen, the active nav icon pops on arrival, and the home underline draws itself in.
- **Ambient depth.** A soft accent glow sits behind the paper background, cards lift on hover, and the narrow-window bar turns to frosted glass.
- **Chosen accent carries through.** Picking an accent colour in Settings now tints soft surfaces, rings and progress, not only buttons.
- **Native touches.** Scrollbars are thinner, controls skip the double-tap zoom delay, and press feedback is consistent across buttons.

## Bug fixes

- **Mobile bottom bar stayed hidden.** It now shows all six destinations in a six-column bar.
- **Recovery dialog was unstyled.** It borrowed classes scoped to onboarding and now has its own styles.
- **Focus rings were too faint.** The main text fields and the command palette now show a solid focus ring.
- **Library extension chip misread dotted folders.** It now parses only a trailing extension from the file name.

## v1.3.4

Correct rule matching and a smoother first-run engine setup.

## Improvements

- **Rule matching is tested.** Host-boundary matching and the quiet-hours window now have unit tests, including a window that crosses midnight.

## Bug fixes

- **Download rules matched lookalike hosts.** A pattern like `youtube` no longer applies to `notyoutube.example` or to a redirect parameter. Matching now uses host label boundaries, and a rule path is checked against the URL path only.
- **Onboarding required FFmpeg.** Only yt-dlp is required now, so Linux users without the distro FFmpeg package can finish setup. FFmpeg failures are shown as a warning instead of an error.
- **Onboarding gave no install result.** It now confirms the installed yt-dlp version or reports that the engine is still missing.

## v1.3.3

Engine install feedback on every platform, current dependencies, and a warning-free Rust build.

## Improvements

- **Current dependencies.** Svelte, SvelteKit, Tauri API and CLI, dialog plugins, fonts, Vitest, sha2, zip, regex and which are updated, and the Tauri JavaScript and Rust minor versions stay aligned.
- **Cleaner Rust build.** Dead code was removed and the crate now compiles with zero warnings.

## Bug fixes

- **Engine install and update did nothing on Windows.** The staging file lost its `.exe` extension, so the downloaded binary could not be verified and both yt-dlp update and FFmpeg install ended in failure. The staging name now keeps the extension.
- **No feedback after an engine action.** Settings now reports the installed version, says when the engine is already up to date, and warns when it is still not detected.
- **Engine section could spin forever.** A failed status load now shows an error with a Retry button instead of a permanent spinner.

## v1.3.2

Accessibility fixes for dialog focus containment and reduced-motion handling, plus remaining localization leftovers.

## Bug fixes

- **Dialog focus containment.** Onboarding and recovery dialogs now keep Tab cycling inside them, matching the palette and library dialogs.
- **Reduced-motion consistency.** The OS reduced-motion preference now stills CSS animations too, and the in-app setting now stills toast transitions.
- **Unlocalized text and dates.** The SHA-256 placeholder is translated, and older timestamps now format dates in the app language.

## v1.3.1

Accessibility and polish fixes for focus visibility, localized labels, and light-theme contrast.

## Improvements

- **Dependency hygiene.** The locked serde and pin-project-lite versions moved off yanked releases, and error toasts now share one formatting path.

## Bug fixes

- **Invisible keyboard focus.** The Home URL bar, the follow form, and the command palette search now show a focus ring when their field has keyboard focus.
- **Hardcoded English labels.** Landmark, group, dialog, and button labels that stayed English in the Indonesian UI are now localized.
- **Light-theme contrast.** Muted and semantic text on light surfaces now meets the 4.5:1 contrast threshold.

## v1.3.0

Toast polish: animated exits, complete success and warning states, screen-reader announcements, and a browsable notification history.

## New features

- **Notification history.** Settings lists the last 20 notifications from this session with their kind and relative time, and can clear them.
- **Screen-reader announcements.** Browsers that support `ariaNotify` announce errors at high priority and everything else at normal priority, with live regions as fallback.

## Improvements

- **Toast motion.** Toasts now fade out and the stack glides when one leaves, and heights are capped so long messages scroll internally.
- **Complete toast kinds.** Completed actions across the app show the success check, duplicate findings and expired cookies show warning, and history rows announce their kind to assistive technology.
- **Test coverage.** Component interaction tests, toast history tests, and locale parity plus duplicate-key guards run in CI.

## Bug fixes

- **Focus after a focused toast leaves.** Focus now moves to the next toast even while the leaving toast is still animating out.

## v1.2.7

Release-build alignment fix for the Tauri JavaScript and Rust package versions.

## Bug fixes

- **Tauri version alignment.** The JavaScript API is pinned to the 2.12 minor line that matches the Rust crate, so release builds pass version checking again.
- **Alignment guard.** Automated tests now fail if the locked JavaScript and Rust Tauri minor versions drift apart.

## v1.2.6

Current dependencies and smoother local file handling for existing features.

## Improvements

- **Current dependencies.** Svelte, SvelteKit, Tauri API, Vite plugin, Vitest, sha2, zip, and the transitive anyhow lock entry are up to date.
- **Async file boundaries.** History, follows, exports, health checks, backups, and profile listing no longer block async workers with synchronous file IO.
- **Complete queue backups.** Expected checksums, preset IDs, direct-download mode, and filename templates now survive queue export and import.

## Bug fixes

- **Queue refresh after follow checks.** Follow checks and recovery restore now refresh the visible queue instead of relying on one-time startup loading.

## v1.2.5

Existing-feature polish for smoother native downloads and a cleaner Settings screen.

## Improvements

- **Native direct downloads.** File writes now use async IO and checksum hashing runs off the async worker.
- **Smaller Rust dependency graph.** Five unused crates were removed without changing behaviour.
- **Unused settings fields.** The inert `shortcuts` setting and unused cookie-bucket domain field were removed while old settings files still load.
- **Active profile.** Settings now marks the loaded profile and disables loading it again.
- **Cookie bucket age.** Each bucket now shows the date it was added.
- **Locale guard.** Automated tests now verify locale parity, string values, empty values and placeholder parity.

## Bug fixes

- **Deep-link errors.** Deep-link and listener cleanup promises now handle rejections instead of surfacing as unhandled errors.
- **Checksum failures.** Flush failures and hashing task failures now report their actual cause instead of looking like a plain mismatch.

## v1.2.4

Feature-wiring audit: every declared command, event, setting and label is now connected. No new features.

## Bug fixes

- **Two Settings labels had no translation key.** The new smart-folder default name and preset quality label now resolve in both locales.
- **Preset filename templates were saved but never used.** Applying a preset now overrides the download filename template, and the override can be edited in Advanced options and survives queue export/import.
- **The active profile name was never recorded.** Loading a profile now stores its name, so the Settings screen can show which profile is in use.

## Verification

- All 48 IPC commands defined in Rust are registered and have a matching frontend method.
- All events emitted by the backend have a frontend listener and vice versa.
- No translation key used in code is missing from either locale.
- Local checks: zero type errors and warnings, all unit tests passing, clean build, no em or en dashes.

## v1.2.3

Third deep audit: concurrency, resource bounds and long-session stability. No new features.

## Bug fixes

- **Resume could deadlock the queue.** It read settings while holding the queue lock; the order is now settings first, queue second.
- **Settings writes blocked progress updates.** Automation and safe-mode writes now clone and release the guard before the fsync-heavy save.
- **The local API had unbounded connections.** Accepted sockets are now capped and each read has a five-second timeout.
- **Webhook deliveries could accumulate.** A bounded semaphore drops excess deliveries instead of spawning detached tasks forever.
- **Resetting safe mode could disagree with disk.** The file is saved first and memory is updated only on success.
- **Batch rename could desync paths from files.** State is written first, files are moved second, and failed moves roll the state back.
- **Backup restore could leave a partial state.** Every ZIP member is validated before any file is replaced, and backups are written to a temp file before rename.
- **Cancelled direct downloads left `.part` files behind.** The partial path is now tracked on the item and removed on cancel or delete.
- **A hanging ffprobe blocked a worker forever.** Duration probing now runs on the blocking pool under a 20-second timeout.
- **Retry storms could exceed the cap.** Counting and claiming a retry slot now happen under one lock.
- **The audit log grew without limit.** It rotates to `.old.jsonl` after 2 MB.
- **Unreadable watch-folder files were retried forever.** They are now moved aside, which also prevents repeated failures from tripping safe mode.
- **Listener registration failure latched the store forever.** A failed registration now allows a later retry.
- **A stale snapshot could overwrite a newer completion.** Refreshes ignore snapshots requested before the last queue event.
- **A failed history fetch permanently disabled retries.** The loaded flag is now set only after success, and callers force a refresh after clearing history.
- **CLI pause and resume did not update the queue and could throw unhandled errors.** They now refresh correctly and report failures.
- **Several cold-start IPC chains had no rejection handler.** They now catch and degrade instead of producing unhandled rejections.
- **Editing library metadata moved keyboard focus away.** The active entry is updated in place instead of being replaced.
- **Drag-handle and schedule-cancel IPC errors were silent.** They now route through the shared error handler.
- **Resetting safe mode from Settings had no error feedback.** Failures now show a toast.

## v1.2.2

Second deep audit: modal ownership, durable state, faster startup and lighter runtime. No new features.

## Bug fixes

- **Escape closed two dialogs at once.** On first launch, pressing Ctrl+K then Escape also skipped onboarding or discarded recovery items. A central modal stack now routes shortcuts only to the topmost dialog.
- **The command palette had no focus trap.** Tab could reach the page behind it and Enter could trigger both a palette action and a background button. Focus is now trapped and restored on close.
- **Escape during engine install skipped onboarding.** It is now ignored while installation is busy.
- **Follow interval changes were silent on failure.** They now show an error and revert the select; rapid toggles are ignored while a request is in flight.
- **Update install re-checked for updates.** The already fetched update object is reused, avoiding a second network call.
- **Health and bundle buttons could be spammed.** Each now has an in-flight guard.
- **Recovery dismissal hid backend errors.** A failed dismiss keeps the dialog open and shows the error.
- **State writes were not flushed before rename.** Settings, history and recovery now call `sync_all()` before the rename and sync the parent directory, so power loss cannot leave an empty file.
- **Corrupt state files lost salvaged records on the next launch.** Recovered values are written back to the original path.
- **Queue import of 500 links rewrote recovery 500 times.** Import now batches insertion, writes recovery once, emits once and schedules once, and reports skipped entries.
- **Diagnostics blocked an async worker.** It now runs in `spawn_blocking`.
- **Queue export dropped scheduling and priority fields.** All enqueue fields are now preserved.
- **Older settings files got wrong defaults.** Field-level defaults now use the intended values instead of type defaults, so webhooks, shortlink resolution and quiet hours keep their defaults after upgrade.
- **Download rules matched the whole URL.** They now match the parsed host, so a redirect parameter cannot apply a rule to an unrelated site.
- **FFmpeg install was unverified.** Tiny archives are rejected and each extracted binary must run `-version` before it is accepted; ffprobe failure no longer aborts a working ffmpeg.
- **yt-dlp install temp names could collide.** They now include a nanosecond and counter suffix.
- **FFmpeg absence triggered the engine-broken banner.** The banner now depends on yt-dlp only; FFmpeg is reported separately.
- **Expired cookies were reported as healthy.** A cookie file where every session is expired is now marked unhealthy.
- **The local API token changed on every restart.** A generated token is now persisted in settings.
- **CLI pause and resume could be lost before the UI mounted.** They are buffered alongside deep links.
- **Torrent URLs with query strings were classified inconsistently.** Detection now uses the parsed path.

## v1.2.1

Deep native audit and performance pass. No new features.

## Bug fixes

- **History tab always showed empty on first visit.** The history field in the download store was not reactive, so the derived list cached the initial value.
- **Reordering while filtering by group moved the wrong items.** Reorder is now disabled during group filtering because the visible index no longer matches the queue index.
- **A failed clipboard enqueue showed two toasts.** The real IPC error and a misleading invalid-link message appeared together.
- **Leaving Home during analysis left a stray IPC call.** The debounce timer is now cleared on destroy.
- **Preset switching kept stale priority or speed.** Zero values are now applied instead of being treated as unset.
- **Post-action refreshes were no-ops.** Batch edits, imports and CLI pause/resume now call a real snapshot refresh.
- **Speed charts rebuilt every sample.** Only changed item ids are appended and pruned with a set, removing an O(n²) cleanup per tick.
- **Queue rows no longer do an O(n²) index lookup.** The each loop supplies the drag index directly.
- **The media dialog did not manage focus.** Opening it moves focus inside, traps Tab and restores focus on close.
- **Identical audit lines broke the log list.** The list is keyed by index.
- **Dismissed toasts still had live timers.** Timeout ids are stored and cleared on manual dismiss.
- **Queue action failures were silent.** Pause, cancel, retry and move now report errors through a toast.
- **Disk space worked only on Windows.** macOS and Linux now query `statvfs`, and the scheduler uses a five-second cached result instead of reading history and audit files on every start.
- **Checksum verification loaded whole files into memory.** Large downloads are now hashed in 1 MiB chunks, and a mismatch records exactly one failure with no spurious retry.
- **Direct downloads ignored the proxy setting.** The configured proxy is now applied to the native downloader.
- **Direct downloads ignored checksums.** The `.part` file is hashed before rename when an expected SHA-256 is set.
- **Backup restore raced with downloads and stale settings.** Restore now takes the history lock and reloads settings into memory.
- **Follow channels were marked seen when their link was already queued.** Only genuinely inserted enqueues advance the baseline, and a channel removed during a fetch is not resurrected.
- **Watch folder files with only duplicates were reprocessed forever.** Processed files are always renamed aside.
- **Clipboard monitor reacted to arbitrary text.** It now accepts only link-like content.
- **Webhook clients had no timeout.** A shared ten-second client prevents leaked sockets.
- **The local API could truncate large request bodies.** It now reads the declared `Content-Length` with a hard cap.
- **History fetches repeated asset-scope calls.** Allowed paths are cached in app state.

## v1.2.0

Power tools: batch import, bulk queue edits and a focus mode toggle.

## New features

- **Batch link import.** Read a `.txt`, `.json` or `.html` file from Home, extract unique links and queue up to 500 at once.
- **Bulk queue edits.** Select multiple queue rows and apply a priority and group name to all of them at once.
- **Focus mode.** Hide the sidebar with one click from the sidebar footer to get a wider working area.

## v1.1.0

Reliability wave: safe mode, undo, retry storm protection, disk guard and a diagnostic bundle.

## New features

- **Safe mode.** After five automation failures, Getta disables RSS, watch folder and clipboard monitoring until you reset it. A counter shows how many failures triggered it.
- **Undo removal.** Deleting entries from the Library can now be undone from a banner before it disappears.
- **Retry storm protection.** A configurable cap limits how many items may wait for retry at the same time.
- **Disk guard.** Set a minimum free disk space in GB. New downloads pause when the threshold is crossed; zero disables it.
- **Download health score.** Items with stalled transfers or repeated errors show a health score in the queue.
- **Diagnostic bundle.** Create one ZIP with health data, the audit log and the app version, without tokens or cookies, for bug reports.

## v1.0.0

Stable milestone: local API, CLI verbs and final integrations.

## New features

- **Local API.** An optional loopback-only server on port 17842 with a generated token. It accepts `POST /add` with `{"url":"..."}` and `GET /status`, and never binds to a public interface.
- **CLI verbs.** `getta <url>` or `getta add <url>` queues a link in the running app. `getta pause` and `getta resume` control all downloads.
- **Keyboard shortcut bridge.** CLI pause and resume are delivered to the UI through events, so the running window stays authoritative.

## v0.20.0

More automation: RSS feeds, per-channel follow intervals, clipboard monitoring, settings profiles and smarter queue filters.

## New features

- **RSS feeds.** Add feed URLs in Settings. New entries are parsed and queued automatically, with a local seen list and an audit record.
- **Per-channel follow interval.** Choose 15 minutes, 1 hour, 6 hours or 1 day for each followed channel instead of one global six-hour poll.
- **Clipboard monitor.** When enabled, Getta watches the clipboard and queues a link as soon as a new one appears.
- **Settings profiles.** Save the current settings as a named profile and switch back to it later.
- **Group filter and queue stats.** Filter the queue by group and see active, queued, done, failed and transferred bytes above the list.

## v0.19.0

A major expansion: native direct downloads, queue automation, rich library metadata and local data tools.

## New features

- **Native direct downloads.** Direct http(s) file links now stream through Getta itself, with `.part` resume, per-item speed caps and a real progress bar. No yt-dlp needed for plain files.
- **Priority and quiet hours.** Give items Low to Immediate priority. The scheduler starts higher priority first and can pause new starts during configured quiet hours.
- **Download presets.** Save quality, mode, folder, template, priority and speed as a preset, then apply it from Home in one click.
- **Configurable retry policy.** Set the initial delay and multiplier instead of a fixed exponential backoff.
- **Checksum verification.** Supply an expected SHA-256 and Getta verifies the finished file before recording success.
- **Webhook notifications.** Send a JSON event to a local or self-hosted endpoint when a download finishes or fails.
- **Post-download actions.** Automatically move or copy finished files into a second folder.
- **Library metadata.** Add tags, a 1 to 5 rating, notes, favorites and watch-later flags to completed items.
- **Batch rename.** Rename selected files with a template using title, platform, id and old name, with collision-safe output.
- **Storage analytics.** See total downloaded bytes and a per-site breakdown in the Library.
- **Smart folders.** Save a library search as a named folder definition in Settings.
- **Backup and restore.** Create one ZIP with settings, history, follows and recovery, and restore it later.
- **Audit log.** A local append-only record of enqueues, renames, backups and watch-folder activity.
- **Health check.** Check free disk space and whether the output folder is writable from About.
- **Offline library export.** Export completed entries to a standalone HTML gallery.
- **Accent color and compact mode.** Pick a custom accent and switch to a denser layout.
- **Watch folder.** Drop `.txt` files with links into a folder and Getta queues them automatically.
- **Shortlink resolution.** Known shorteners are expanded before analysis and enqueue.
- **Conditional rules.** A download rule can now also set priority or apply a preset.

## v0.18.0

Scheduled downloads, link file import, and a third native audit pass.

## New features

- **Scheduled downloads.** Set a start time on Home. The item waits in the queue with a visible timestamp and can be released early from its row. The schedule survives a restart through recovery.
- **Import links from a file.** Home now reads a UTF-8 text file of links, deduplicates them, and queues up to 500 at once.

## Bug fixes

- **Forwarded deep links are no longer lost.** Links arriving before the UI mounted are buffered and replayed.
- **All second-instance links are forwarded.** Previously only the first URL argument survived.
- **Reset syncs OS autostart.** The system launch entry now follows the persisted setting instead of staying enabled after a reset.
- **In-flight follow checks no longer undo newer changes.** Toggling auto-download during a check keeps the new value.
- **Duplicate follows are detected across URL forms.** Scheme and `www` differences no longer create two polls for one channel.
- **Tray click restores a minimized window** instead of hiding it.
- **Tray labels follow the language setting.** Changing locale rebuilds the menu at runtime.
- **Import and restore counts are accurate.** Deduplicated links are no longer counted as added.
- **One bad record no longer wipes a state file.** Valid history, follow and settings records are salvaged and the original is kept as `.bad`.
- **CSV export is atomic.** A crash during export cannot leave a partial file.
- **Rapid rule edits are serialized.** Changing two rules quickly no longer discards the first edit.
- **Cookie bucket status is honest.** The success toast appears only when the setting was actually saved.
- **Hotkey deduplicates clipboard links.** Pressing Ctrl+Shift+D twice no longer queues the same URL twice.
- **Dropped links are all queued.** A URI list with several links no longer loses everything after the first.
- **Tool labels translate at runtime.** Remux, re-encode and original now follow the selected language.
- **Autostart switch reflects saved state.** A failed save no longer shows the switch as enabled.
- **Diagnostics errors are visible.** A failed refresh clears stale data instead of leaving an outdated panel.
- **Remaining English labels are translated.** Tagline, engine ready, version, identifier and license now use locale keys.
- **Adding a bucket cannot resurrect a deleted one.** Rapid bucket edits are serialized.

## v0.17.0

Per-link profiles, copyable queue links, and another native audit pass.

## New features

- **Site profiles.** A download rule can now override quality and mode for matching links, not just the folder.
- **Copy source URL.** Every queue row has a copy button, so a link can be reused without opening the library.

## Bug fixes

- **Pause all really pauses.** Pausing several items no longer frees slots and starts queued downloads mid-action.
- **Watch links no longer pull whole playlists.** A watch URL with `&list=` is treated as one video unless playlist entries were selected.
- **Duplicate enqueues are coalesced.** Double-clicking Download reuses the existing active or queued item instead of writing the same file twice.
- **Subtitle downloads reach history.** Subtitle-only jobs now record a completed entry even though they produce no media file.
- **Unknown-size transfers show bytes.** Progress lines without a total now update the transferred byte count; completed files report their real size.
- **Errors are classified correctly.** A URL or warning containing "404" or "login" no longer changes the retry decision.
- **Preview errors point at the cause.** The first `ERROR:` line wins over trailing warnings.
- **Launch stats do not inflate.** A cold start no longer counts existing completed items as new finishes.
- **Chapter lists stay with their video.** A slow probe can no longer put one file's chapters on another.
- **Cancelled folder picker is silent.** Canceling the output folder no longer reports an invalid link.
- **Localized status text.** History timestamps and Home status chips follow the selected language.
- **Duplicate badge marks extras only.** The file that will be kept is no longer badged as a duplicate.
- **Search is debounced safely.** Typing after an analysis starts no longer lets a stale result reset your selections.
- **Schemeless links accept more domains.** Host detection now works for any plausible TLD, not a fixed list.

## v0.16.0

Another native audit pass, drag-and-drop fetching, and safer state writes.

## New features

- **Drop a link anywhere.** Drag a URL from the browser onto Getta and it is fetched without opening a dialog.

## Improvements

- **Accessible toasts.** The live region is always present, errors use `alert`, and the close label is translated.
- **Dialogs take focus.** Onboarding and recovery dialogs focus themselves and close with Escape.
- **Local expiry dates.** Cookie bucket expiry uses the device locale instead of UTC.

## Bug fixes

- **Recovery restore keeps its intent.** Restoring no longer clears the fresh recovery entries created by the restored downloads.
- **State writes are serialized.** Concurrent completions, follows and recovery writes can no longer overwrite each other.
- **Failed follow enqueues stay unseen.** A rejected upload is retried on the next check instead of being lost.
- **Follows see more uploads.** The playlist scan now covers 200 entries per check.
- **Queue export keeps all options.** Format id, playlist items and output folder survive export and import.
- **Windows reveal highlights the file.** Explorer now receives `/select,<path>` as one argument.
- **CSV export resists formulas.** Cells beginning with formula characters are neutralized.
- **Tool parameters are strings.** Numeric inputs no longer fail deserialization when running a tool.
- **Tools wait for FFmpeg.** A failed engine check now shows the warning and disables Run.
- **Settings clicks are serialized.** Rapid rule and toggle clicks no longer fight over stale settings.
- **Onboarding sees the configured folder.** Step 3 reads the saved output directory.
- **Engine and diagnostics failures are visible.** Both show a retry instead of an endless spinner or a blank panel.

## v0.15.0

Deep audit fixes and two new download controls.

## New features

- **Dependencies refreshed.** Twelve audited packages and GitHub Actions moved to newer versions.
- **Download archive.** Optional ID archive skips links already downloaded, including across playlists.
- **Retry all failed.** One button requeues every failed item with fresh backoff and quality settings.

## Improvements

- **Local relative times.** Library and follow timestamps now follow the selected UI language.
- **Home stats refresh.** The file count and saved bytes update while Home stays open.
- **Palette selection resets.** Typing a new query clears the stale keyboard selection.

## Bug fixes

- **Stale process IDs are cleared.** Completed items no longer keep a PID that could kill an unrelated process on removal.
- **Resume races are closed.** A generation token stops the killed job from finalizing over its replacement.
- **Retry backoff holds.** Other queue activity can no longer bypass the wait after a rate-limit failure.
- **Playlists record every file.** All destinations are saved and deleted, not just the last one.
- **Cookies and proxy apply to previews.** Analyze and follow checks use the same login context as downloads.
- **Engine install is atomic.** A crash mid-install cannot leave a truncated yt-dlp binary.
- **Queue order survives filtering.** Drag reordering writes into the order the UI shows.
- **Home errors are visible.** A failed start keeps the error panel open instead of reverting to ready.
- **Stale analysis is ignored.** A slow earlier preview cannot overwrite a newer link.
- **The Library closes on Escape.** The dialog listens on the window instead of relying on focus.
- **Relative times are translated.** English strings no longer leak into Bahasa Indonesia.

## v0.14.1

Progress, ETA and file size show again during downloads.

## Improvements

- **Release notes follow the standard.** Install / Update is included in both languages.
- **Installer names corrected.** README examples match the actual release asset names.

## Bug fixes

- **Progress forced back on.** yt-dlp was launched with `--print`, which silently disabled its progress bar. Getta now passes `--progress`, so percent, speed, ETA and size reach the UI in real time.
- **File detection made explicit.** The final path now comes from a prefixed `--print` marker, so playlist and merged files register reliably.
- **Bytes shown without a total.** Active rows show bytes transferred even when the site does not report a total size.

## v0.14.0

Your setup, inspectable and portable.

## New features

- **Diagnostics on About.** Data folder, output folder, library counts, followed channels, pending recovery, one-click engine verification and "Open data folder".
- **Queue export and import.** Save the manifest to a JSON file and load it back on another machine. Import accepts up to 500 links per file.

## Bug fixes

- **Custom output folders now play in the library.** Downloaded files outside Downloads were silently blocked by the asset protocol scope. Known files are added to the scope when a download finishes and when the library loads.
- **Duplicate cleanup only deletes known files.** The delete command now cross-checks paths against library history.

## v0.13.0

Drag the manifest into the order you want.

## New features

- **Drag to reorder the queue.** Queued items carry a grip handle; drag to insert the item at that position. Also keyboard-accessible: Tab to the grip, then arrow keys to move it. Reordering respects queued items only.
- **Download again.** The library viewer now shows file size and date, and has a "Download again" button that re-queues the item with its original mode and quality.
- **Failed items show up red.** The queue badge turns red when any item has failed.
- **Quieter notifications.** The completion notification is only sent when the window is not focused; the in-app toast already confirms it.

## v0.12.0

Work smarter: search the queue, pick multiple items, sort the library.

## New features

- **Search the queue.** Filter in-transit, queued, delivered and failed by title, link or site.
- **Library sort.** Newest, oldest, name or size.
- **Multi-select cleanup.** Select entries in the library and remove them in bulk.
- **Delete duplicate files.** After finding duplicates, delete the extra copies from disk (the first copy is kept).
- **Check all follows at once** from the Follows page.

## Performance

- **Heavy file work off the async runtime.** The duplicate scan, cookie integrity check and ffprobe chapters now run on blocking workers, keeping the UI snappy during long jobs.
- **Serialized follow checks.** Manual "check now" and the background poll can no longer enqueue the same upload twice.

## v0.11.2

Ctrl+Shift+D reads the clipboard natively now.

## Bug fixes

- **Ctrl+Shift+D enqueues from the clipboard.** The clipboard is now read by the Rust backend, not by the frontend plugin, so the hotkey and the tray and the command palette read the same text with a clear error when the OS refuses.

## v0.11.1

Ctrl+Shift+D works now; the reduce-motion toggle actually reduces.

## Bug fixes

- **Ctrl+Shift+D enqueues from the clipboard again.** Link detection now finds a URL anywhere in the clipboard: Markdown links, quotes, trailing punctuation, invisible marks, and schemeless hosts like `youtube.com/...` or `youtu.be/...`. An unreadable clipboard and "no link found" now produce different errors.
- **Reduce motion does what it says.** The setting set an attribute no CSS read; animations are now disabled when it is on.

## v0.11.0

## Bug fixes

- **A crash no longer freezes the queue.** A poisoned mutex is now recovered instead of panicking every later operation, so one bad moment cannot stall all downloads.
- **Concurrent settings writes no longer collide** on a shared temp file; every atomic write uses a unique temp name.
- **yt-dlp progress parsing reuses compiled regexes** instead of recompiling per output line, trimming CPU during downloads.

## New features

- **Tray menu "Download from clipboard".** The tray now enqueues a link from the clipboard, same handler as the global hotkey, and brings Getta to the front.

## v0.10.2

Auto-update now works correctly on macOS.

## Bug fixes

- **macOS updater artifacts are now distinct per architecture.** Apple Silicon and Intel builds ship as separate files, and the updater manifest points at the right one for each Mac.

## v0.10.1

Release pipeline fix; no app changes.

## Bug fixes

- **Signing pipeline corrected.** The signed installers and the updater manifest (`latest.json`) are now produced and published in one pass together with the release.

## v0.10.0

Getta updates itself now.

## New features

- **Auto-update.** About shows "Check for updates"; Getta downloads and installs the signed release and relaunches. On Linux it works for the AppImage.
- **Cookie buckets.** Save and reuse cookies.txt files per site; rename them, check their integrity locally, or move them to trash with restore and permanent delete.
- **Chapter markers** in the library player: jump to chapters parsed by ffprobe.
- **Duplicate detector** in the library: SHA-256 content hashing, groups duplicates and removes all but the first copy.
- **Engine self-check** at launch: Getta verifies yt-dlp and FFmpeg run and warns you when they do not.

## Improvements

- Dependency refresh: keepawake 0.6.1, sanitize-filename 0.6.0, dirs 7.

## v0.9.0

Follow channels, download rules, fuzzy everything.

## New features

- **Channel following.** Follow any public YouTube channel; Getta detects new uploads and queues them. Optional background check every 6 hours with auto-download. The existing backlog is baselined at follow time, so it never floods your queue.
- **Download rules.** Route links to folders by pattern, e.g. "youtube.com -> D:\Media\YouTube". First match wins; an explicitly chosen folder always beats a rule.
- **Fuzzy command palette.** Subsequence matching with word-boundary bonuses instead of plain substring search.
- **Export history as JSON** next to the CSV option.
- **Contact sheet** tool: spread 20 frames across the whole file into one image.

## v0.8.0

Twenty-two tools in the workbench, subtitles-only downloads, player speed.

## New features

- **Subtitles-only mode.** Download just the subtitle track (SRT/VTT) without any media, selected from the mode picker on Home.
- **Six new tools:** waveform image, boost volume, trim silence, crop to square, merge video + audio (swap the audio track), embed album art in an MP3.
- **Playback speed** in the inline library player: 0.5x to 3x.
- **Export history to CSV** from the History tab.

## v0.7.0

The workbench grows from 4 to 16 tools, grouped by type.

## New features

- **Audio:** convert to MP3/FLAC/OGG/Opus/M4A/WAV, extract the audio stream losslessly, normalize loudness to -16 LUFS, speed up or slow down playback.
- **Video:** convert containers (remux without re-encoding, or re-encode to H.264/VP9), resize to 480p-2160p, rotate, remove the audio track, grab a frame as JPG/PNG/WebP.
- **Image:** resize to a fixed width, convert to JPG/PNG/WebP.
- **Subtitles:** convert between SRT, WebVTT and ASS.
- **Typed tool params.** Every tool takes explicit parameters; output extensions are whitelisted.

## Bug fixes

- **In transit and Queued are disjoint.** Queued items no longer appear in the In transit section.
- **Self-healing queue.** A queued or retrying item starts as soon as a concurrency slot is free; it no longer waits for an external trigger.
- **Retry countdown visible.** Queued rows show the retry/backoff phase inline.
- **Progress everywhere.** Percent, bytes moved / total, speed and ETA are shown on the active row, plus the aggregate strip over the whole queue.

## v0.6.1

New name for the home input, no functional changes.

## Improvements

- **Getup.** The home input is named Getup everywhere: UI, docs and release notes.

## v0.6.0

Type a search, trim your clips, and manage the library.

## New features

- **YouTube search in Getup.** Type a plain search instead of a link; Getta shows the top results and lets you pick which ones to fetch.
- **Video Trim.** New Tools entry: cut a clip (start + length in seconds) from any video or audio file.
- **Library cleanup.** Each library entry can copy its source URL or be removed from the library; the file stays on disk.

## v0.5.0

Interrupted downloads come back, and the queue can be re-arranged.

## New features

- **Interruption recovery.** If Getta is closed or the app dies mid-download, launch shows a dialog to resume the unfinished downloads from their `.part` files.
- **Manual queue order.** Queued items have move up and move down buttons in the manifest; the scheduler spawns them in your order.
- **Split by chapters.** Optional: downloads chapters as separate files (yt-dlp).
- **Live from start.** Optional: stream live events from the beginning (yt-dlp).

## v0.4.1

Native polish and a calmer, faster experience.

## New features

- **Close to tray.** Optional: the close button hides Getta to the system tray instead of quitting; restore it anytime from the tray icon.

## Improvements

- **Engine status chip.** The sidebar chip now shows a checking state until the engine check completes, instead of a misleading steady "engine ready".
- **Window backdrop.** The native window backdrop is the warm paper tone instead of a leftover dark green.
- **Tidier strings.** Unused placeholders removed from the locale files.

## v0.4.0

A support page with every way to back Getta, and external links that work again.

## New features

- **Support Getta.** New Support page with GitHub Sponsors, Saweria, SociaBuzz and BagiBagi. Open them from the sidebar, the Support page, or About.

## Bug fixes

- **Dead external links.** Links that open the system browser now work everywhere (About, sidebar): GitHub, releases, issues and the sponsor links.

## Improvements

- **Library thumbnails.** Cards now fade in smoothly over a shimmer placeholder instead of flashing in.

## v0.3.3

Site logins work again, progress is visibly live, and edge cases from the field are fixed.

## New features

- **Cookie file support.** Pick a `cookies.txt` export in Settings, Engine; it takes precedence over reading cookies from a browser.
- **Aggregate progress bar.** The queue screen shows a single overall progress bar above the manifest, weighted by bytes where known.

## Improvements

- **Humanized errors.** Engine failures map to actionable guidance instead of raw yt-dlp stack dumps.
- **Second-instance links.** getta:// links passed to a second launch are forwarded into the running app instead of silently ignored.

## Bug fixes

- **Chrome 127+ DPAPI failure.** Edge and Chrome cookies can no longer be read by third parties; Getta now guides the user and accepts cookies.txt as the supported route.
- **Resume respects concurrency.** Resuming a paused download queues it back within the limit instead of jumping ahead.
- **Duplicate deep-link enqueue.** Starting the app via getta:// while it was running could enqueue the same URL twice.

## v0.3.2

No more stray console windows while Getta runs.

## Bug fixes

- **Console flash.** Every engine check spawned a console process on Windows, so a terminal window flashed on startup, on every Settings or engine check, and when switching pages. All child processes now spawn without a console window.

## v0.3.1

No more console window behind the app.

## Bug fixes

- **Stray terminal on Windows.** Release builds now declare the Windows GUI subsystem, so no console window opens behind Getta and closing it can no longer end the app.

## v0.3.0

Editorial redesign and a serious feature pass.

## New features

- **Editorial redesign.** New sidebar with numbered sections, warm bone-paper palette with cobalt accent, Fraunces display type, manifest-style download list.
- **Library.** Completed downloads show up as a grid; play videos, audio and images inline, or reveal them in the file manager.
- **Command palette.** Ctrl/Cmd+K opens a fuzzy launcher: jump to any page, or run actions like pause all, resume all, clear finished, and download from clipboard.
- **Tools.** A local workbench: Video to MP3, Video to GIF, Compress video with H.264, powered by the FFmpeg you already have.
- **Playlist picker.** Playlists analyze with a checkbox list; download everything or just the entries you want, at the selected format.
- **Onboarding.** A first-run wizard sets language and theme, installs the download engine, and picks the download folder.
- **Real-time progress.** Speed sparklines, live ETA, transfer phases and an aggregate strip over the queue.
- **Global hotkey.** Ctrl/Cmd+Shift+D fetches from your clipboard from anywhere.
- **Deep links.** getta:// links open Getta and queue the URL.
- **Autostart.** Optional start with the system in Settings.

## Improvements

- Queue view is now sectioned (In transit, Queued, Delivered, Failed) with per-section counts.
- Stats line on Home: files saved and total bytes fetched.
- Fewer, calmer toasts at the bottom center.

## v0.2.0

Desktop feels like a native app. Mobile is no longer planned.

## New features

- **System tray.** Getta adds a tray icon: left click toggles the window, right click opens a menu with Show and Quit. Labels follow the configured language.

## Improvements

- **Desktop only.** The mobile plan is dropped; documentation now states Windows, macOS and Linux only.
- **Version on About.** The About screen reads the version from the package manifest, not a hardcoded string.
- **Leaner repository.** Unused Android and iOS icon sets from early generation are removed.

## v0.1.1

Fix for a blank home screen on first launch.

## Bug fixes

- **Blank window.** The app crashed on startup because the language module used Svelte 5 runes in a plain TypeScript file, which the compiler never processed. The module is now compiled as a Svelte module and the app renders normally.

## v0.1.0

First public release. Paste a link, get the file.

## New features

- **Getup.** One input handles single links, pasted batches and direct file URLs, with platform detection, a media preview, quality picker and audio/video-only modes.
- **Download engine.** Local downloads run through yt-dlp and FFmpeg. Getta can install and verify both itself on Windows and macOS; on Linux it uses your distro package.
- **Queue with resume.** A persistent queue with pause, resume, cancel, retry with backoff, live speed, ETA and per-site platform labels. Concurrency, connection count and retries are configurable.
- **History and reveal.** Finished downloads are listed, can be re-downloaded, revealed in the file manager or deleted.
- **Bilingual UI.** English and Bahasa Indonesia everywhere, plus light, dark and system themes.
- **No account, no telemetry.** Getta does not phone home. Downloads go straight from the site to your disk through the engine.
