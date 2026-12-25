<script lang="ts">
	import { onMount, type Snippet } from "svelte";
	import "@fontsource-variable/fraunces";
	import "@fontsource-variable/work-sans";
	import "@fontsource/ibm-plex-mono/400.css";
	import "@fontsource/ibm-plex-mono/500.css";
	import "../app.css";

	import { listen } from "@tauri-apps/api/event";

	import { page } from "$app/state";
	import { openExternal } from "#lib/external";
	import Toaster from "#lib/components/Toaster.svelte";
	import CommandPalette from "#lib/components/CommandPalette.svelte";
	import Onboarding from "#lib/components/Onboarding.svelte";
	import RecoveryDialog from "#lib/components/RecoveryDialog.svelte";
	import LogoMark from "#lib/components/LogoMark.svelte";
	import { settingsStore } from "#lib/stores/settings.svelte";
	import { downloadsStore } from "#lib/stores/downloads.svelte";
	import { toastStore } from "#lib/stores/toast.svelte";
	import { enqueueFromClipboardText } from "#lib/enqueue";
	import { t } from "#lib/i18n.svelte";
	import { api } from "#lib/api";
	import { onOpenUrl, getCurrent } from "@tauri-apps/plugin-deep-link";
	import pkg from "../../package.json";

	let { children }: { children: Snippet } = $props();

	let engineReady = $state<boolean | null>(null);
	let dragDepth = $state(0);
	const compact = $derived(settingsStore.value?.compact_mode === true);
	const theme = $derived(settingsStore.value?.theme ?? "system");

	function cycleTheme() {
		const next = theme === "system" ? "light" : theme === "light" ? "dark" : "system";
		void settingsStore.update({ theme: next }).catch(() => {});
	}

	function openPalette() {
		window.dispatchEvent(new CustomEvent("getta:open-palette"));
	}

	function onDragEnter(event: DragEvent) {
		event.preventDefault();
		dragDepth += 1;
	}

	function onDragOver(event: DragEvent) {
		event.preventDefault();
		if (event.dataTransfer) event.dataTransfer.dropEffect = "copy";
	}

	function onDragLeave(event: DragEvent) {
		event.preventDefault();
		dragDepth = Math.max(0, dragDepth - 1);
	}

	async function onDrop(event: DragEvent) {
		event.preventDefault();
		dragDepth = 0;
			const text =
			event.dataTransfer?.getData("text/uri-list") ||
			event.dataTransfer?.getData("text/plain") ||
			"";
		// A dropped URI list can carry several links. Extract each one so none
		// are silently dropped.
		const tokens = text
			.split(/[\r\n]+/)
			.flatMap((line) => line.split(/\s+/))
			.map((token) => token.trim())
			.filter((token) => /^(https?:\/\/|magnet:|p2p:)/i.test(token));
		for (const token of tokens) await enqueueFromClipboardText(token);
	}

	const nav = [
		{ href: "/", key: "home", index: "01" },
		{ href: "/queue", key: "queue", index: "02" },
		{ href: "/follows", key: "follows", index: "03" },
		{ href: "/library", key: "library", index: "04" },
		{ href: "/tools", key: "tools", index: "05" },
		{ href: "/settings", key: "settings", index: "06" }
	] as const;

	const activeCount = $derived(downloadsStore.activeCount + downloadsStore.queuedCount);
	const hasFailed = $derived(downloadsStore.failedCount > 0);
	const modKey = typeof navigator !== "undefined" && /Mac/i.test(navigator.userAgent) ? "⌘" : "Ctrl";

	onMount(() => {
		void settingsStore.load();
		void downloadsStore.start();
		void api.engineStatus().then((engine) => (engineReady = engine.ytdlp.found)).catch(() => (engineReady = false));
		void api.takePendingLinks().then((urls) => {
			for (const url of urls) void handleDeepUrl(url).catch(() => {});
		}).catch(() => {});
		void api.takePendingVerbs().then((verbs) => {
			for (const verb of verbs) {
				const action = verb === "pause" ? api.pauseAll() : api.resumeAll();
				void action.then(() => downloadsStore.refresh()).catch((e) => {
					toastStore.pushError(e);
				});
			}
		}).catch(() => {});

		const handledDeep = new Map<string, number>();
		const handleEnqueue = async (raw: string, key = raw) => {
			const now = Date.now();
			for (const [k, at] of handledDeep) {
				if (now - at > 2500) handledDeep.delete(k);
			}
			if (handledDeep.has(key)) return;
			handledDeep.set(key, now);
			await enqueueFromClipboardText(raw);
		};
		const handleDeepUrl = async (raw: string) => {
			// Only getta:// links are percent-encoded. Decoding a plain URL
			// would turn %26 or %3F inside its query into different characters.
			if (!raw.startsWith("getta://")) {
				await handleEnqueue(raw);
				return;
			}
			const stripped = raw.replace(/^getta:\/\//, "");
			let decoded = stripped;
			try {
				decoded = decodeURIComponent(stripped);
			} catch {
				/* keep the raw text */
			}
			// Any web page can navigate to the registered getta:// scheme, so
			// a link that arrives from the OS asks before it joins the queue.
			if (!window.confirm(t("layout.deepLinkConfirm", { url: decoded }))) return;
			await handleEnqueue(decoded);
		};

		// CmdOrCtrl+Shift+D is registered on the Rust side and arrives as an event.
		const unlistenGlobalShortcut = listen("global-download-requested", async () => {
			try {
				const text = await api.getClipboardText();
				await handleEnqueue(text);
			} catch (e) {
				const detail = e instanceof Error ? e.message : String(e);
				toastStore.push(detail || t("enqueue.emptyClipboard"), "error");
			}
		});

		// Second-instance deep links forward here as an event.
		const unlistenDeepLinkRequest = listen<string>("deep-link-request", (event) => {
			void handleDeepUrl(event.payload).catch(() => {});
		});
		const unlistenEngineBroken = listen("engine-broken", () => {
			toastStore.push(t("layout.engineBroken"), "error");
		});
		const handleCli = (action: () => Promise<void>) => {
			void action().then(() => downloadsStore.refresh()).catch((e) => {
				toastStore.pushError(e);
			});
		};
		const unlistenCliPause = listen("cli-pause", () => handleCli(api.pauseAll));
		const unlistenCliResume = listen("cli-resume", () => handleCli(api.resumeAll));

		// getta://<url> links land here from the OS.
		void getCurrent().then((urls) => {
			for (const url of urls ?? []) void handleDeepUrl(url).catch(() => {});
		}).catch(() => {});
		const unlisten = onOpenUrl(async (urls) => {
			for (const url of urls) {
				try {
					await handleDeepUrl(url);
				} catch {
					/* one bad link must not abort the rest of the batch */
				}
			}
		});

		return () => {
			void unlistenGlobalShortcut.then((fn) => fn?.()).catch(() => {});
			void unlistenDeepLinkRequest.then((fn) => fn?.()).catch(() => {});
			void unlistenEngineBroken.then((fn) => fn?.()).catch(() => {});
			void unlistenCliPause.then((fn) => fn?.()).catch(() => {});
			void unlistenCliResume.then((fn) => fn?.()).catch(() => {});
			void unlisten.then((fn) => fn?.()).catch(() => {});
		};
	});
</script>

{#snippet navIcon(key: string)}
	{#if key === "home"}
		<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 11.2 12 4l8 7.2V20h-5.4v-5.6H9.4V20H4z" /></svg>
	{:else if key === "queue"}
		<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h16M4 12h16M4 18h9" /><circle cx="18" cy="18" r="2" /></svg>
	{:else if key === "follows"}
		<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="2.2" /><path d="M7.8 7.8a6 6 0 0 0 0 8.4M16.2 7.8a6 6 0 0 1 0 8.4M5 5a10 10 0 0 0 0 14M19 5a10 10 0 0 1 0 14" /></svg>
	{:else if key === "library"}
		<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 7h18v13H3zM3 4h18v3H3zM9.5 12h5" /></svg>
	{:else if key === "tools"}
		<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h7M16 7h4M4 17h4M13 17h7" /><circle cx="13.5" cy="7" r="2.2" /><circle cx="8.5" cy="17" r="2.2" /></svg>
	{:else}
		<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1" /></svg>
	{/if}
{/snippet}

<div class="app-shell" class:drop-active={dragDepth > 0} class:compact-shell={compact} role="group" aria-label={t("layout.dropHint")} ondragenter={onDragEnter} ondragover={onDragOver} ondragleave={onDragLeave} ondrop={onDrop}>
	<aside class="sidebar">
		<a class="wordmark" href="/">
			<span class="wordmark-tile"><LogoMark size={22} /></span>
			<span class="wordmark-text">
				<span class="wordmark-name">getta</span>
				<span class="wordmark-meta">{t("layout.tagline")}</span>
			</span>
		</a>

		<button class="palette-trigger" onclick={openPalette} aria-label={t("palette.placeholder")}>
			<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="6.5" /><path d="m16 16 4 4" /></svg>
			<span>{t("palette.placeholder")}</span>
			<kbd class="kbd">{modKey} K</kbd>
		</button>

		<nav aria-label={t("layout.mainNav")}>
			{#each nav as item (item.href)}
				<a class="nav-item" href={item.href} aria-current={page.url.pathname === item.href ? "page" : undefined}>
					<span class="nav-icon">{@render navIcon(item.key)}</span>
					<span class="nav-label">{t(`nav.${item.key}`)}</span>
					{#if item.key === "queue" && activeCount > 0}
						<span class="nav-count" class:failed={hasFailed}>{activeCount > 99 ? "99+" : activeCount}</span>
					{/if}
				</a>
			{/each}
		</nav>

		<div class="sidebar-foot">
			<a class="engine-chip" class:engine-ready={engineReady === true} class:engine-checking={engineReady === null} href="/settings" style="text-decoration:none">
				<span class="engine-dot"></span>
				<span>{engineReady === null ? t("home.engineChecking") : engineReady ? t("layout.engineReady") : t("home.engineMissing")}</span>
			</a>
			<div class="sidebar-links">
				<button class="sidebar-link" onclick={() => settingsStore.update({ compact_mode: !compact })}>{compact ? t("layout.normalMode") : t("layout.focusMode")}</button>
				<button class="sidebar-link" onclick={() => openExternal("https://github.com/nekonaru/getta")}>GitHub</button>
				<a class="sidebar-link" href="/support">{t("nav.support")}</a>
				<a class="sidebar-link" href="/about">v{pkg.version}</a>
				<button class="sidebar-link icon-only" onclick={cycleTheme} aria-label={t("settings.theme")} title={t("settings.theme")}>
					{#if theme === "light"}
						<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M19.1 4.9l-1.4 1.4M6.3 17.7l-1.4 1.4" /></svg>
					{:else if theme === "dark"}
						<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5Z" /></svg>
					{:else}
						<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8" /><path d="M12 4v16" /><path d="M12 4a8 8 0 0 1 0 16Z" fill="currentColor" /></svg>
					{/if}
				</button>
			</div>
		</div>
	</aside>

	<main class="content">
		{@render children()}
	</main>

	<nav class="bottom-bar" aria-label={t("layout.mainNav")}>
		{#each nav as item (item.href)}
			<a class="nav-item" href={item.href} aria-current={page.url.pathname === item.href ? "page" : undefined} aria-label={t(`nav.${item.key}`)}>
				<span class="nav-icon">{@render navIcon(item.key)}</span>
				<span class="nav-label">{t(`nav.${item.key}`)}</span>
				{#if item.key === "queue" && activeCount > 0}
					<span class="nav-count" class:failed={hasFailed}>{activeCount > 99 ? "99+" : activeCount}</span>
				{/if}
			</a>
		{/each}
	</nav>

	{#if dragDepth > 0}
		<div class="drop-overlay" aria-hidden="true">
			<div class="drop-card">
				<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 16V4m0 0L7 9m5-5 5 5M5 16v3a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-3" /></svg>
				<span>{t("layout.dropHint")}</span>
			</div>
		</div>
	{/if}
</div>

<CommandPalette />
<Onboarding />
<RecoveryDialog />
<Toaster />
