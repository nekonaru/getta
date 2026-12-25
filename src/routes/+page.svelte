<script lang="ts">
	import { onMount, onDestroy } from "svelte";
	import { goto } from "$app/navigation";
	import { api, type Analysis, type EngineStatus } from "#lib/api";
	import { downloadsStore, readStats } from "#lib/stores/downloads.svelte";
	import { toastStore } from "#lib/stores/toast.svelte";
	import { settingsStore } from "#lib/stores/settings.svelte";
	import { t } from "#lib/i18n.svelte";
	import { formatBytes, formatDuration } from "#lib/format";
	import LogoMark from "#lib/components/LogoMark.svelte";

	let url = $state("");
	let busy = $state<"idle" | "analyzing" | "ready" | "starting" | "error">("idle");
	let analysis = $state<Analysis | null>(null);
	let errorMessage = $state("");
	let engine = $state<EngineStatus | null>(null);
	let engineInstalling = $state(false);
	let quality = $state("best");
	let mode = $state<"auto" | "audio" | "mute" | "subs">("auto");
	let playlistSelected = $state<Set<number>>(new Set());
	let analyzeTimer: ReturnType<typeof setTimeout> | undefined;
	let analyzeSeq = 0;
	let scheduleEnabled = $state(false);
	let scheduleAt = $state("");
	let presetId = $state("");
	let priority = $state(0);
	let itemSpeedLimit = $state(0);
	let directDownload = $state(false);
	let expectedSha = $state("");
	let advancedOpen = $state(false);
	let templateOverride = $state("");

	const links = $derived(parseLinks(url));
	const singleLink = $derived(links.length === 1 ? links[0] : null);
	const modKey = typeof navigator !== "undefined" && /Mac/i.test(navigator.userAgent) ? "⌘" : "Ctrl";
	const searchQuery = $derived(
		url
			.trim()
			.split(/\s+/)
			.filter(Boolean)
			.join(" ")
	);
	const isSearch = $derived(!looksLikeUrl(url) && searchQuery.length >= 3);
	const downloadTarget = $derived(singleLink ?? (isSearch ? `ytsearch5:${searchQuery}` : null));

	const recentItems = $derived(
		[...downloadsStore.items].sort((a, b) => b.id - a.id).slice(0, 4)
	);

	let stats = $state(readStats());
	$effect(() => {
		// Completions write localStorage in the store; refresh the visible line.
		downloadsStore.doneCount;
		stats = readStats();
	});

	onMount(async () => {
		try {
			engine = await api.engineStatus();
		} catch {
			engine = null;
		}
	});

	function parseLinks(text: string): string[] {
		const tokens = text
			.split(/\s+/)
			.map((token) => token.trim())
			.filter((token) => /^(https?:\/\/|magnet:|p2p:)/.test(token));
		return [...new Set(tokens)].slice(0, 200);
	}

	function looksLikeUrl(text: string): boolean {
		return /^(https?:\/\/|magnet:|p2p:).+/.test(text.trim());
	}

	const presets = $derived(settingsStore.value?.presets ?? []);

	const applyPreset = (id: string) => {
		presetId = id;
		const preset = presets.find((p) => p.id === id);
		if (!preset) return;
		quality = preset.quality || "best";
		mode = (preset.mode || "auto") as typeof mode;
		priority = preset.priority ?? 0;
		itemSpeedLimit = preset.speed_limit_mbps ?? 0;
		templateOverride = preset.template ?? "";
	};

	const statusText = (status: string) =>
		t(`queue.status${status.charAt(0).toUpperCase()}${status.slice(1)}`);

	function scheduledStart(): number | null {
		if (!scheduleEnabled) return null;
		const ms = new Date(scheduleAt).getTime();
		return Number.isFinite(ms) && ms > Date.now() ? Math.floor(ms / 1000) : null;
	}

	function guardSchedule(): boolean {
		if (!scheduleEnabled || scheduledStart() !== null) return true;
		errorMessage = t("home.scheduleHint");
		busy = "error";
		return false;
	}

	function resetSchedule() {
		scheduleEnabled = false;
		scheduleAt = "";
		expectedSha = "";
		templateOverride = "";
	}

	async function importLinkFile() {
		try {
			const { open } = await import("@tauri-apps/plugin-dialog");
			const picked = await open({ multiple: false, directory: false, filters: [{ name: "Links", extensions: ["txt", "json", "html", "htm"] }] });
			if (typeof picked !== "string" || !picked) return;
			const count = await api.importLinkFile(picked);
			toastStore.push(t("home.batchImported", { count }), "success");
			await goto("/queue");
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function importLinks() {
		try {
			const { open } = await import("@tauri-apps/plugin-dialog");
			const picked = await open({
				multiple: false,
				directory: false,
				filters: [{ name: "Text files", extensions: ["txt"] }]
			});
			if (typeof picked !== "string" || !picked) return;
			const count = await api.importLinksFile(picked);
			toastStore.push(t("home.imported", { count }), "success");
			await goto("/queue");
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	function onInput() {
		clearTimeout(analyzeTimer);
		analyzeSeq += 1;
		analysis = null;
		if (!looksLikeUrl(url) && !isSearch) {
			busy = "idle";
			errorMessage = "";
			return;
		}
		busy = "analyzing";
		errorMessage = "";
		analyzeTimer = setTimeout(() => void analyze(), 550);
	}

	async function analyze() {
		const target = downloadTarget;
		if (!target) return;
		const seq = ++analyzeSeq;
		try {
			const result = await api.analyzeUrl(target);
			if (seq !== analyzeSeq || target !== downloadTarget) return;
			analysis = result;
			busy = "ready";
			quality = "best";
			playlistSelected = new Set(result.playlist_entries.map((e) => e.index));
		} catch (e) {
			if (seq !== analyzeSeq) return;
			busy = "error";
			errorMessage = e instanceof Error ? e.message : String(e);
		}
	}

	function extraOptions() {
		return {
			priority,
			speed_limit_mbps: itemSpeedLimit,
			expected_sha256: expectedSha.trim() || null,
			direct: directDownload,
			preset_id: presetId || null,
			filename_template: templateOverride.trim() || null
		};
	}

	async function startDownload(playlistItems?: string) {
		const target = downloadTarget;
		if (!target || !guardSchedule()) return;
		busy = "starting";
		try {
			const alwaysAsk = settingsStore.value?.always_ask_path;
			let dir: string | null = null;
			if (alwaysAsk) {
				const { open } = await import("@tauri-apps/plugin-dialog");
				const picked = await open({ directory: true, multiple: false });
				if (typeof picked !== "string" || !picked) {
					busy = "ready";
					return;
				}
				dir = picked;
			}
			await api.startDownload({
				url: target,
				download_mode: mode,
				quality,
				format_id: null,
				playlist_items: playlistItems ?? null,
				output_dir: dir,
				start_at: scheduledStart(),
				...extraOptions()
			});
			url = "";
			analysis = null;
			resetSchedule();
			busy = "idle";
			await goto("/queue");
		} catch (e) {
			busy = "error";
			errorMessage = e instanceof Error ? e.message : String(e);
		}
	}

	async function startPlaylistDownload() {
		const indices = [...playlistSelected].sort((a, b) => a - b);
		if (indices.length === 0 || !guardSchedule()) return;
		const ranges: string[] = [];
		let rangeStart = indices[0];
		let previous = indices[0];
		for (let i = 1; i <= indices.length; i++) {
			const current = indices[i];
			if (current !== previous + 1) {
				ranges.push(rangeStart === previous ? `${rangeStart}` : `${rangeStart}-${previous}`);
				rangeStart = current;
			}
			previous = current;
		}
		await startDownload(ranges.join(","));
	}

	async function startBatch() {
		if (!guardSchedule()) return;
		const startAt = scheduledStart();
		for (const link of links) {
			try {
				await api.startDownload({
					url: link,
					download_mode: mode,
					quality,
					format_id: null,
					playlist_items: null,
					output_dir: null,
					start_at: startAt,
					...extraOptions()
				});
			} catch (e) {
				toastStore.pushError(e);
			}
		}
		url = "";
		resetSchedule();
		await goto("/queue");
	}

	async function installEngine() {
		engineInstalling = true;
		try {
			await api.engineInstall("ytdlp");
			engine = await api.engineStatus();
		} catch (e) {
			toastStore.pushError(e);
		} finally {
			engineInstalling = false;
		}
	}

	const qualityOptions = $derived(
		analysis?.qualities?.length
			? [{ label: t("home.best"), height: null as number | null }].concat(
					[...new Map(
						analysis.qualities
							.filter((q) => q.height != null)
							.sort((a, b) => (b.height ?? 0) - (a.height ?? 0))
							.map((q) => [q.height, { label: `${q.height}p`, height: q.height }])
					).values()]
				)
			: [{ label: t("home.best"), height: null as number | null }]
	);

	const isPlaylist = $derived(analysis?.is_playlist === true && (analysis?.playlist_entries?.length ?? 0) > 0);

	onDestroy(() => clearTimeout(analyzeTimer));
</script>

<div class="page">
	<div class="page-inner home-inner">
		<div class="home-left">
			<header class="home-hero">
				<h1 class="headline">
					<span class="headline-line">{t("home.headline1")}</span>
					<span class="headline-line headline-accent">{t("home.headline2")}</span>
				</h1>
				<p class="sub">{t("home.sub")}</p>
			</header>

			{#if engine && !engine.ytdlp.found}
				<div class="engine-banner" role="alert">
					<span class="engine-banner-text">
						<span class="engine-dot" aria-hidden="true"></span>
						{t("home.engineMissing")}
					</span>
					<button class="btn btn-accent btn-sm" onclick={installEngine} disabled={engineInstalling}>
						{engineInstalling ? t("common.installing") : t("home.engineMissingCta")}
					</button>
				</div>
			{/if}

			<section class="dispatch">
				<div class="getup">
					<span class="getup-mark"><LogoMark size={20} /></span>
					<input
						class="getup-input"
						type="text"
						bind:value={url}
						oninput={onInput}
						placeholder={t("home.placeholder")}
						aria-label={t("home.placeholder")}
						spellcheck="false"
						autocapitalize="none"
						autocorrect="off"
					/>
					{#if busy === "analyzing"}
						<div class="spinner" role="status" aria-label={t("home.analyzing")}></div>
					{/if}
					<button class="btn btn-accent fetch-btn" onclick={() => startDownload()} disabled={busy === "analyzing" || busy === "starting" || !downloadTarget}>
						{busy === "starting" ? t("home.fetching") : t("home.button")}
					</button>
				</div>

				<div class="dispatch-bar">
					<label class="check-toggle">
						<input type="checkbox" bind:checked={scheduleEnabled} />
						<span>{t("home.scheduleLabel")}</span>
					</label>
					{#if scheduleEnabled}
						<input class="input schedule-input" type="datetime-local" bind:value={scheduleAt} aria-label={t("home.scheduleLabel")} />
					{/if}
					{#if presets.length > 0}
						<select class="input preset-select" value={presetId} onchange={(e) => applyPreset((e.currentTarget as HTMLSelectElement).value)} aria-label={t("home.preset")}>
							<option value="">{t("home.presetNone")}</option>
							{#each presets as preset (preset.id)}
								<option value={preset.id}>{preset.name}</option>
							{/each}
						</select>
					{/if}
					<span class="dispatch-spacer"></span>
					<button class="btn btn-sm btn-ghost" onclick={importLinks}>{t("home.importLinks")}</button>
					<button class="btn btn-sm btn-ghost" onclick={importLinkFile}>{t("home.importFile")}</button>
					<button class="btn btn-sm btn-ghost" class:active={advancedOpen} onclick={() => (advancedOpen = !advancedOpen)} aria-expanded={advancedOpen}>
						{advancedOpen ? t("home.advancedHide") : t("home.advancedShow")}
					</button>
				</div>
			{#if advancedOpen}
				<div class="advanced-panel card">
					<label class="adv-field">
						<span>{t("home.priority")}</span>
						<select class="input" bind:value={priority}>
							<option value={-1}>{t("home.priorityLow")}</option>
							<option value={0}>{t("home.priorityNormal")}</option>
							<option value={1}>{t("home.priorityHigh")}</option>
							<option value={2}>{t("home.priorityImmediate")}</option>
						</select>
					</label>
					<label class="adv-field">
						<span>{t("home.itemSpeed")}</span>
						<input class="input" type="number" min="0" max="1000" bind:value={itemSpeedLimit} />
					</label>
					<label class="adv-check">
						<input type="checkbox" bind:checked={directDownload} />
						<span>{t("home.direct")}</span>
					</label>
					<label class="adv-field">
						<span>{t("home.sha256")}</span>
						<input class="input mono" type="text" placeholder={t("home.optional")} bind:value={expectedSha} spellcheck="false" />
					</label>
					<label class="adv-field">
						<span>{t("home.filenameTemplate")}</span>
						<input class="input mono" type="text" placeholder="%(title).200s [%(id)s].%(ext)s" bind:value={templateOverride} spellcheck="false" />
					</label>
				</div>
			{/if}

				<p class="hotkey-hint">
					<kbd class="kbd">{modKey}</kbd>+<kbd class="kbd">Shift</kbd>+<kbd class="kbd">D</kbd>
					{t("home.hotkeyHint")}
				</p>
			</section>

			{#if busy === "error"}
				<div class="card panel error-panel" role="alert">
					<p class="panel-title">{t("home.errorTitle")}</p>
					<p class="muted mono">{errorMessage}</p>
					<button class="btn btn-sm" onclick={() => { busy = "idle"; errorMessage = ""; }}>{t("home.retry")}</button>
				</div>
			{/if}

			{#if analysis && busy === "ready" && analysis.supported && downloadTarget}
				<div class="card panel">
					<div class="preview">
						{#if analysis.thumbnail_url}
							<img class="preview-thumb" src={analysis.thumbnail_url} alt="" referrerpolicy="no-referrer" loading="lazy" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} />
						{/if}
						<div class="preview-meta">
							<p class="preview-title">{analysis.title ?? downloadTarget}</p>
							<div class="preview-sub muted">
								<span class="mono">{analysis.platform}</span>
								{#if analysis.duration_seconds}<span>· {formatDuration(analysis.duration_seconds)}</span>{/if}
								{#if analysis.author}<span>· {analysis.author}</span>{/if}
							</div>
						</div>
					</div>

					{#if isPlaylist}
						<div class="playlist-block">
							<div class="playlist-head">
								<span class="field-label" style="margin:0">{isSearch ? t("home.searchNote") : t("home.playlistNote")}</span>
								<span class="playlist-actions">
									<button class="btn btn-sm btn-ghost" onclick={() => (playlistSelected = new Set(analysis?.playlist_entries.map((e) => e.index) ?? []))}>{t("home.playlistSelectAll")}</button>
									<button class="btn btn-sm btn-ghost" onclick={() => (playlistSelected = new Set())}>{t("home.playlistSelectNone")}</button>
								</span>
							</div>
							<ul class="playlist-list">
								{#each analysis.playlist_entries as entry (entry.index)}
									<li>
										<label class="playlist-entry">
											<input type="checkbox" checked={playlistSelected.has(entry.index)} onchange={() => {
												const next = new Set(playlistSelected);
												if (next.has(entry.index)) next.delete(entry.index);
												else next.add(entry.index);
												playlistSelected = next;
											}} />
											<span class="playlist-index mono">{entry.index}</span>
											<span class="playlist-entry-title">{entry.title}</span>
										</label>
									</li>
								{/each}
							</ul>
							<div class="mode-row">
								<div class="segmented" role="group" aria-label={t("home.modeLabel")}>
									<button aria-pressed={mode === "auto"} onclick={() => (mode = "auto")}>{t("home.modeAuto")}</button>
									<button aria-pressed={mode === "audio"} onclick={() => (mode = "audio")}>{t("home.modeAudio")}</button>
									<button aria-pressed={mode === "mute"} onclick={() => (mode = "mute")}>{t("home.modeMute")}</button>
									<button aria-pressed={mode === "subs"} onclick={() => (mode = "subs")}>{t("home.modeSubs")}</button>
								</div>
								<button class="btn btn-accent" onclick={startPlaylistDownload} disabled={playlistSelected.size === 0}>
									{t("home.playlistDownload", { count: playlistSelected.size })}
								</button>
							</div>
						</div>
					{:else}
						<div class="quality-row" role="group" aria-label={t("home.qualityLabel")}>
							{#each qualityOptions as q (q.label)}
								<button class="pill pill-btn" class:active={quality === (q.height ? String(q.height) : "best")} onclick={() => (quality = q.height ? String(q.height) : "best")}>{q.label}</button>
							{/each}
						</div>

						<div class="mode-row">
							<div class="segmented" role="group" aria-label={t("home.modeLabel")}>
								<button aria-pressed={mode === "auto"} onclick={() => (mode = "auto")}>{t("home.modeAuto")}</button>
								<button aria-pressed={mode === "audio"} onclick={() => (mode = "audio")}>{t("home.modeAudio")}</button>
								<button aria-pressed={mode === "mute"} onclick={() => (mode = "mute")}>{t("home.modeMute")}</button>
								<button aria-pressed={mode === "subs"} onclick={() => (mode = "subs")}>{t("home.modeSubs")}</button>
							</div>
							<button class="btn btn-accent" onclick={() => startDownload()}>{t("home.download")}</button>
						</div>
					{/if}
				</div>
			{/if}

			{#if analysis && busy === "ready" && !analysis.supported}
				<div class="card panel">
					<p class="panel-title">{t("home.unsupported")}</p>
				</div>
			{/if}

			{#if links.length > 1}
				<div class="card panel">
					<div class="batch-row">
						<div>
							<p class="panel-title">{t("home.batchFound", { count: links.length })}</p>
							<p class="muted hint">{t("home.hint")}</p>
						</div>
						<button class="btn btn-accent" onclick={startBatch}>{t("home.downloadAll", { count: links.length })}</button>
					</div>
				</div>
			{/if}
		</div>

		<aside class="home-right">
			<div class="cargo card">
				<div class="cargo-head">
					<h2 class="cargo-title">{t("home.recent")}</h2>
					<a class="cargo-link" href="/queue">{t("home.openQueue")} →</a>
				</div>
				{#if recentItems.length === 0}
					<p class="muted cargo-empty">{t("queue.emptyHint")}</p>
				{:else}
					<ul class="cargo-list">
						{#each recentItems as item (item.id)}
							<li class="cargo-item">
								<span class="cargo-index" class:live={item.status === "active"} aria-hidden="true">
									{#if item.status === "active"}
										<span class="cargo-pulse"></span>
									{:else if item.status === "done"}
										<svg viewBox="0 0 24 24"><path d="m5 12 5 5L20 7" /></svg>
									{:else}
										<span class="cargo-dot"></span>
									{/if}
								</span>
								<span class="cargo-body">
									<span class="cargo-title-text">{item.title}</span>
									<span class="cargo-status">{item.status === "active" ? t("queue.statusActive") : item.status === "done" ? t("queue.statusDone") : statusText(item.status)}</span>
									{#if item.status === "active"}
										<span class="cargo-track" aria-hidden="true"><span class="cargo-track-fill" style="width: {Math.min(100, Math.max(0, item.percent))}%"></span></span>
									{/if}
								</span>
								{#if item.status === "active"}
									<span class="cargo-pct mono">{Math.floor(item.percent)}%</span>
								{/if}
							</li>
						{/each}
					</ul>
				{/if}
			</div>

			<p class="stats-line mono" aria-live="polite">
				{t("home.statsLine", { count: stats.downloads, bytes: formatBytes(stats.bytes) })}
			</p>
		</aside>
	</div>
</div>

<style>
	.home-inner {
		display: grid;
		grid-template-columns: minmax(0, 1.28fr) minmax(300px, 0.72fr);
		gap: 32px;
		align-items: start;
		padding-top: clamp(8px, 4vh, 32px);
	}

	.home-left {
		min-width: 0;
	}

	.home-hero {
		margin-bottom: 22px;
	}

	.headline {
		font-family: var(--font-display);
		font-weight: 800;
		letter-spacing: -0.035em;
		font-size: clamp(2.6rem, 6.4vw, 4rem);
		line-height: 0.95;
		display: flex;
		flex-direction: column;
	}

	.headline-line {
		display: block;
	}

	.headline-accent {
		font-style: italic;
		color: var(--accent-ink);
		position: relative;
		align-self: flex-start;
	}

	@keyframes underline-draw {
		from {
			transform: rotate(-0.5deg) scaleX(0);
		}
		to {
			transform: rotate(-0.5deg) scaleX(1);
		}
	}

	.headline-accent::after {
		content: "";
		position: absolute;
		left: 0.04em;
		right: 0.5em;
		bottom: -0.06em;
		height: 0.1em;
		border-radius: var(--r-pill);
		background: linear-gradient(90deg, var(--accent), var(--accent-strong));
		opacity: 0.85;
		transform: rotate(-0.5deg);
		transform-origin: left center;
		animation: underline-draw 0.7s var(--ease-out) 0.3s backwards;
	}

	.sub {
		color: var(--muted);
		max-width: 54ch;
		margin: 16px 0 0;
		font-size: 14.5px;
		line-height: 1.55;
	}

	.engine-banner {
		display: flex;
		align-items: center;
		gap: 12px;
		background: var(--warn-soft);
		border: 1px solid var(--warn);
		color: var(--warn);
		border-radius: var(--r-md);
		padding: 8px 10px 8px 14px;
		font-size: 12.5px;
		font-weight: 600;
		margin-bottom: 12px;
		justify-content: space-between;
	}

	.engine-banner-text {
		display: inline-flex;
		align-items: center;
		gap: 8px;
	}

	.engine-banner .engine-dot {
		background: var(--warn);
	}

	.dispatch {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}

	.getup {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 7px 7px 7px 11px;
		background: var(--card);
		border: 1px solid var(--border-strong);
		border-radius: var(--r-lg);
		box-shadow: var(--shadow-2);
		transition: border-color var(--dur-2) ease, box-shadow var(--dur-2) ease;
	}

	.getup:focus-within {
		border-color: var(--accent-line);
		box-shadow: 0 0 0 4px var(--accent-faint), var(--shadow-2);
		outline: 2px solid var(--focus);
		outline-offset: 2px;
	}

	.getup-mark {
		width: 32px;
		height: 32px;
		flex: none;
		border-radius: 9px;
		background: var(--accent-faint);
		color: var(--accent-ink);
		display: grid;
		place-items: center;
	}

	.getup-input {
		flex: 1;
		border: none;
		background: transparent;
		outline: none;
		color: var(--text);
		font-size: 16px;
		padding: 10px 0;
		min-width: 0;
		font-family: var(--font-body);
	}

	.getup-input::placeholder {
		color: var(--faint);
	}

	.fetch-btn {
		height: 40px;
		padding: 0 22px;
		border-radius: 10px;
		font-size: 13.5px;
		flex: none;
	}

	.dispatch-bar {
		display: flex;
		align-items: center;
		gap: 4px;
		flex-wrap: wrap;
		color: var(--muted);
	}

	.check-toggle {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		font-size: 12px;
		font-weight: 600;
		color: var(--muted);
		padding: 5px 9px 5px 5px;
		border-radius: var(--r-pill);
		cursor: pointer;
		transition: background var(--dur-1) ease, color var(--dur-1) ease;
	}

	.check-toggle:hover {
		color: var(--text);
		background: var(--card-2);
	}

	.dispatch-spacer {
		flex: 1;
		min-width: 8px;
	}

	.schedule-input {
		height: 30px;
		font-size: 12px;
	}

	.preset-select {
		height: 30px;
		font-size: 12px;
		max-width: 180px;
	}

	.hotkey-hint {
		margin: 2px 0 0;
		font-size: 11.5px;
		color: var(--muted);
		display: flex;
		align-items: center;
		gap: 3px;
		flex-wrap: wrap;
	}

	.advanced-panel {
		padding: 14px;
		display: flex;
		flex-wrap: wrap;
		gap: 12px;
		margin-top: 2px;
		align-items: flex-start;
	}

	.adv-field,
	.adv-check {
		display: inline-flex;
		flex-direction: column;
		gap: 4px;
		min-width: 140px;
		flex: 1;
		font-size: 12px;
		font-weight: 600;
		color: var(--muted);
	}

	.adv-check {
		flex-direction: row;
		align-items: center;
		min-height: 34px;
		color: var(--text);
	}

	.panel {
		padding: 16px;
		margin-top: 14px;
		display: flex;
		flex-direction: column;
		gap: 12px;
		animation: pop-in var(--dur-3) var(--ease-out) both;
	}

	.panel-title {
		font-weight: 650;
		margin: 0;
		font-size: 14px;
	}

	.error-panel {
		border-color: var(--bad);
	}

	.preview {
		display: flex;
		gap: 14px;
		align-items: center;
	}

	.preview-thumb {
		width: 150px;
		height: 94px;
		object-fit: cover;
		border-radius: var(--r-md);
		background: var(--card-2);
		flex: none;
		border: 1px solid var(--border-soft);
	}

	.preview-meta {
		min-width: 0;
	}

	.preview-title {
		margin: 0 0 5px;
		font-weight: 650;
		font-size: 14.5px;
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
	}

	.preview-sub {
		font-size: 12px;
		display: flex;
		gap: 6px;
		flex-wrap: wrap;
		align-items: center;
	}

	.quality-row {
		display: flex;
		gap: 6px;
		flex-wrap: wrap;
	}

	.playlist-block {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}

	.playlist-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		flex-wrap: wrap;
	}

	.playlist-actions {
		display: flex;
		gap: 4px;
	}

	.playlist-list {
		list-style: none;
		margin: 0;
		padding: 4px;
		display: flex;
		flex-direction: column;
		max-height: 240px;
		overflow-y: auto;
		border: 1px solid var(--border);
		border-radius: var(--r-md);
		background: var(--paper);
	}

	.playlist-entry {
		display: grid;
		grid-template-columns: 18px 36px 1fr;
		gap: 10px;
		align-items: center;
		padding: 7px 10px;
		font-size: 12.5px;
		cursor: pointer;
		border-radius: var(--r-sm);
	}

	.playlist-entry:hover {
		background: var(--card-2);
	}

	.playlist-index {
		color: var(--muted);
		font-size: 11px;
		text-align: right;
	}

	.playlist-entry-title {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.mode-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
	}

	.batch-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
	}

	.home-right {
		display: flex;
		flex-direction: column;
		gap: 12px;
		position: sticky;
		top: 0;
	}

	.cargo {
		padding: 16px;
	}

	.cargo-head {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 10px;
		margin-bottom: 8px;
	}

	.cargo-title {
		font-family: var(--font-display);
		font-size: 18px;
		font-weight: 800;
		letter-spacing: -0.01em;
	}

	.cargo-link {
		font-size: 11.5px;
		font-weight: 650;
		color: var(--accent-ink);
		text-decoration: none;
	}

	.cargo-link:hover {
		text-decoration: underline;
	}

	.cargo-list {
		list-style: none;
		margin: 0;
		padding: 0;
	}

	.cargo-item {
		display: grid;
		grid-template-columns: 20px 1fr auto;
		gap: 10px;
		align-items: center;
		padding: 10px 0;
		border-bottom: 1px solid var(--border-soft);
	}

	.cargo-item:last-child {
		border-bottom: none;
		padding-bottom: 2px;
	}

	.cargo-index {
		width: 20px;
		height: 20px;
		display: grid;
		place-items: center;
		border-radius: 50%;
		border: 1px solid var(--border);
		color: var(--muted);
	}

	.cargo-index.live {
		border-color: var(--accent-line);
		background: var(--accent-faint);
	}

	.cargo-index svg {
		width: 11px;
		height: 11px;
		stroke: var(--good);
		fill: none;
		stroke-width: 2.4;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	.cargo-dot {
		width: 5px;
		height: 5px;
		border-radius: 50%;
		background: var(--border-strong);
	}

	.cargo-pulse {
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--accent);
		box-shadow: 0 0 0 3px var(--accent-soft);
		animation: dot-pulse 1.6s ease-in-out infinite;
	}

	.cargo-body {
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.cargo-title-text {
		font-size: 12.5px;
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.cargo-status {
		font-size: 9.5px;
		font-weight: 700;
		letter-spacing: 0.08em;
		text-transform: uppercase;
		color: var(--muted);
	}

	.cargo-track {
		height: 3px;
		border-radius: var(--r-pill);
		background: var(--border-soft);
		overflow: hidden;
		margin-top: 4px;
	}

	.cargo-track-fill {
		display: block;
		height: 100%;
		background: var(--accent);
		border-radius: inherit;
		transition: width 0.4s var(--ease-out);
	}

	.cargo-pct {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--accent-ink);
	}

	.cargo-empty {
		font-size: 12px;
		margin: 6px 0 0;
	}

	.stats-line {
		font-size: 10.5px;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--muted);
		padding: 10px 2px 0;
		border-top: 1px dashed var(--border);
		margin: 2px 0 0;
	}

	@media (max-width: 960px) {
		.home-inner {
			grid-template-columns: 1fr;
			gap: 24px;
		}

		.home-right {
			position: static;
		}

		.headline {
			font-size: clamp(2.4rem, 12vw, 3.4rem);
		}
	}

	@media (max-width: 560px) {
		.getup {
			flex-wrap: wrap;
			padding: 8px;
		}

		.getup-input {
			min-width: 160px;
		}

		.fetch-btn {
			width: 100%;
		}

		.preview {
			flex-direction: column;
			align-items: flex-start;
		}

		.preview-thumb {
			width: 100%;
			height: auto;
			aspect-ratio: 16 / 9;
		}
	}
</style>
