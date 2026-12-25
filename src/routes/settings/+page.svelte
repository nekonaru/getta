<script lang="ts">
	import { onMount } from "svelte";
	import { open } from "@tauri-apps/plugin-dialog";
	import { isEnabled, enable, disable } from "@tauri-apps/plugin-autostart";
	import { api, type EngineStatus, type DownloadRule, type CookieBucket, type AppSettings } from "#lib/api";
	import { settingsStore } from "#lib/stores/settings.svelte";
	import { toastStore, type Toast } from "#lib/stores/toast.svelte";
	import { formatRelativeTime } from "#lib/format";
	import { i18n, t } from "#lib/i18n.svelte";

	type Category = "output" | "transfer" | "appearance" | "engine" | "automation" | "data";
	let category = $state<Category>("output");
	let engine = $state<EngineStatus | null>(null);
	let engineError = $state(false);
	let engineChecking = $state(false);
	let installBusy = $state<string | null>(null);
	let patching = $state(false);
	let inFlight = 0;
	let updateChain = Promise.resolve();
	let autostartEnabled = $state(false);
	let auditLines = $state<string[]>([]);
	let notificationsHeading = $state<HTMLHeadingElement | null>(null);
	let profiles = $state<string[]>([]);
	let newProfileName = $state("");

	function beginPatch() {
		inFlight += 1;
		patching = true;
	}

	function endPatch() {
		inFlight = Math.max(0, inFlight - 1);
		patching = inFlight > 0;
	}

	const settings = $derived(settingsStore.value);

	const historyKindKeys: Record<Toast["kind"], string> = {
		info: "toasts.kindInfo",
		success: "toasts.kindSuccess",
		warning: "toasts.kindWarning",
		error: "toasts.kindError",
	};

	function toastHistoryTime(unixSeconds: number): string {
		return formatRelativeTime(
			unixSeconds,
			{
				justNow: t("time.justNow"),
				minutesAgo: t("time.minutesAgo"),
				hoursAgo: t("time.hoursAgo"),
				daysAgo: t("time.daysAgo"),
			},
			i18n.locale === "id" ? "id-ID" : "en-US",
		);
	}

	function clearNotificationHistory() {
		toastStore.clearHistory();
		notificationsHeading?.focus();
		toastStore.push(t("settings.notificationsCleared"), "success");
	}

	function formatBucketDate(ts: number): string {
		if (!ts) return "";
		return new Date(ts * 1000).toLocaleDateString(
			settings?.language === "id" ? "id-ID" : "en-US",
			{ year: "numeric", month: "short", day: "numeric" }
		);
	}

	onMount(async () => {
		await refreshEngine();
		void refreshProfiles();
		try {
			autostartEnabled = await isEnabled();
		} catch {
			autostartEnabled = settingsStore.value?.autostart ?? false;
		}
	});

	async function toggleAutostart() {
		const next = !autostartEnabled;
		try {
			if (next) await enable();
			else await disable();
			await settingsStore.update({ autostart: next });
			autostartEnabled = next;
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function refreshEngine() {
		engineChecking = true;
		try {
			engine = await api.engineStatus();
			engineError = false;
		} catch {
			engine = null;
			engineError = true;
		} finally {
			engineChecking = false;
		}
	}

	async function patch(p: Partial<AppSettings>): Promise<boolean> {
		beginPatch();
		try {
			await settingsStore.update(p);
			return true;
		} catch (e) {
			toastStore.pushError(e);
			return false;
		} finally {
			endPatch();
		}
	}

	/// Serialise updates that are computed from the current settings so a
	/// rapid second click cannot overwrite the first with a stale snapshot.
	function enqueueUpdate(updater: (current: AppSettings | null) => Partial<AppSettings>): Promise<void> {
		const task = updateChain.then(async () => {
			await patch(updater(settingsStore.value));
		});
		updateChain = task.catch(() => {});
		return task;
	}

	async function pickFolder() {
		try {
			const picked = await open({ directory: true, multiple: false });
			if (typeof picked === "string" && picked) {
				await patch({ output_dir: picked });
			}
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function pickCookieFile() {
		try {
			const picked = await open({
				multiple: false,
				directory: false,
				filters: [{ name: "cookies.txt", extensions: ["txt"] }]
			});
			if (typeof picked === "string" && picked) {
				await patch({ cookie_file: picked });
			}
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	function patchRule(id: string, rulePatch: Partial<DownloadRule>) {
		void enqueueUpdate((current) => ({
			download_rules: (current?.download_rules ?? []).map((r) => (r.id === id ? { ...r, ...rulePatch } : r))
		}));
	}

	function addRule() {
		void enqueueUpdate((current) => ({
			download_rules: [
				...(current?.download_rules ?? []),
				{ id: crypto.randomUUID(), pattern: "", dir: "", quality: "", mode: "" }
			]
		}));
	}

	function removeRule(id: string) {
		void enqueueUpdate((current) => ({
			download_rules: (current?.download_rules ?? []).filter((r) => r.id !== id)
		}));
	}

	async function browseRuleDir(id: string) {
		try {
			const picked = await open({ directory: true, multiple: false });
			if (typeof picked === "string" && picked) patchRule(id, { dir: picked });
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function pickCookieBucket() {
		try {
			const picked = await open({
				multiple: false,
				directory: false,
				filters: [{ name: "cookies.txt", extensions: ["txt"] }]
			});
			if (typeof picked !== "string" || !picked) return;
			const stem = picked.split(/[\\/]/).pop()?.replace(/\.txt$/i, "") ?? "bucket";
			const name = window.prompt(t("settings.bucketNamePrompt"), stem);
			if (name === null) return;
			const bucket = {
				id: crypto.randomUUID(),
				name: name.trim() || stem,
				file: picked,
				added_at: Math.floor(Date.now() / 1000)
			};
			await enqueueUpdate((current) => ({
				cookie_buckets: [...(current?.cookie_buckets ?? []), bucket]
			}));
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function useBucket(bucket: CookieBucket) {
		const ok = await patch({ cookie_file: bucket.file });
		if (ok) toastStore.push(t("settings.cookieBucketUsed", { name: bucket.name }), "success");
	}

	async function renameBucket(bucket: CookieBucket) {
		const name = window.prompt(t("settings.renameBucketPrompt"), bucket.name);
		if (name === null) return;
		const trimmed = name.trim();
		if (!trimmed) return;
		await enqueueUpdate((current) => ({
			cookie_buckets: (current?.cookie_buckets ?? []).map((b) =>
				b.id === bucket.id ? { ...b, name: trimmed } : b
			)
		}));
	}

	async function deleteBucket(bucket: CookieBucket) {
		if (!window.confirm(t("settings.deleteBucketConfirm", { name: bucket.name }))) return;
		await enqueueUpdate((current) => ({
			cookie_buckets: (current?.cookie_buckets ?? []).filter((b) => b.id !== bucket.id),
			cookie_trash: [...(current?.cookie_trash ?? []), bucket],
			...(current?.cookie_file === bucket.file ? { cookie_file: "" } : {})
		}));
	}

	async function restoreBucket(bucket: CookieBucket) {
		await enqueueUpdate((current) => ({
			cookie_trash: (current?.cookie_trash ?? []).filter((b) => b.id !== bucket.id),
			cookie_buckets: [...(current?.cookie_buckets ?? []), bucket]
		}));
	}

	async function deleteForever(bucket: CookieBucket) {
		if (!window.confirm(t("settings.deleteForeverConfirm", { name: bucket.name }))) return;
		await enqueueUpdate((current) => ({
			cookie_trash: (current?.cookie_trash ?? []).filter((b) => b.id !== bucket.id)
		}));
	}

	async function emptyTrash() {
		if (!window.confirm(t("settings.emptyTrashConfirm"))) return;
		await patch({ cookie_trash: [] });
	}

	async function checkBucket(bucket: CookieBucket) {
		try {
			const report = await api.cookieBucketCheck(bucket.file);
			if (report.ok) {
				const parts = [t("settings.cookieCheckSummary", { total: report.total, sites: report.sites.length })];
				if (report.soonest_expiry) {
					parts.push(
						t("settings.cookieSoonestExpiry", {
							time: new Date(report.soonest_expiry * 1000).toLocaleDateString(
						settings?.language === "id" ? "id-ID" : "en-US",
					)
						})
					);
				}
				if (report.expired > 0) {
					parts.push(t("settings.cookieExpired", { count: report.expired }));
				}
				toastStore.push(parts.join(" · "), report.expired > 0 ? "warning" : "info");
			} else {
				toastStore.push(
					t("settings.cookieCheckBad", { error: report.error ?? t("settings.cookieInvalid") }),
					"error"
				);
			}
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function installEngine(name: "ytdlp" | "ffmpeg") {
		if (installBusy) return;
		installBusy = name;
		const before = name === "ytdlp" ? engine?.ytdlp.version : engine?.ffmpeg.version;
		try {
			await api.engineInstall(name);
			await refreshEngine();
			const info = name === "ytdlp" ? engine?.ytdlp : engine?.ffmpeg;
			if (!info?.found) {
				toastStore.push(t("settings.installMissing"), "error");
			} else if (before && info.version === before) {
				toastStore.push(t("settings.installLatest", { name: info.name, version: info.version ?? "?" }), "info");
			} else {
				toastStore.push(t("settings.installDone", { name: info.name, version: info.version ?? "?" }), "success");
			}
		} catch (e) {
			toastStore.pushError(e);
		} finally {
			installBusy = null;
		}
	}

	function addPreset() {
		void enqueueUpdate((current) => ({
			presets: [
				...(current?.presets ?? []),
				{
					id: crypto.randomUUID(),
					name: t("settings.newPreset"),
					quality: "best",
					mode: "auto",
					dir: "",
					template: "",
					priority: 0,
					speed_limit_mbps: 0
				}
			]
		}));
	}

	function patchPreset(id: string, patch: Partial<import("#lib/api").DownloadPreset>) {
		void enqueueUpdate((current) => ({
			presets: (current?.presets ?? []).map((p) => (p.id === id ? { ...p, ...patch } : p))
		}));
	}

	function removePreset(id: string) {
		void enqueueUpdate((current) => ({
			presets: (current?.presets ?? []).filter((p) => p.id !== id)
		}));
	}

	function addSmartFolder() {
		void enqueueUpdate((current) => ({
			smart_folders: [
				...(current?.smart_folders ?? []),
				{ id: crypto.randomUUID(), name: t("settings.newSmartFolder"), query: "", kind: "all" }
			]
		}));
	}

	function patchSmartFolder(id: string, patch: Partial<import("#lib/api").SmartFolder>) {
		void enqueueUpdate((current) => ({
			smart_folders: (current?.smart_folders ?? []).map((f) => (f.id === id ? { ...f, ...patch } : f))
		}));
	}

	async function pickBackupPath(save: boolean): Promise<string | null> {
		const { save: saveDialog, open: openDialog } = await import("@tauri-apps/plugin-dialog");
		if (save) return await saveDialog({ filters: [{ name: "Getta backup", extensions: ["zip"] }] });
		return await openDialog({ multiple: false, filters: [{ name: "Getta backup", extensions: ["zip"] }] });
	}

	async function doBackup() {
		try {
			const path = await pickBackupPath(true);
			if (!path) return;
			await api.createBackup(path);
			toastStore.push(t("settings.backupDone"), "success");
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function doRestore() {
		try {
			const path = await pickBackupPath(false);
			if (!path) return;
			if (!window.confirm(t("settings.restoreConfirm"))) return;
			const count = await api.restoreBackup(path);
			toastStore.push(t("settings.restoreDone", { count }), "success");
			await settingsStore.load();
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	function addRssFeed() {
		void enqueueUpdate((current) => ({
			rss_feeds: [
				...(current?.rss_feeds ?? []),
				{ id: crypto.randomUUID(), url: "", title: t("settings.newRss"), seen: [], last_checked_at: 0 }
			]
		}));
	}

	function patchRssFeed(id: string, patch: Partial<import("#lib/api").RssFeed>) {
		void enqueueUpdate((current) => ({
			rss_feeds: (current?.rss_feeds ?? []).map((f) => (f.id === id ? { ...f, ...patch } : f))
		}));
	}

	async function refreshProfiles() {
		try {
			profiles = await api.listProfiles();
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function doSaveProfile() {
		try {
			await api.saveProfile(newProfileName.trim());
			newProfileName = "";
			await refreshProfiles();
			toastStore.push(t("settings.profileSaved"), "success");
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function doLoadProfile(name: string) {
		try {
			await api.loadProfile(name);
			await settingsStore.load();
			toastStore.push(t("settings.profileLoaded", { name }), "success");
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function loadAudit() {
		try {
			auditLines = await api.readAudit();
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	const categories: Array<{ id: Category; label: () => string }> = [
		{ id: "output", label: () => t("settings.catOutput") },
		{ id: "transfer", label: () => t("settings.catTransfer") },
		{ id: "appearance", label: () => t("settings.catAppearance") },
		{ id: "engine", label: () => t("settings.catEngine") },
		{ id: "automation", label: () => t("settings.catAutomation") },
		{ id: "data", label: () => t("settings.catData") }
	];

	const deps = $derived(
		engine
			? ([
					["ytdlp", t("settings.ytdlp"), engine.ytdlp],
					["ffmpeg", t("settings.ffmpeg"), engine.ffmpeg]
				] as Array<["ytdlp" | "ffmpeg", string, EngineStatus["ytdlp"]]>)
			: null
	);
</script>

<div class="page">
	<div class="page-inner">
		<header class="page-head">
			<div class="page-head-text">
				<h1 class="page-title">{t("settings.title")}</h1>
			</div>
		</header>
		<div class="layout">
			<nav class="cats" aria-label={t("settings.sections")}>
				{#each categories as c (c.id)}
					<button class="cat-item" class:active={category === c.id} aria-current={category === c.id ? "page" : undefined} onclick={() => (category = c.id)}>
						{c.label()}
					</button>
				{/each}
			</nav>

			<div class="panel-col">
				{#if !settings}
					<div class="spinner" role="status"></div>
				{:else if category === "output"}
					<section class="card group">
						<h2 class="section-title">{t("settings.catOutput")}</h2>
						<div class="row">
							<div class="row-text">
								<label class="field-label" for="output-dir">{t("settings.outputDir")}</label>
								<input id="output-dir" class="input" type="text" value={settings.output_dir} onchange={(e) => patch({ output_dir: (e.currentTarget as HTMLInputElement).value })} />
							</div>
							<button class="btn" onclick={pickFolder}>{t("settings.browse")}</button>
						</div>
						<div class="row">
							<div class="row-text">
								<label class="field-label" for="filename-template">{t("settings.filenameTemplate")}</label>
								<input id="filename-template" class="input mono" type="text" value={settings.filename_template} onchange={(e) => patch({ filename_template: (e.currentTarget as HTMLInputElement).value })} />
								<p class="hint">{t("settings.filenameTemplateHint")}</p>
							</div>
						</div>
						{#each [{ id: "organize_by_platform", label: t("settings.organizeByPlatform"), value: settings.organize_by_platform }, { id: "always_ask_path", label: t("settings.alwaysAsk"), value: settings.always_ask_path }, { id: "skip_existing", label: t("settings.skipExisting"), value: settings.skip_existing }, { id: "download_archive", label: t("settings.downloadArchive"), value: settings.download_archive }] as flag (flag.id)}
							<div class="row row-switch">
								<span class="switch-label">{flag.label}</span>
								<button disabled={patching} class="switch" role="switch" aria-checked={flag.value} aria-label={flag.label} onclick={() => patch({ [flag.id]: !flag.value } as Partial<import("#lib/api").AppSettings>)}></button>
							</div>
						{/each}
					<div class="rules-block">
						<div class="rules-head">
							<span class="field-label" style="margin:0">{t("settings.downloadRules")}</span>
							<button class="btn btn-sm" onclick={addRule} disabled={patching}>{t("settings.addRule")}</button>
						</div>
						<p class="hint">{t("settings.downloadRulesHint")}</p>
						{#each settings.download_rules as rule (rule.id)}
							<div class="rule-row">
								<input class="input mono rule-pattern" type="text" placeholder="youtube.com" aria-label={t("settings.rulePattern")} value={rule.pattern} onchange={(e) => patchRule(rule.id, { pattern: (e.currentTarget as HTMLInputElement).value })} />
								<input class="input mono rule-dir" type="text" placeholder="D:\Media" aria-label={t("settings.outputDir")} value={rule.dir} onchange={(e) => patchRule(rule.id, { dir: (e.currentTarget as HTMLInputElement).value })} />
								<input class="input mono rule-quality" type="text" placeholder="best" aria-label={t("settings.ruleQuality")} value={rule.quality} onchange={(e) => patchRule(rule.id, { quality: (e.currentTarget as HTMLInputElement).value })} />
								<select class="input rule-mode" aria-label={t("settings.ruleMode")} value={rule.mode} onchange={(e) => patchRule(rule.id, { mode: (e.currentTarget as HTMLSelectElement).value })}>
									<option value="">{t("settings.ruleModeDefault")}</option>
									<option value="auto">{t("home.modeAuto")}</option>
									<option value="audio">{t("home.modeAudio")}</option>
									<option value="mute">{t("home.modeMute")}</option>
									<option value="subs">{t("home.modeSubs")}</option>
								</select>
								<button disabled={patching} class="btn-icon" title={t("settings.browse")} aria-label={t("settings.browse")} onclick={() => browseRuleDir(rule.id)}><svg viewBox="0 0 24 24"><path d="M4 8V6a2 2 0 0 1 2-2h4l2 2.5h6a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z" /></svg></button>
								<button disabled={patching} class="btn-icon danger" title={t("settings.removeRule")} aria-label={t("settings.removeRule")} onclick={() => removeRule(rule.id)}><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18" /></svg></button>
							</div>
						{/each}
					</div>
					</section>
				{:else if category === "transfer"}
					<section class="card group">
						<h2 class="section-title">{t("settings.catTransfer")}</h2>
						<div class="row">
							<div class="row-text">
								<label class="field-label" for="quality">{t("settings.quality")}</label>
								<select id="quality" class="input" value={settings.video_quality} onchange={(e) => patch({ video_quality: (e.currentTarget as HTMLSelectElement).value })}>
									{#each ["best", "2160", "1440", "1080", "720", "480", "360"] as q (q)}
										<option value={q}>{q === "best" ? t("home.best") : `${q}p`}</option>
									{/each}
								</select>
							</div>
						</div>
						<div class="grid-2">
							<div>
								<label class="field-label" for="concurrency">{t("settings.concurrency")}</label>
								<input id="concurrency" class="input" type="number" min="1" max="10" value={settings.max_concurrent} onchange={(e) => patch({ max_concurrent: Math.max(1, Math.min(10, Number((e.currentTarget as HTMLInputElement).value) || 2)) })} />
							</div>
							<div>
								<label class="field-label" for="fragments">{t("settings.fragments")}</label>
								<input id="fragments" class="input" type="number" min="1" max="32" value={settings.concurrent_fragments} onchange={(e) => patch({ concurrent_fragments: Math.max(1, Math.min(32, Number((e.currentTarget as HTMLInputElement).value) || 8)) })} />
							</div>
							<div>
								<label class="field-label" for="retries">{t("settings.retries")}</label>
								<input id="retries" class="input" type="number" min="0" max="20" value={settings.max_retries} onchange={(e) => patch({ max_retries: Math.max(0, Math.min(20, Number((e.currentTarget as HTMLInputElement).value) || 3)) })} />
							</div>
							<div>
								<label class="field-label" for="speed-limit">{t("settings.speedLimit")}</label>
								<input id="speed-limit" class="input" type="number" min="0" max="1000" value={settings.speed_limit_mbps} onchange={(e) => patch({ speed_limit_mbps: Math.max(0, Number((e.currentTarget as HTMLInputElement).value) || 0) })} />
								<p class="hint">{t("settings.speedLimitHint")}</p>
							</div>
						</div>
						{#each [{ id: "embed_metadata", label: t("settings.embedMetadata"), value: settings.embed_metadata }, { id: "embed_thumbnail", label: t("settings.embedThumbnail"), value: settings.embed_thumbnail }, { id: "write_subtitles", label: t("settings.writeSubs"), value: settings.write_subtitles }, { id: "sponsorblock", label: t("settings.sponsorblock"), value: settings.sponsorblock }, { id: "split_by_chapters", label: t("settings.splitByChapters"), value: settings.split_by_chapters }, { id: "live_from_start", label: t("settings.liveFromStart"), value: settings.live_from_start }, { id: "notifications", label: t("settings.notifications"), value: settings.notifications }, { id: "prevent_sleep", label: t("settings.preventSleep"), value: settings.prevent_sleep }] as flag (flag.id)}
							<div class="row row-switch">
								<span class="switch-label">{flag.label}</span>
								<button disabled={patching} class="switch" role="switch" aria-checked={flag.value} aria-label={flag.label} onclick={() => patch({ [flag.id]: !flag.value } as Partial<import("#lib/api").AppSettings>)}></button>
							</div>
						{/each}
						{#if settings.write_subtitles}
							<div class="row">
								<div class="row-text">
									<label class="field-label" for="sublang">{t("settings.subLang")}</label>
									<input id="sublang" class="input mono" type="text" value={settings.subtitle_lang} onchange={(e) => patch({ subtitle_lang: (e.currentTarget as HTMLInputElement).value })} />
								</div>
							</div>
						{/if}
						<div class="row">
							<div class="row-text">
								<label class="field-label" for="proxy">{t("settings.proxy")}</label>
								<input id="proxy" class="input mono" type="text" placeholder={t("settings.proxyHint")} value={settings.proxy} onchange={(e) => patch({ proxy: (e.currentTarget as HTMLInputElement).value })} />
							</div>
						</div>
					</section>
				{:else if category === "appearance"}
					<section class="card group">
						<h2 class="section-title">{t("settings.catAppearance")}</h2>
						<div class="row">
							<div class="row-text">
								<span class="field-label">{t("settings.theme")}</span>
								<div class="segmented" role="group" aria-label={t("settings.theme")}>
									<button disabled={patching} aria-pressed={settings.theme === "system"} onclick={() => patch({ theme: "system" })}>{t("settings.themeSystem")}</button>
									<button disabled={patching} aria-pressed={settings.theme === "light"} onclick={() => patch({ theme: "light" })}>{t("settings.themeLight")}</button>
									<button disabled={patching} aria-pressed={settings.theme === "dark"} onclick={() => patch({ theme: "dark" })}>{t("settings.themeDark")}</button>
								</div>
							</div>
						</div>
						<div class="row">
							<div class="row-text">
								<label class="field-label" for="language">{t("settings.language")}</label>
									<select id="language" class="input" value={settings.language} onchange={(e) => patch({ language: (e.currentTarget as HTMLSelectElement).value as "en" | "id" })}>
									<option value="en">English</option>
									<option value="id">Bahasa Indonesia</option>
								</select>
							</div>
						</div>
						<div class="row row-switch">
							<span class="switch-label">{t("settings.autostart")}</span>
							<button class="switch" role="switch" aria-checked={autostartEnabled} aria-label={t("settings.autostart")} onclick={toggleAutostart}></button>
						</div>
						<div class="row row-switch">
							<span class="switch-label">{t("settings.closeToTray")}</span>
							<button disabled={patching} class="switch" role="switch" aria-checked={settings.close_to_tray} aria-label={t("settings.closeToTray")} onclick={() => patch({ close_to_tray: !settings.close_to_tray })}></button>
						</div>
						<div class="row">
							<span class="switch-label">{t("settings.reduceMotion")}</span>
							<button disabled={patching} class="switch" role="switch" aria-checked={settings.reduce_motion} aria-label={t("settings.reduceMotion")} onclick={() => patch({ reduce_motion: !settings.reduce_motion })}></button>
						</div>
						<div class="row">
							<label class="field-label" for="accent-color">{t("settings.accent")}<input id="accent-color" class="input" type="color" value={settings.accent || "#00C896"} onchange={(e) => patch({ accent: e.currentTarget.value })} /></label>
						</div>
						<div class="row">
							<span class="switch-label">{t("settings.compactMode")}</span>
							<button disabled={patching} class="switch" role="switch" aria-checked={settings.compact_mode} aria-label={t("settings.compactMode")} onclick={() => patch({ compact_mode: !settings.compact_mode })}></button>
						</div>
					</section>
				{:else if category === "engine"}
					<section class="card group">
						<h2 class="section-title">{t("settings.catEngine")}</h2>
						{#if deps}
							{#each deps as [name, label, info] (name)}
								<div class="row dep-row">
									<div class="row-text">
										<span class="dep-name">{label}</span>
										<span class="muted dep-status">
											{#if info.found}
												{t("settings.installed")}{info.version ? ` · ${info.version}` : ""}{info.source ? ` · ${info.source}` : ""}
											{:else}
												{t("settings.notInstalled")}
											{/if}
										</span>
									</div>
									<button class="btn btn-sm" disabled={installBusy !== null} onclick={() => installEngine(name as "ytdlp" | "ffmpeg")}>
										{#if installBusy === name}{t("common.installing")}{:else if info.found}{t("settings.updateNow")}{:else}{t("settings.install")}{/if}
									</button>
								</div>
							{/each}
						{:else if engineError}
							<div class="row">
								<span class="muted">{t("settings.engineStatusFailed")}</span>
								<button class="btn btn-sm" onclick={refreshEngine} disabled={engineChecking}>{t("home.retry")}</button>
							</div>
						{:else}
							<div class="spinner" role="status"></div>
						{/if}
						<div class="row">
							<div class="row-text">
								<label class="field-label" for="cookies">{t("settings.cookiesFromBrowser")}</label>
								<input id="cookies" class="input mono" type="text" placeholder="chrome, firefox, edge, brave, safari" value={settings.cookies_from_browser} onchange={(e) => patch({ cookies_from_browser: (e.currentTarget as HTMLInputElement).value })} />
								<p class="hint">{t("settings.cookiesHint")}</p>
								<label class="field-label" for="cookie-file" style="margin-top:12px">{t("settings.cookieFile")}</label>
								<div class="cookie-file-row">
									<code class="cookie-file-value">{settings.cookie_file || "-"}</code>
									<button class="btn btn-sm" onclick={pickCookieFile}>{t("settings.cookieFilePick")}</button>
									{#if settings.cookie_file}
										<button disabled={patching} class="btn btn-sm btn-ghost" onclick={() => patch({ cookie_file: "" })}>{t("settings.cookieFileClear")}</button>
									{/if}
								</div>
								<p class="hint">{t("settings.cookieFileWarning")}</p>
                                <div class="bucket-block">
                                    <div class="bucket-head">
                                        <span class="field-label" style="margin:0">{t("settings.cookieBuckets")}</span>
                                        <button class="btn btn-sm" disabled={patching} onclick={pickCookieBucket}>{t("settings.addBucket")}</button>
                                    </div>
                                    <p class="hint">{t("settings.cookieBucketsHint")}</p>
                                    {#each settings.cookie_buckets as bucket (bucket.id)}
                                        <div class="bucket-row" class:active={settings.cookie_file === bucket.file}>
                                            <div class="bucket-row-text">
                                                <span class="bucket-name">{bucket.name}{#if settings.cookie_file === bucket.file} <span class="bucket-active-chip mono">{t("settings.cookieActive")}</span>{/if}</span>
                                                <span class="bucket-file mono" title={bucket.file}>{bucket.file}</span>
                                                {#if bucket.added_at}<span class="bucket-added muted">{t("settings.bucketAdded", { date: formatBucketDate(bucket.added_at) })}</span>{/if}
                                            </div>
                                            <div class="bucket-actions">
                                                <button disabled={patching} class="btn btn-sm" onclick={() => useBucket(bucket)}>{t("settings.cookieUse")}</button>
                                                <button class="btn-icon" title={t("settings.cookieCheck")} aria-label={t("settings.cookieCheck")} onclick={() => checkBucket(bucket)}><svg viewBox="0 0 24 24"><path d="M20 6 9 17l-5-5" /></svg></button>
                                                <button disabled={patching} class="btn-icon" title={t("settings.renameBucket")} aria-label={t("settings.renameBucket")} onclick={() => renameBucket(bucket)}><svg viewBox="0 0 24 24"><path d="M4 20h4L19 9a2.1 2.1 0 0 0-3-3L5 17z" /></svg></button>
                                                <button disabled={patching} class="btn-icon danger" title={t("settings.deleteBucket")} aria-label={t("settings.deleteBucket")} onclick={() => deleteBucket(bucket)}><svg viewBox="0 0 24 24"><path d="M5 7h14M10 11v6M14 11v6M8 7l1-2h6l1 2" /></svg></button>
                                            </div>
                                        </div>
                                    {:else}
                                        <p class="hint">{t("settings.cookieBucketsEmpty")}</p>
                                    {/each}
                                    {#if settings.cookie_trash.length > 0}
                                        <div class="trash-block">
                                            <div class="trash-head">
                                                <span class="field-label" style="margin:0">{t("settings.cookieTrash", { count: settings.cookie_trash.length })}</span>
                                                <button class="btn btn-sm btn-ghost" onclick={emptyTrash}>{t("settings.clearTrash")}</button>
                                            </div>
                                            {#each settings.cookie_trash as bucket (bucket.id)}
                                                <div class="trash-row">
                                                    <span class="trash-name mono" title={bucket.file}>{bucket.name}</span>
                                                    <div class="trash-actions">
                                                        <button disabled={patching} class="btn btn-sm btn-ghost" onclick={() => restoreBucket(bucket)}>{t("settings.restoreBucket")}</button>
                                                        <button disabled={patching} class="btn-icon danger" title={t("settings.deleteForever")} aria-label={t("settings.deleteForever")} onclick={() => deleteForever(bucket)}><svg viewBox="0 0 24 24"><path d="M5 7h14M10 11v6M14 11v6M8 7l1-2h6l1 2" /></svg></button>
                                                    </div>
                                                </div>
                                            {/each}
                                        </div>
                                    {/if}
                                </div>
							</div>
						</div>
					</section>
				{:else if category === "automation"}
					<section class="card group">
						<h2 class="section-title">{t("settings.presets")}</h2>
						<div class="row">
							<button class="btn btn-sm" onclick={addPreset} disabled={patching}>{t("settings.addPreset")}</button>
						</div>
						{#each settings.presets as preset (preset.id)}
							<div class="preset-row">
								<input class="input" value={preset.name} aria-label={t("settings.presetName")} onchange={(e) => patchPreset(preset.id, { name: e.currentTarget.value })} />
								<input class="input" value={preset.quality} aria-label={t("settings.videoQuality")} onchange={(e) => patchPreset(preset.id, { quality: e.currentTarget.value })} />
								<select class="input" value={preset.mode} aria-label={t("settings.presetMode")} onchange={(e) => patchPreset(preset.id, { mode: e.currentTarget.value })}>
									<option value="auto">{t("home.modeAuto")}</option>
									<option value="audio">{t("home.modeAudio")}</option>
									<option value="mute">{t("home.modeMute")}</option>
									<option value="subs">{t("home.modeSubs")}</option>
								</select>
								<button class="btn-icon danger" title={t("settings.removePreset")} aria-label={t("settings.removePreset")} onclick={() => removePreset(preset.id)}><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18" /></svg></button>
							</div>
						{/each}
					</section>

					<section class="card group">
						<h2 class="section-title">{t("settings.smartFolders")}</h2>
						<div class="row">
							<button class="btn btn-sm" onclick={addSmartFolder} disabled={patching}>{t("settings.addSmartFolder")}</button>
						</div>
						{#each settings.smart_folders as folder (folder.id)}
							<div class="preset-row">
								<input class="input" value={folder.name} aria-label={t("settings.smartName")} onchange={(e) => patchSmartFolder(folder.id, { name: e.currentTarget.value })} />
								<input class="input" value={folder.query} aria-label={t("settings.smartQuery")} onchange={(e) => patchSmartFolder(folder.id, { query: e.currentTarget.value })} />
							</div>
						{/each}
					</section>

					<section class="card group">
						<h2 class="section-title">{t("settings.retryPolicy")}</h2>
						<div class="row">
							<label class="field-label">{t("settings.retryDelay")}<input class="input" type="number" min="1" max="600" value={settings.retry_delay_secs} onchange={(e) => patch({ retry_delay_secs: Number(e.currentTarget.value) })} /></label>
						</div>
						<div class="row">
							<label class="field-label">{t("settings.retryMultiplier")}<input class="input" type="number" min="1" max="10" step="0.1" value={settings.retry_multiplier} onchange={(e) => patch({ retry_multiplier: Number(e.currentTarget.value) })} /></label>
						</div>
						<div class="row">
							<span>{t("settings.quietHours")}</span>
							<button disabled={patching} class="switch" role="switch" aria-checked={settings.quiet_hours_enabled} aria-label={t("settings.quietHours")} onclick={() => patch({ quiet_hours_enabled: !settings.quiet_hours_enabled })}></button>
						</div>
						<div class="row">
							<input class="input" type="number" min="0" max="23" value={settings.quiet_start_hour} aria-label={t("settings.quietStart")} onchange={(e) => patch({ quiet_start_hour: Number(e.currentTarget.value) })} />
							<input class="input" type="number" min="0" max="23" value={settings.quiet_end_hour} aria-label={t("settings.quietEnd")} onchange={(e) => patch({ quiet_end_hour: Number(e.currentTarget.value) })} />
						</div>
						<div class="row">
							<label class="field-label">{t("settings.retryStormCap")}<input class="input" type="number" min="1" max="20" value={settings.retry_storm_cap} onchange={(e) => patch({ retry_storm_cap: Number(e.currentTarget.value) })} /></label>
						</div>
						<div class="row">
							<label class="field-label">{t("settings.diskGuard")}<input class="input" type="number" min="0" max="100" value={settings.disk_guard_gb} onchange={(e) => patch({ disk_guard_gb: Number(e.currentTarget.value) })} /></label>
						</div>
						<div class="row">
							<span class="switch-label">{t("settings.safeMode")}</span>
							<button disabled={patching} class="switch" role="switch" aria-checked={settings.safe_mode} aria-label={t("settings.safeMode")} onclick={() => patch({ safe_mode: !settings.safe_mode })}></button>
							{#if settings.automation_errors > 0}<span class="muted">({settings.automation_errors})</span>{/if}
							{#if settings.safe_mode}<button class="btn btn-sm" onclick={async () => { try { await api.resetSafeMode(); await settingsStore.load(); } catch (e) { toastStore.pushError(e); } }}>{t("settings.resetSafeMode")}</button>{/if}
						</div>
						<div class="row">
							<label class="field-label">{t("settings.postAction")}<select class="input" value={settings.post_action} onchange={(e) => patch({ post_action: e.currentTarget.value })}>
								<option value="none">{t("settings.postNone")}</option>
								<option value="move">{t("settings.postMove")}</option>
								<option value="copy">{t("settings.postCopy")}</option>
							</select></label>
							<input class="input" value={settings.post_action_dir} placeholder={t("settings.outputDir")} aria-label={t("settings.outputDir")} onchange={(e) => patch({ post_action_dir: e.currentTarget.value })} />
						</div>
					</section>

					<section class="card group">
						<h2 class="section-title">{t("settings.localApi")}</h2>
						<div class="row">
							<span>{t("settings.localApi")}</span>
							<button disabled={patching} class="switch" role="switch" aria-checked={settings.api_enabled} aria-label={t("settings.localApi")} onclick={() => patch({ api_enabled: !settings.api_enabled })}></button>
						</div>
						<p class="muted">{t("settings.apiHint")}</p>
						{#if settings.api_token}
							<p class="mono api-token">{settings.api_token}</p>
							<button disabled={patching} class="btn btn-sm btn-ghost" onclick={() => patch({ api_token: crypto.randomUUID() })}>{t("settings.rotateToken")}</button>
						{:else}
							<button class="btn btn-sm" onclick={() => patch({ api_token: crypto.randomUUID() })}>{t("settings.generateToken")}</button>
						{/if}
					</section>
					<section class="card group">
						<h2 class="section-title">{t("settings.rssFeeds")}</h2>
						<div class="row">
							<button class="btn btn-sm" onclick={addRssFeed} disabled={patching}>{t("settings.addRss")}</button>
						</div>
						{#each settings.rss_feeds as feed (feed.id)}
							<div class="preset-row">
								<input class="input" value={feed.url} placeholder="https://example.com/feed.xml" aria-label={t("settings.rssFeeds")} onchange={(e) => patchRssFeed(feed.id, { url: e.currentTarget.value })} />
								<input class="input" value={feed.title} aria-label={t("settings.smartName")} onchange={(e) => patchRssFeed(feed.id, { title: e.currentTarget.value })} />
							</div>
						{/each}
					</section>

					<section class="card group">
						<h2 class="section-title">{t("settings.webhook")}</h2>
						<div class="row">
							<input class="input" value={settings.webhook_url} placeholder="http://127.0.0.1:8080/hook" aria-label={t("settings.webhook")} onchange={(e) => patch({ webhook_url: e.currentTarget.value })} />
						</div>
						<div class="row">
							<input class="input" value={settings.webhook_events} aria-label={t("settings.webhookEvents")} onchange={(e) => patch({ webhook_events: e.currentTarget.value })} />
						</div>
						<div class="row">
							<span>{t("settings.clipboardMonitor")}</span>
							<button disabled={patching} class="switch" role="switch" aria-checked={settings.clipboard_monitor} aria-label={t("settings.clipboardMonitor")} onclick={() => patch({ clipboard_monitor: !settings.clipboard_monitor })}></button>
						</div>
					</section>
				{:else if category === "data"}
					<section class="card group">
						<h2 class="section-title">{t("settings.backup")}</h2>
						<div class="row">
							<button class="btn btn-sm" onclick={doBackup}>{t("settings.createBackup")}</button>
							<button class="btn btn-sm" onclick={doRestore}>{t("settings.restoreBackup")}</button>
						</div>
						<p class="muted">{t("settings.backupHint")}</p>
					</section>
					<section class="card group">
						<h2 class="section-title">{t("settings.profiles")}</h2>
						<div class="row">
							<input class="input" bind:value={newProfileName} placeholder={t("settings.newProfile")} aria-label={t("settings.newProfile")} />
							<button class="btn btn-sm" onclick={doSaveProfile}>{t("settings.saveProfile")}</button>
						</div>
						{#each profiles as profile (profile)}
							<div class="row">
								<span class="mono">{profile}{#if settings.active_profile === profile} <span class="bucket-active-chip mono">{t("settings.activeProfile")}</span>{/if}</span>
								<button class="btn btn-sm btn-ghost" disabled={settings.active_profile === profile} onclick={() => doLoadProfile(profile)}>{settings.active_profile === profile ? t("settings.activeProfile") : t("settings.loadProfile")}</button>
							</div>
						{/each}
					</section>
					<section class="card group">
						<h2 class="section-title">{t("settings.audit")}</h2>
						<div class="row"><button class="btn btn-sm" onclick={loadAudit}>{t("settings.loadAudit")}</button></div>
						{#if auditLines.length > 0}
							<ul class="audit-list">
								{#each auditLines as line, i (i)}
									<li class="mono">{line}</li>
								{/each}
							</ul>
						{/if}
					</section>
					<section class="card group">
						<h2 class="section-title" tabindex="-1" bind:this={notificationsHeading}>
							{t("settings.notificationHistory")}
						</h2>
						{#if toastStore.history.length === 0}
							<p>{t("settings.noNotifications")}</p>
						{:else}
							<div class="row">
								<button class="btn btn-sm" onclick={clearNotificationHistory}>
									{t("settings.clearNotifications")}
								</button>
							</div>
							<ul class="history-list">
								{#each toastStore.history as entry (entry.id)}
									<li class="history-row">
										<span class="history-dot history-{entry.kind}" aria-hidden="true"></span>
										<span class="history-message"
											><span class="sr-only">{t(historyKindKeys[entry.kind])}: </span
											>{entry.message}</span
										>
										<span class="history-time">{toastHistoryTime(entry.endedAt)}</span>
									</li>
								{/each}
							</ul>
						{/if}
					</section>
				{/if}
			</div>
		</div>
	</div>
</div>

<style>
	.layout {
		display: grid;
		grid-template-columns: 190px 1fr;
		gap: 22px;
		align-items: start;
	}

	.cats {
		display: flex;
		flex-direction: column;
		gap: 2px;
		padding: 4px;
		position: sticky;
		top: 0;
		background: var(--card);
		border: 1px solid var(--border);
		border-radius: var(--r-lg);
	}

	.cat-item {
		text-align: left;
		border: none;
		background: transparent;
		padding: 8px 10px;
		border-radius: var(--r-md);
		font-size: 13px;
		font-weight: 600;
		color: var(--muted);
		cursor: pointer;
		transition: background var(--dur-1) ease, color var(--dur-1) ease;
	}

	.cat-item:hover {
		background: var(--card-2);
		color: var(--text);
	}

	.cat-item.active {
		background: var(--text);
		color: var(--paper);
	}

	.panel-col {
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.group {
		padding: 18px;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.group .section-title {
		margin-bottom: 8px;
	}

	.row {
		display: flex;
		align-items: center;
		gap: 14px;
		justify-content: space-between;
		padding: 9px 0;
		border-bottom: 1px solid var(--border-soft);
	}

	.row:last-child {
		border-bottom: none;
	}

	.row-text {
		flex: 1;
		min-width: 0;
	}

	.row-text .input {
		width: 100%;
	}

	.row-switch {
		justify-content: space-between;
	}

	.switch-label {
		font-size: 13.5px;
		font-weight: 550;
	}

	.rules-block {
		display: flex;
		flex-direction: column;
		gap: 8px;
		border-top: 1px solid var(--border);
		padding-top: 14px;
		margin-top: 12px;
	}

	.rules-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}

	.rule-row {
		display: flex;
		align-items: center;
		gap: 6px;
	}

	.rule-pattern {
		flex: 1;
		min-width: 0;
	}

	.rule-dir,
	.rule-quality,
	.rule-mode {
		flex: 1.2;
		min-width: 0;
	}

	.grid-2 {
		display: grid;
		grid-template-columns: repeat(2, 1fr);
		gap: 12px;
	}

	.dep-row {
		padding: 10px 12px;
		background: var(--card-2);
		border-radius: var(--r-md);
		border-bottom: none;
		margin: 2px 0;
	}

	.dep-name {
		font-weight: 650;
		display: block;
	}

	.dep-status {
		font-size: 12px;
	}

	.cookie-file-row {
		display: flex;
		align-items: center;
		gap: 8px;
		margin: 6px 0;
	}

	.cookie-file-value {
		flex: 1;
		min-width: 0;
		font-family: var(--font-mono);
		font-size: 10.5px;
		border: 1px solid var(--border);
		padding: 7px 9px;
		border-radius: var(--r-sm);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		color: var(--muted);
	}

	.bucket-block {
		display: flex;
		flex-direction: column;
		gap: 8px;
		border-top: 1px solid var(--border);
		padding-top: 14px;
		margin-top: 10px;
	}

	.bucket-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}

	.bucket-row {
		display: flex;
		align-items: center;
		gap: 10px;
		justify-content: space-between;
		border: 1px solid var(--border);
		border-radius: var(--r-md);
		padding: 8px 10px;
		transition: border-color var(--dur-1) ease;
	}

	.bucket-row.active {
		border-color: var(--accent-line);
		background: var(--accent-faint);
	}

	.bucket-row-text {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
		flex: 1;
	}

	.bucket-name {
		font-size: 12px;
		font-weight: 650;
	}

	.bucket-active-chip {
		font-size: 9px;
		color: var(--accent-ink);
	}

	.bucket-file {
		font-size: 9.5px;
		color: var(--muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.bucket-actions {
		display: flex;
		align-items: center;
		gap: 4px;
		flex: none;
	}

	.trash-block {
		display: flex;
		flex-direction: column;
		gap: 6px;
		border: 1px dashed var(--border);
		border-radius: var(--r-md);
		padding: 10px;
		margin-top: 6px;
	}

	.trash-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}

	.trash-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}

	.trash-name {
		font-size: 11px;
		color: var(--muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.trash-actions {
		display: flex;
		align-items: center;
		gap: 4px;
		flex: none;
	}

	.preset-row {
		display: flex;
		flex-wrap: wrap;
		gap: 6px;
		margin-top: 4px;
	}

	.preset-row .input {
		flex: 1;
		min-width: 130px;
	}

	.api-token {
		word-break: break-all;
		background: var(--card-2);
		border-radius: var(--r-sm);
		padding: 8px 10px;
		color: var(--muted);
	}

	.audit-list {
		display: flex;
		flex-direction: column;
		gap: 6px;
		max-height: 260px;
		overflow: auto;
		margin: 8px 0 0;
		padding: 0;
		list-style: none;
	}

	.audit-list li {
		font-size: 11px;
		color: var(--muted);
		border-bottom: 1px dashed var(--border-soft);
		padding-bottom: 4px;
	}

	.history-list {
		display: flex;
		flex-direction: column;
		gap: 6px;
		max-height: 260px;
		overflow: auto;
		margin-top: 8px;
		padding: 0;
		list-style: none;
	}

	.history-row {
		position: relative;
		display: flex;
		align-items: baseline;
		gap: 8px;
	}

	.history-dot {
		flex: none;
		width: 8px;
		height: 8px;
		border-radius: 50%;
		background: var(--muted);
		transform: translateY(-1px);
	}

	.history-success {
		background: var(--good);
	}

	.history-warning {
		background: var(--warn);
	}

	.history-error {
		background: var(--bad);
	}

	.history-message {
		flex: 1;
		min-width: 0;
		overflow-wrap: anywhere;
	}

	.history-time {
		flex: none;
		color: var(--muted);
		font-size: 12px;
	}

	@media (max-width: 860px) {
		.layout {
			grid-template-columns: 1fr;
		}

		.cats {
			position: static;
			flex-direction: row;
			overflow-x: auto;
			padding-bottom: 4px;
		}

		.cat-item {
			white-space: nowrap;
		}

		.grid-2 {
			grid-template-columns: 1fr;
		}
	}
</style>
