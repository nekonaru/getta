<script lang="ts">
	import { onMount } from "svelte";
	import { api, type HistoryEntry, type QueueItemInfo } from "#lib/api";
	import { humanize } from "#lib/errors";
	import { downloadsStore } from "#lib/stores/downloads.svelte";
	import { settingsStore } from "#lib/stores/settings.svelte";
	import { toastStore } from "#lib/stores/toast.svelte";
	import { i18n, t } from "#lib/i18n.svelte";
	import { formatBytes, formatEta, formatRelativeTime, formatSpeed } from "#lib/format";
	import Sparkline from "#lib/components/Sparkline.svelte";
	import { flip } from "svelte/animate";

	type Tab = "queue" | "history";
	let tab = $state<Tab>("queue");
	let query = $state("");
	let groupFilter = $state("");
	let batchIds = $state<Set<number>>(new Set());
	let batchGroup = $state("");
	let batchPriority = $state(0);
	let dragId = $state<number | null>(null);
	let dropIndex = $state<number | null>(null);
	const reorderAllowed = $derived(query.trim().length === 0 && !groupFilter);
	// FLIP runs through WAAPI, so the CSS reduced-motion blocks cannot stop
	// it. Honor the OS preference here as well as the in-app setting.
	let osReduceMotion = $state(false);
	onMount(() => {
		const media = window.matchMedia("(prefers-reduced-motion: reduce)");
		const update = () => {
			osReduceMotion = media.matches;
		};
		update();
		media.addEventListener("change", update);
		return () => media.removeEventListener("change", update);
	});
	const flipMs = $derived(
		settingsStore.value?.reduce_motion || osReduceMotion ? 0 : 180,
	);

	function onDragStart(event: DragEvent, id: number) {
		dragId = id;
		if (event.dataTransfer) {
			event.dataTransfer.setData("text/plain", String(id));
			event.dataTransfer.effectAllowed = "move";
		}
	}

	function onDragEnd() {
		dragId = null;
		dropIndex = null;
	}

	async function onDrop(index: number) {
		const id = dragId;
		if (id == null) return;
		try {
			await api.moveItemTo(id, index);
		} catch (e) {
			toastStore.pushError(e);
		}
		dragId = null;
		dropIndex = null;
	}

	async function copySourceUrl(url: string) {
		try {
			await api.setClipboardText(url);
			toastStore.push(t("queue.urlCopied"), "success");
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	function toggleBatch(id: number) {
		const next = new Set(batchIds);
		if (next.has(id)) next.delete(id);
		else next.add(id);
		batchIds = next;
	}

	async function applyBatch() {
		try {
			const count = await api.batchQueueUpdate([...batchIds], batchPriority, batchGroup || null);
			toastStore.push(t("queue.batchApplied", { count }), "success");
			batchIds = new Set();
			await downloadsStore.refresh();
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	function runAction(action: () => Promise<unknown>): void {
		void action().catch((e) => {
			toastStore.pushError(e);
		});
	}

	async function retryFailed() {
		try {
			const count = await api.retryAllFailed();
			toastStore.push(t("queue.retryAllDone", { count }), "success");
			void downloadsStore.refresh();
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	const healthScore = (item: QueueItemInfo) => {
		let score = 100;
		if (item.status === "error") score -= 50;
		if (item.retryable) score -= 10;
		if (item.status === "active" && item.speed_bps === 0) score -= 20;
		if (item.total_bytes && item.downloaded_bytes > item.total_bytes) score -= 30;
		return Math.max(0, Math.min(100, score));
	};

	const formatSchedule = (at: number) =>
		new Date(at * 1000).toLocaleString(settingsStore.value?.language === "id" ? "id-ID" : "en-US", {
			month: "short",
			day: "numeric",
			hour: "2-digit",
			minute: "2-digit"
		});

	const relativeLabels = () => ({
		justNow: t("time.justNow"),
		minutesAgo: t("time.minutesAgo"),
		hoursAgo: t("time.hoursAgo"),
		daysAgo: t("time.daysAgo")
	});

	const matchesQuery = (item: QueueItemInfo) => {
		if (groupFilter && item.group_id !== groupFilter) return false;
		const needle = query.trim().toLowerCase();
		if (!needle) return true;
		return (
			item.title.toLowerCase().includes(needle) ||
			item.url.toLowerCase().includes(needle) ||
			item.platform.toLowerCase().includes(needle) ||
			(item.group_id ?? "").toLowerCase().includes(needle)
		);
	};

	const groups = $derived(
		[...new Set(downloadsStore.items.map((i) => i.group_id).filter((g): g is string => !!g))].sort()
	);

	const queueStats = $derived.by(() => {
		const items = downloadsStore.items;
		return {
			active: items.filter((i) => i.status === "active").length,
			queued: items.filter((i) => i.status === "queued").length,
			done: items.filter((i) => i.status === "done").length,
			failed: items.filter((i) => i.status === "error").length,
			bytes: items.reduce((sum, i) => sum + i.downloaded_bytes, 0)
		};
	});

	const transit = $derived(
		[...downloadsStore.items]
			.filter((i) => i.status === "active" || i.status === "paused")
			.filter(matchesQuery)
			.sort((a, b) => {
				const rank = (s: QueueItemInfo["status"]) => (s === "active" ? 0 : 1);
				const diff = rank(a.status) - rank(b.status);
				return diff !== 0 ? diff : b.id - a.id;
			})
	);
	const queued = $derived(
		// Keep the backend order: drag reordering writes into this order.
		[...downloadsStore.items].filter((i) => i.status === "queued").filter(matchesQuery)
	);
	const delivered = $derived(
		[...downloadsStore.items].filter((i) => i.status === "done").filter(matchesQuery).sort((a, b) => b.id - a.id)
	);
	const failed = $derived(
		[...downloadsStore.items].filter((i) => i.status === "error").filter(matchesQuery).sort((a, b) => b.id - a.id)
	);

	const aggregate = $derived.by(() => {
		const activeItems = [...downloadsStore.items].filter((i) => i.status === "active");
		if (activeItems.length === 0) return null;
		const speed = activeItems.reduce((sum, i) => sum + i.speed_bps, 0);
		const etas = activeItems.map((i) => i.eta_seconds).filter((v): v is number => v != null);
		const percentages = activeItems.map((i) => i.percent);
		// Prefer byte-accurate math when every active item knows its size.
		const bytesKnown = activeItems.every((i) => (i.total_bytes ?? 0) > 0 && i.downloaded_bytes != null);
		let percent: number;
		if (bytesKnown) {
			const total = activeItems.reduce((sum, i) => sum + (i.total_bytes ?? 0), 0);
			const done = activeItems.reduce((sum, i) => sum + i.downloaded_bytes, 0);
			percent = total > 0 ? (done / total) * 100 : 0;
		} else {
			percent = percentages.reduce((sum, p) => sum + p, 0) / percentages.length;
		}
		const eta = etas.length ? Math.max(...etas) : null;
		return { speed, eta, percent: Math.min(100, Math.max(0, percent)), count: activeItems.length };
	});

	const history = $derived(downloadsStore.history);

	const sections = $derived([
		{ id: "transit", label: () => t("queue.sectionTransit"), list: transit },
		{ id: "queued", label: () => t("queue.sectionQueued"), list: queued },
		{ id: "delivered", label: () => t("queue.sectionDelivered"), list: delivered },
		{ id: "failed", label: () => t("queue.sectionFailed"), list: failed }
	]);

	async function reveal(path: string | null) {
		if (!path) return;
		try {
			await api.revealInFolder(path);
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function removeItem(item: QueueItemInfo, deleteFile: boolean) {
		try {
			await api.removeDownload(item.id, deleteFile);
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function confirmRemoveFile(item: QueueItemInfo) {
		if (!window.confirm(t("queue.confirmRemoveFile", { title: item.title }))) return;
		await removeItem(item, true);
	}

	async function clearFinished() {
		if (!window.confirm(t("queue.clearFinishedConfirm"))) return;
		try {
			await api.clearFinished();
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function exportQueueFile() {
		try {
			const { save } = await import("@tauri-apps/plugin-dialog");
			const path = await save({
				defaultPath: "getta-queue.json",
				filters: [{ name: "JSON", extensions: ["json"] }]
			});
			if (!path) return;
			await api.exportQueue(path);
			toastStore.push(t("queue.queueExported"), "success");
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function importQueueFile() {
		try {
			const { open } = await import("@tauri-apps/plugin-dialog");
			const picked = await open({
				multiple: false,
				directory: false,
				filters: [{ name: "JSON", extensions: ["json"] }]
			});
			if (typeof picked !== "string") return;
			if (!window.confirm(t("queue.importQueueConfirm"))) return;
			const count = await api.importQueue(picked);
			toastStore.push(t("queue.queueImported", { count }), "success");
			void downloadsStore.refresh();
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function exportHistory(format: "csv" | "json") {
		try {
			const { save } = await import("@tauri-apps/plugin-dialog");
			const path = await save({
				defaultPath: format === "csv" ? "getta-history.csv" : "getta-history.json",
				filters: [
					format === "csv"
						? { name: "CSV", extensions: ["csv"] }
						: { name: "JSON", extensions: ["json"] }
				]
			});
			if (!path) return;
			if (format === "csv") {
				await api.exportHistoryCsv(path);
			} else {
				await api.exportHistoryJson(path);
			}
			toastStore.push(t("queue.exportCsvDone"), "success");
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function clearHistory() {
		if (!window.confirm(t("queue.clearHistoryConfirm"))) return;
		try {
			await api.historyClear();
			await downloadsStore.loadHistory(true);
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function redownload(entry: HistoryEntry) {
		try {
			await api.startDownload({
				url: entry.url,
				download_mode: entry.download_mode ?? "auto",
				quality: entry.quality ?? "best",
				format_id: null,
				playlist_items: null,
				output_dir: null
			});
			tab = "queue";
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	async function switchTab(next: Tab) {
		tab = next;
		if (next === "history") await downloadsStore.loadHistory(true);
	}

	function statusLabel(item: QueueItemInfo): string {
		switch (item.status) {
			case "queued":
				return t("queue.statusQueued");
			case "active":
				return t("queue.statusActive");
			case "paused":
				return t("queue.statusPaused");
			case "done":
				return t("queue.statusDone");
			case "error":
				return t("queue.statusError");
		}
	}

	function platformInitial(platform: string): string {
		return (platform || "?").slice(0, 1).toUpperCase();
	}
</script>

<div class="page">
	<div class="page-inner">
		<header class="page-head">
			<div class="page-head-text">
				<h1 class="page-title">{t("queue.title")}</h1>
				<p class="page-lead">{t("queue.kicker")}</p>
			</div>
			<div class="head-actions">
				<label class="speed-label" for="speed-limit">{t("queue.speedLimit")}</label>
				<select
					id="speed-limit"
					class="input limit-select"
					value={String(settingsStore.value?.speed_limit_mbps ?? 0)}
					onchange={(e) =>
						settingsStore.update({
							speed_limit_mbps: Number((e.currentTarget as HTMLSelectElement).value)
						})}
				>
					<option value="0">{t("queue.unlimited")}</option>
					{#each [1, 2, 5, 10] as mbps (mbps)}
						<option value={String(mbps)}>{mbps} MB/s</option>
					{/each}
				</select>
				{#if tab === "queue"}
					{#if downloadsStore.failedCount > 0}
						<button class="btn btn-sm btn-ghost" onclick={retryFailed}>{t("queue.retryAllFailed", { count: downloadsStore.failedCount })}</button>
					{/if}
					<button class="btn btn-sm btn-ghost" onclick={exportQueueFile}>{t("queue.exportQueue")}</button>
					<button class="btn btn-sm btn-ghost" onclick={importQueueFile}>{t("queue.importQueue")}</button>
					<button class="btn btn-sm btn-ghost" onclick={clearFinished}>{t("queue.clearFinished")}</button>
				{:else}
					<button class="btn btn-sm btn-ghost" onclick={() => exportHistory("csv")}>{t("queue.exportCsv")}</button>
					<button class="btn btn-sm btn-ghost" onclick={() => exportHistory("json")}>{t("queue.exportJson")}</button>
					<button class="btn btn-sm btn-ghost" onclick={clearHistory}>{t("queue.clearHistory")}</button>
				{/if}
			</div>
		</header>

		<div class="segmented tabs" role="tablist">
			<button role="tab" aria-selected={tab === "queue"} onclick={() => switchTab("queue")}>
				{t("queue.tabQueue")}
				{#if downloadsStore.items.length}<span class="tab-count">{downloadsStore.items.length}</span>{/if}
			</button>
			<button role="tab" aria-selected={tab === "history"} onclick={() => switchTab("history")}>
				{t("queue.tabHistory")}
				{#if downloadsStore.history.length}<span class="tab-count">{downloadsStore.history.length}</span>{/if}
			</button>
		</div>

		{#if tab === "queue"}
		<div class="queue-search-row">
			<input
				class="input queue-search"
				type="search"
				bind:value={query}
				placeholder={t("queue.search")}
				aria-label={t("queue.search")}
				spellcheck="false"
			/>
			{#if groups.length > 0}
				<select class="input queue-group" bind:value={groupFilter} aria-label={t("queue.groupFilter")}>
					<option value="">{t("queue.allGroups")}</option>
					{#each groups as group (group)}<option value={group}>{group}</option>{/each}
				</select>
			{/if}
			<span class="pill mono queue-stats">{queueStats.active} / {queueStats.queued} / {queueStats.done} / {queueStats.failed} · {formatBytes(queueStats.bytes)}</span>
			{#if batchIds.size > 0}
				<input class="input batch-group" bind:value={batchGroup} placeholder={t("queue.batchGroup")} aria-label={t("queue.batchGroup")} />
				<select class="input batch-priority" bind:value={batchPriority} aria-label={t("queue.batchPriority")}>
					<option value={-1}>{t("home.priorityLow")}</option>
					<option value={0}>{t("home.priorityNormal")}</option>
					<option value={1}>{t("home.priorityHigh")}</option>
					<option value={2}>{t("home.priorityImmediate")}</option>
				</select>
				<button class="btn btn-sm btn-accent" onclick={applyBatch}>{t("queue.batchApply", { count: batchIds.size })}</button>
				<button class="btn btn-sm btn-ghost" onclick={() => (batchIds = new Set())}>{t("library.cancel")}</button>
			{/if}
			{#if query.trim()}
				<span class="pill mono queue-search-count">{transit.length + queued.length + delivered.length + failed.length}</span>
				<button class="btn btn-sm btn-ghost" onclick={() => (query = "")}>{t("library.dismiss")}</button>
			{/if}
		</div>
		{/if}

		{#if tab === "queue"}
			{#if aggregate}
				{@const agg = aggregate}
				<div class="aggregate card" aria-live="polite">
					<span class="aggregate-pct mono">{Math.round(agg.percent)}<span class="aggregate-sign">%</span></span>
					<div class="aggregate-body">
						<span class="aggregate-line">{t("queue.aggLine", { active: agg.count, speed: formatSpeed(agg.speed), eta: agg.eta != null ? formatEta(agg.eta) : "…" })}</span>
						<div class="progress aggregate-bar" role="progressbar" aria-valuenow={Math.round(agg.percent)} aria-valuemin="0" aria-valuemax="100">
							<div class="progress-fill progress-sheen" style="width: {agg.percent}%"></div>
						</div>
					</div>
				</div>
			{/if}

			{#if downloadsStore.items.length === 0}
				<div class="empty-state">
					<svg viewBox="0 0 256 256" width="88" height="88" aria-hidden="true"><g fill="none" stroke="var(--accent-ink)" stroke-width="24" stroke-linecap="round" stroke-linejoin="round"><circle cx="81" cy="85" r="45"/><path d="M128 40 V152 Q128 189 91 189 Q62 189 50 163"/></g><path fill="var(--accent)" d="M88 194 Q184 190 228 92 L238 118 Q198 226 88 222 Z"/></svg>
					<h2 class="empty-title">{t("queue.empty")}</h2>
					<p class="muted">{t("queue.emptyHint")}</p>
					<a class="btn btn-accent" href="/">{t("queue.emptyCta")}</a>
				</div>
			{:else if transit.length + queued.length + delivered.length + failed.length === 0}
				<div class="empty-state">
					<h2 class="empty-title">{t("queue.noMatches")}</h2>
					<button class="btn btn-sm btn-ghost" onclick={() => (query = "")}>{t("library.dismiss")}</button>
				</div>
			{:else}
				{#each sections as section (section.id)}
					{#if section.list.length > 0}
						<section class="manifest-section">
							<div class="section-head">
								<h2 class="section-label">{section.label()}</h2>
								<span class="section-count mono">{section.list.length}</span>
							</div>
							<div class="manifest card">
								{#each section.list as item, dragIndex (item.id)}
									<div class="manifest-entry" animate:flip={{ duration: flipMs }} class:is-active={item.status === "active"} class:is-drop-target={section.id === "queued" && dropIndex === dragIndex} class:can-reorder={section.id === "queued" && reorderAllowed} role="listitem"
										ondragover={(e) => { if (section.id === "queued" && reorderAllowed) { e.preventDefault(); dropIndex = dragIndex; } }}
										ondragleave={() => { if (section.id === "queued") dropIndex = null; }}
										ondrop={(e) => { if (section.id === "queued" && reorderAllowed) { e.preventDefault(); void onDrop(dragIndex); } }}
									>
										<div class="row-main">
											{#if section.id === "queued" && reorderAllowed}
												<span
													class="drag-handle"
													role="button"
													tabindex="0"
													aria-label={t("queue.reorder")}
													title={t("queue.reorder")}
													draggable="true"
													ondragstart={(e) => onDragStart(e, item.id)}
													ondragend={onDragEnd}
													onkeydown={(e) => {
												if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
												e.preventDefault();
												if (e.key === "ArrowUp" && dragIndex > 0) runAction(() => api.moveItemTo(item.id, dragIndex - 1));
												else if (e.key === "ArrowDown") runAction(() => api.moveItemTo(item.id, Math.min(dragIndex + 1, section.list.length - 1)));
											}}
												><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 5h6M9 12h6M9 19h6" /></svg></span>
											{/if}
											<div class="thumb" aria-hidden="true">
												{#if item.thumbnail_url}
													<img src={item.thumbnail_url} alt="" referrerpolicy="no-referrer" loading="lazy" />
												{:else}
													<span>{platformInitial(item.platform)}</span>
												{/if}
											</div>
											<div class="row-body">
												<div class="row-top">
													<p class="row-title" title={item.title}>{item.title}</p>
													<span class="state state-{item.status}"><span class="state-dot"></span>{statusLabel(item)}</span>
												</div>
												<div class="row-meta muted">
													<span class="mono">{item.platform}</span>
													{#if item.total_bytes || item.downloaded_bytes > 0}<span>· {formatBytes(item.downloaded_bytes)}{#if item.total_bytes} / {formatBytes(item.total_bytes)}{/if}</span>{/if}
													{#if item.status === "active" && item.speed_bps > 0}<span class="mono">· {formatSpeed(item.speed_bps)}</span>{/if}
													{#if item.status === "active" && item.eta_seconds != null}<span>· {t("queue.eta", { time: formatEta(item.eta_seconds) })}</span>{/if}
									{#if (item.status === "active" || item.status === "queued") && item.phase && item.phase !== "downloading"}<span class="phase-chip mono">{item.phase}</span>{/if}
									{#if item.status === "queued" && item.scheduled_at}<span class="phase-chip mono">{t("queue.scheduledFor", { time: formatSchedule(item.scheduled_at) })}</span>{/if}
									{#if (item.priority ?? 0) > 0}<span class="phase-chip mono">{t("queue.priority")}: {item.priority}</span>{/if}
									{#if item.group_id}<span class="phase-chip mono">{item.group_id}</span>{/if}
									{#if healthScore(item) < 100}<span class="phase-chip mono" title={t("queue.healthHint")}>{t("queue.health")}: {healthScore(item)}</span>{/if}
												</div>
												{#if item.error_message}
													<div class="error-box">{item.error_message}</div>
												{/if}
											</div>
											<div class="row-side">
												{#if item.status === "active"}
													<span class="percent-big mono">{Math.floor(item.percent)}<span class="percent-sign">%</span></span>
													<Sparkline samples={downloadsStore.speedHistory.get(item.id) ?? []} />
												{:else if item.status === "paused"}
													<span class="percent-big mono">{Math.floor(item.percent)}<span class="percent-sign">%</span></span>
												{/if}
											</div>
											<div class="row-actions">
													<input type="checkbox" class="batch-check" checked={batchIds.has(item.id)} aria-label={t("queue.batchSelect")} onchange={() => toggleBatch(item.id)} />
												<button class="btn-icon" title={t("queue.copyUrl")} aria-label={t("queue.copyUrl")} onclick={() => copySourceUrl(item.url)}><svg viewBox="0 0 24 24"><rect x="9" y="9" width="11" height="11" rx="2" /><path d="M5 15V5a2 2 0 0 1 2-2h8" /></svg></button>
												{#if item.status === "active"}
													<button class="btn-icon" title={t("queue.pause")} aria-label={t("queue.pause")} onclick={() => runAction(() => api.pauseDownload(item.id))}><svg viewBox="0 0 24 24"><path d="M9 5v14M15 5v14" /></svg></button>
													<button class="btn-icon" title={t("queue.cancel")} aria-label={t("queue.cancel")} onclick={() => runAction(() => api.cancelDownload(item.id))}><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18" /></svg></button>
												{:else if item.status === "paused"}
													<button class="btn-icon" title={t("queue.resume")} aria-label={t("queue.resume")} onclick={() => runAction(() => api.resumeDownload(item.id))}><svg viewBox="0 0 24 24"><path d="M8 5l12 7-12 7z" /></svg></button>
													<button class="btn-icon" title={t("queue.cancel")} aria-label={t("queue.cancel")} onclick={() => runAction(() => api.cancelDownload(item.id))}><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18" /></svg></button>
												{:else if item.status === "queued"}
													{#if item.scheduled_at}
														<button class="btn-icon" title={t("queue.cancelSchedule")} aria-label={t("queue.cancelSchedule")} onclick={() => runAction(() => api.clearSchedule(item.id))}><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" /><path d="M8 12h8" /></svg></button>
													{/if}
													<button class="btn-icon" title={t("queue.moveUp")} aria-label={t("queue.moveUp")} onclick={() => runAction(() => api.moveItem(item.id, -1))}><svg viewBox="0 0 24 24"><path d="M12 19V5" /><path d="m6 11 6-6 6 6" /></svg></button>
													<button class="btn-icon" title={t("queue.moveDown")} aria-label={t("queue.moveDown")} onclick={() => runAction(() => api.moveItem(item.id, 1))}><svg viewBox="0 0 24 24"><path d="M12 5v14" /><path d="m18 13-6 6-6-6" /></svg></button>
													<button class="btn-icon" title={t("queue.cancel")} aria-label={t("queue.cancel")} onclick={() => runAction(() => api.cancelDownload(item.id))}><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18" /></svg></button>
												{:else if item.status === "done"}
													<button class="btn-icon" title={t("queue.reveal")} aria-label={t("queue.reveal")} onclick={() => reveal(item.file_path)}><svg viewBox="0 0 24 24"><path d="M4 8V6a2 2 0 0 1 2-2h4l2 2.5h6a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z" /></svg></button>
													<button class="btn-icon" title={t("queue.remove")} aria-label={t("queue.remove")} onclick={() => removeItem(item, false)}><svg viewBox="0 0 24 24"><path d="M5 7h14M10 11v6M14 11v6M8 7l1-2h6l1 2" /></svg></button>
													<button class="btn-icon danger" title={t("queue.removeFile")} aria-label={t("queue.removeFile")} onclick={() => confirmRemoveFile(item)}><svg viewBox="0 0 24 24"><path d="M4 7h16M9 7V5h6v2M6 7l1.5 13a2 2 0 0 0 2 1.8h5a2 2 0 0 0 2-1.8L18 7" /></svg></button>
												{:else if item.status === "error"}
													{#if item.retryable}
														<button class="btn-icon" title={t("queue.retry")} aria-label={t("queue.retry")} onclick={() => runAction(() => api.retryDownload(item.id))}><svg viewBox="0 0 24 24"><path d="M3 12a9 9 0 1 0 2.6-6.4L3 8" /><path d="M3 3v5h5" /></svg></button>
													{/if}
													<button class="btn-icon" title={t("queue.remove")} aria-label={t("queue.remove")} onclick={() => removeItem(item, false)}><svg viewBox="0 0 24 24"><path d="M5 7h14M10 11v6M14 11v6M8 7l1-2h6l1 2" /></svg></button>
												{/if}
											</div>
										</div>
										{#if item.status === "active" || item.status === "paused"}
											<div class="progress" class:indeterminate={item.percent <= 0.1}><div class="progress-fill" class:progress-sheen={item.status === "active" && item.percent > 0.1} style="width: {Math.min(100, Math.max(0, item.percent))}%"></div></div>
										{/if}
									</div>
								{/each}
							</div>
						</section>
					{/if}
				{/each}
			{/if}
		{:else}
			{#if history.length === 0}
				<div class="empty-state">
					<p class="muted">{t("queue.historyEmpty")}</p>
				</div>
			{:else}
				<div class="manifest card">
					{#each history as entry (entry.id)}
						<div class="manifest-entry">
							<div class="row-main">
								<div class="thumb" aria-hidden="true">
									{#if entry.thumbnail_url}
										<img src={entry.thumbnail_url} alt="" referrerpolicy="no-referrer" loading="lazy" />
									{:else}
										<span>{platformInitial(entry.platform)}</span>
									{/if}
								</div>
								<div class="row-body">
									<div class="row-top">
										<p class="row-title" title={entry.title}>{entry.title}</p>
										<span class="state {entry.success ? 'state-done' : 'state-error'}">{entry.success ? t("queue.statusDone") : t("queue.statusError")}</span>
									</div>
									<div class="row-meta muted">
										<span class="mono">{entry.platform}</span>
										{#if entry.file_size_bytes}<span>· {formatBytes(entry.file_size_bytes)}</span>{/if}
										<span>· {formatRelativeTime(entry.completed_at, relativeLabels(), i18n.locale === "id" ? "id-ID" : "en-US")}</span>
									</div>
								</div>
								<div class="row-actions">
									<button class="btn-icon" title={t("queue.redownload")} aria-label={t("queue.redownload")} onclick={() => redownload(entry)}><svg viewBox="0 0 24 24"><path d="M3 12a9 9 0 1 0 2.6-6.4L3 8" /><path d="M3 3v5h5" /></svg></button>
									<button class="btn-icon" title={t("queue.reveal")} aria-label={t("queue.reveal")} onclick={() => reveal(entry.file_path)}><svg viewBox="0 0 24 24"><path d="M4 8V6a2 2 0 0 1 2-2h4l2 2.5h6a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z" /></svg></button>
								</div>
							</div>
						</div>
					{/each}
				</div>
			{/if}
		{/if}
	</div>
</div>

<style>
	.head-actions {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-wrap: wrap;
	}

	.speed-label {
		font-size: 10.5px;
		font-weight: 700;
		letter-spacing: 0.1em;
		text-transform: uppercase;
		color: var(--muted);
	}

	.limit-select {
		width: auto;
		height: 28px;
		padding: 0 26px 0 9px;
		font-size: 12px;
	}

	.tabs {
		margin-bottom: 12px;
	}

	.tab-count {
		margin-left: 6px;
		font-family: var(--font-mono);
		font-size: 10px;
		background: var(--border-soft);
		border-radius: var(--r-pill);
		padding: 0 5px;
		font-variant-numeric: tabular-nums;
	}

	.queue-search-row {
		display: flex;
		align-items: center;
		gap: 8px;
		margin-bottom: 12px;
		flex-wrap: wrap;
	}

	.queue-search {
		flex: 1;
		max-width: 360px;
		height: 32px;
	}

	.queue-stats {
		font-variant-numeric: tabular-nums;
	}

	.queue-search-count {
		color: var(--muted);
	}

	.aggregate {
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 12px 14px;
		margin-bottom: 16px;
		border-color: var(--accent-line);
		background: linear-gradient(180deg, var(--accent-faint), transparent 80%), var(--card);
	}

	.aggregate-pct {
		font-size: 26px;
		font-weight: 500;
		line-height: 1;
		letter-spacing: -0.02em;
		color: var(--accent-ink);
		font-variant-numeric: tabular-nums;
	}

	.aggregate-sign {
		font-size: 12px;
		color: var(--muted);
		margin-left: 1px;
	}

	.aggregate-body {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 7px;
	}

	.aggregate-line {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--muted);
	}

	.aggregate-bar {
		height: 5px;
	}

	.manifest-section + .manifest-section {
		margin-top: 24px;
	}

	.section-head {
		display: flex;
		align-items: baseline;
		gap: 8px;
		padding: 0 4px 8px;
	}

	.section-label {
		font-size: 10.5px;
		font-weight: 700;
		letter-spacing: 0.12em;
		text-transform: uppercase;
		color: var(--muted);
	}

	.section-count {
		font-family: var(--font-mono);
		font-size: 10.5px;
		color: var(--faint);
		font-variant-numeric: tabular-nums;
	}

	.manifest {
		overflow: hidden;
	}

	.manifest-entry {
		padding: 12px 14px 0;
		border-bottom: 1px solid var(--border-soft);
		transition: background var(--dur-2) ease, box-shadow var(--dur-2) ease;
		position: relative;
	}

	.manifest-entry.can-reorder {
		padding-left: 36px;
	}

	.manifest-entry:last-child {
		border-bottom: none;
	}

	.manifest-entry.is-active {
		background: var(--accent-faint);
	}

	.manifest-entry.is-drop-target {
		outline: 2px dashed var(--accent-ink);
		outline-offset: -4px;
		border-radius: var(--r-md);
	}

	.drag-handle {
		display: grid;
		place-items: center;
		position: absolute;
		left: 6px;
		top: 50%;
		transform: translateY(-50%);
		width: 22px;
		height: 30px;
		color: var(--muted);
		cursor: grab;
		user-select: none;
		border: none;
		background: transparent;
		padding: 0;
		border-radius: var(--r-sm);
	}

	.drag-handle:hover {
		color: var(--accent-ink);
		background: var(--card-2);
	}

	.drag-handle:active {
		cursor: grabbing;
	}

	.drag-handle svg {
		width: 14px;
		height: 14px;
		fill: none;
		stroke: currentColor;
		stroke-width: 2;
		stroke-linecap: round;
	}

	.row-main {
		display: grid;
		grid-template-columns: 84px minmax(0, 1fr) auto auto;
		gap: 12px;
		align-items: center;
	}

	.thumb {
		grid-column: 1;
		width: 84px;
		height: 58px;
		background: var(--card-2);
		border: 1px solid var(--border-soft);
		border-radius: var(--r-md);
		overflow: hidden;
		display: grid;
		place-items: center;
		font-family: var(--font-display);
		font-weight: 800;
		font-size: 1.2rem;
		color: var(--muted);
	}

	.thumb img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}

	.row-body {
		grid-column: 2;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 3px;
	}

	.row-top {
		display: flex;
		align-items: baseline;
		gap: 10px;
		justify-content: space-between;
	}

	.row-title {
		margin: 0;
		font-weight: 620;
		font-size: 13px;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.row-meta {
		font-size: 11px;
		display: flex;
		gap: 4px;
		flex-wrap: wrap;
		align-items: center;
	}

	.phase-chip {
		font-family: var(--font-mono);
		font-size: 9px;
		color: var(--accent-ink);
		background: var(--accent-soft);
		border-radius: 3px;
		padding: 1px 5px;
		text-transform: uppercase;
		letter-spacing: 0.05em;
	}

	.state {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		font-size: 9px;
		font-weight: 700;
		letter-spacing: 0.1em;
		text-transform: uppercase;
		flex: none;
	}

	.state-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: currentColor;
	}

	.state-active {
		color: var(--accent-ink);
	}

	.state-active .state-dot {
		animation: dot-pulse 1.6s ease-in-out infinite;
	}

	.state-queued {
		color: var(--muted);
	}

	.state-paused {
		color: var(--warn);
	}

	.state-done {
		color: var(--good);
	}

	.state-error {
		color: var(--bad);
	}

	.error-box {
		font-size: 11.5px;
		color: var(--bad);
		margin-top: 2px;
	}

	.row-side {
		grid-column: 3;
		display: flex;
		flex-direction: column;
		align-items: flex-end;
		gap: 4px;
		min-width: 120px;
	}

	.percent-big {
		font-size: 22px;
		font-weight: 500;
		line-height: 1;
		font-variant-numeric: tabular-nums;
	}

	.percent-sign {
		font-size: 11px;
		color: var(--muted);
	}

	.row-actions {
		grid-column: 4;
		display: flex;
		gap: 0;
	}

	.batch-check {
		margin-right: 4px;
	}

	.manifest-entry .progress {
		margin: 10px -14px 0;
		height: 3px;
		border-radius: 0;
	}

	.manifest-entry.can-reorder .progress {
		margin-left: -36px;
	}

	@media (max-width: 760px) {
		.row-main {
			grid-template-columns: 64px minmax(0, 1fr);
			grid-template-areas:
				"thumb body"
				"side actions";
			row-gap: 8px;
		}

		.drag-handle {
			display: none;
		}

		.thumb {
			grid-area: thumb;
			width: 64px;
			height: 52px;
		}

		.row-body {
			grid-area: body;
		}

		.row-side {
			grid-area: side;
			align-items: flex-start;
			flex-direction: row;
			gap: 12px;
			min-width: 0;
		}

		.row-actions {
			grid-area: actions;
			justify-self: end;
		}
	}
</style>
