<script lang="ts">
	import { onMount } from "svelte";
	import { api, type FollowChannel } from "#lib/api";
	import { toastStore } from "#lib/stores/toast.svelte";
	import { i18n, t } from "#lib/i18n.svelte";
	import { formatRelativeTime } from "#lib/format";
	import { downloadsStore } from "#lib/stores/downloads.svelte";

	let follows = $state<FollowChannel[]>([]);
	let loading = $state(true);
	let url = $state("");
	let busy = $state(false);
	let checking = $state<string | null>(null);
	let checkingAll = $state(false);
	let pendingAuto = $state<Set<string>>(new Set());

	onMount(refresh);

	async function refresh() {
		loading = true;
		try {
			follows = await api.followList();
		} catch (e) {
			toastStore.pushError(e);
		} finally {
			loading = false;
		}
	}

	const looksLikeUrl = (text: string) => /^https?:\/\/.+/i.test(text.trim());

	async function follow() {
		const target = url.trim();
		if (!looksLikeUrl(target) || busy) {
			if (!looksLikeUrl(target) && target.length > 0) {
				toastStore.push(t("follows.invalidUrl"), "error");
			}
			return;
		}
		busy = true;
		try {
			const added = await api.followAdd(target);
			url = "";
			follows = [...follows, added];
			toastStore.push(t("follows.added", { title: added.title }), "success");
		} catch (e) {
			toastStore.pushError(e);
		} finally {
			busy = false;
		}
	}

	async function checkNow(follow: FollowChannel) {
		checking = follow.id;
		try {
			const enqueued = await api.followCheckNow(follow.id);
			toastStore.push(
				enqueued > 0 ? t("follows.queued", { count: enqueued }) : t("follows.none")
			);
			follows = follows.map((f) =>
				f.id === follow.id ? { ...f, last_checked_at: Math.floor(Date.now() / 1000) } : f
			);
			void downloadsStore.refresh();
		} catch (e) {
			toastStore.pushError(e);
		} finally {
			checking = null;
		}
	}

	async function checkAll() {
		checkingAll = true;
		try {
			const count = await api.followCheckAll();
			toastStore.push(
				count > 0 ? t("follows.queued", { count }) : t("follows.none")
			);
			void downloadsStore.refresh();
			await refresh();
		} catch (e) {
			toastStore.pushError(e);
		} finally {
			checkingAll = false;
		}
	}

	async function toggleAuto(follow: FollowChannel) {
		if (pendingAuto.has(follow.id)) return;
		const next = !follow.auto_download;
		pendingAuto = new Set([...pendingAuto, follow.id]);
		try {
			await api.followSetAuto(follow.id, next);
			follows = follows.map((f) => (f.id === follow.id ? { ...f, auto_download: next } : f));
		} catch (e) {
			toastStore.pushError(e);
		} finally {
			const rest = new Set(pendingAuto);
			rest.delete(follow.id);
			pendingAuto = rest;
		}
	}

	async function removeFollow(follow: FollowChannel) {
		if (!window.confirm(t("follows.removeConfirm", { title: follow.title }))) return;
		try {
			await api.followRemove(follow.id);
			follows = follows.filter((f) => f.id !== follow.id);
		} catch (e) {
			toastStore.pushError(e);
		}
	}

	const relativeLabels = () => ({
		justNow: t("time.justNow"),
		minutesAgo: t("time.minutesAgo"),
		hoursAgo: t("time.hoursAgo"),
		daysAgo: t("time.daysAgo")
	});

	function checkedLabel(follow: FollowChannel): string {
		if (follow.last_checked_at == null) return t("follows.neverChecked");
		return t("follows.lastChecked", {
			time: formatRelativeTime(
				follow.last_checked_at,
				relativeLabels(),
				i18n.locale === "id" ? "id-ID" : "en-US",
			),
		});
	}
</script>

<div class="page">
	<div class="page-inner">
		<header class="page-head">
			<div class="page-head-text">
				<h1 class="page-title">{t("follows.title")}</h1>
				<p class="page-lead">{t("follows.kicker")}</p>
			</div>
			<span class="pill mono">{follows.length}</span>
		</header>

		<form class="follow-add card" onsubmit={(e) => { e.preventDefault(); void follow(); }}>
			<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 4v16M4 12h16" /></svg>
			<input
				class="follow-input"
				type="url"
				bind:value={url}
				placeholder={t("follows.placeholder")}
				aria-label={t("follows.placeholder")}
				spellcheck="false"
				autocapitalize="none"
				autocorrect="off"
			/>
			<button class="btn btn-accent" type="submit" disabled={busy || !url.trim()}>
				{#if busy}<span class="spinner"></span>{:else}{t("follows.add")}{/if}
			</button>
		</form>

		{#if follows.length > 0 && !loading}
			<div class="follows-toolbar">
				<button class="btn btn-sm btn-ghost" disabled={checkingAll} onclick={() => checkAll()}>
					{checkingAll ? t("follows.checkingAll") : t("follows.checkAll")}
				</button>
			</div>
		{/if}

		{#if loading}
			<div class="spinner" role="status"></div>
		{:else if follows.length === 0}
			<div class="empty-state">
				<svg viewBox="0 0 256 256" width="84" height="84" aria-hidden="true"><g fill="none" stroke="var(--accent-ink)" stroke-width="22" stroke-linecap="round" stroke-linejoin="round"><circle cx="128" cy="128" r="34"/><circle cx="128" cy="128" r="80" opacity="0.5"/><circle cx="128" cy="128" r="118" opacity="0.25"/></g></svg>
				<h2 class="empty-title">{t("follows.empty")}</h2>
				<p class="muted">{t("follows.emptyHint")}</p>
			</div>
		{:else}
			<ul class="follow-list">
				{#each follows as follow (follow.id)}
					<li class="follow-row card">
						<span class="follow-avatar" aria-hidden="true">{(follow.title || "?").slice(0, 1).toUpperCase()}</span>
						<div class="follow-meta">
							<p class="follow-title" title={follow.title}>{follow.title}</p>
							<a class="follow-url mono" href={follow.url} target="_blank" rel="noreferrer">{follow.url}</a>
							<p class="follow-checked muted mono">{checkedLabel(follow)}</p>
						</div>
						<div class="follow-actions">
							<label class="auto-toggle">
								<span class="auto-label muted">{t("follows.auto")}</span>
								<button class="switch" role="switch" aria-checked={follow.auto_download} aria-label={t("follows.auto")} disabled={pendingAuto.has(follow.id)} onclick={() => toggleAuto(follow)}></button>
							</label>
							<select class="input interval-select" aria-label={t("follows.interval")} value={follow.check_interval_secs ?? 21600} onchange={async (e) => {
								const select = e.currentTarget as HTMLSelectElement;
								const secs = Number(select.value);
								const previous = follow.check_interval_secs ?? 21600;
								try {
									await api.followSetInterval(follow.id, secs);
									follows = follows.map((f) => (f.id === follow.id ? { ...f, check_interval_secs: secs } : f));
								} catch (err) {
									select.value = String(previous);
									toastStore.pushError(err);
								}
							}}>
								<option value={900}>{t("follows.interval15m")}</option>
								<option value={3600}>{t("follows.interval1h")}</option>
								<option value={21600}>{t("follows.interval6h")}</option>
								<option value={86400}>{t("follows.interval1d")}</option>
							</select>
							<button class="btn btn-sm" disabled={checking === follow.id} onclick={() => checkNow(follow)}>
								{checking === follow.id ? t("follows.checking") : t("follows.checkNow")}
							</button>
							<button class="btn-icon danger" title={t("follows.remove")} aria-label={t("follows.remove")} onclick={() => removeFollow(follow)}><svg viewBox="0 0 24 24"><path d="M5 7h14M10 11v6M14 11v6M8 7l1-2h6l1 2" /></svg></button>
						</div>
					</li>
				{/each}
			</ul>
		{/if}
	</div>
</div>

<style>
	.follow-add {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 7px 7px 7px 14px;
		margin-bottom: 16px;
		border-radius: var(--r-lg);
		border-color: var(--border-strong);
		box-shadow: var(--shadow-2);
		transition: border-color var(--dur-2) ease, box-shadow var(--dur-2) ease;
	}

	.follow-add:focus-within {
		border-color: var(--accent-line);
		box-shadow: 0 0 0 4px var(--accent-faint), var(--shadow-2);
		outline: 2px solid var(--focus);
		outline-offset: 2px;
	}

	.follows-toolbar {
		display: flex;
		justify-content: flex-end;
		margin-bottom: 10px;
	}

	.follow-add svg {
		width: 18px;
		height: 18px;
		stroke: var(--accent-ink);
		fill: none;
		stroke-width: 2;
		stroke-linecap: round;
		flex: none;
	}

	.follow-input {
		flex: 1;
		min-width: 0;
		border: none;
		background: transparent;
		font: inherit;
		font-size: 14.5px;
		color: inherit;
		outline: none;
		padding: 8px 0;
	}

	.follow-input::placeholder {
		color: var(--faint);
	}

	.follow-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 8px;
	}

	.follow-row {
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 10px 12px;
		transition: border-color var(--dur-2) ease;
	}

	.follow-row:hover {
		border-color: var(--border-strong);
	}

	.follow-avatar {
		width: 44px;
		height: 44px;
		flex: none;
		border-radius: 12px;
		background: var(--accent-faint);
		border: 1px solid var(--accent-soft);
		display: grid;
		place-items: center;
		font-family: var(--font-display);
		font-weight: 800;
		font-size: 1.15rem;
		color: var(--accent-ink);
	}

	.follow-meta {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
		flex: 1;
	}

	.follow-title {
		margin: 0;
		font-weight: 650;
		font-size: 13.5px;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.follow-url {
		font-size: 10px;
		color: var(--muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		text-decoration: none;
	}

	.follow-url:hover {
		color: var(--text);
		text-decoration: underline;
	}

	.follow-checked {
		font-size: 9.5px;
		margin: 0;
	}

	.follow-actions {
		display: flex;
		align-items: center;
		gap: 8px;
		flex: none;
		padding-left: 10px;
		border-left: 1px solid var(--border-soft);
	}

	.auto-toggle {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	.auto-label {
		font-size: 10px;
		max-width: 130px;
		text-align: right;
		line-height: 1.3;
	}

	.interval-select {
		height: 28px;
		font-size: 12px;
		padding-top: 0;
		padding-bottom: 0;
	}

	@media (max-width: 720px) {
		.follow-row {
			flex-wrap: wrap;
		}

		.follow-actions {
			width: 100%;
			justify-content: flex-end;
			border-top: 1px solid var(--border-soft);
			border-left: none;
			padding-left: 0;
			padding-top: 10px;
		}

		.auto-label {
			max-width: none;
		}
	}
</style>
