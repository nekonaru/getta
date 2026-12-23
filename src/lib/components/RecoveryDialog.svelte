<script lang="ts">
	import { onMount } from "svelte";
	import { api, type RecoveryEntry } from "#lib/api";
	import { toastStore } from "#lib/stores/toast.svelte";
	import { downloadsStore } from "#lib/stores/downloads.svelte";
	import { t } from "#lib/i18n.svelte";
	import { modalStore } from "#lib/stores/modal.svelte";
	import { trapTabKeydown } from "#lib/focus-trap";

	let items = $state<RecoveryEntry[]>([]);
	let open = $state(false);
	let busy = $state(false);
	let dialogEl = $state<HTMLDivElement | null>(null);

	onMount(async () => {
		try {
			items = await api.getRecoveryItems();
			if (items.length > 0) open = true;
		} catch {
			items = [];
		}
	});

	$effect(() => {
		if (open) dialogEl?.focus();
	});

	async function restore() {
		busy = true;
		try {
			const restored = await api.restoreRecovery();
			toastStore.push(`${t("queue.statusQueued")}: ${restored}`);
			items = [];
			open = false;
			void downloadsStore.refresh();
		} catch (e) {
			toastStore.pushError(e);
		} finally {
			busy = false;
		}
	}

	$effect(() => {
		if (open) modalStore.push("recovery");
		else modalStore.pop("recovery");
	});

	async function dismiss() {
		try {
			await api.dismissRecovery();
		} catch (e) {
			toastStore.pushError(e);
			return;
		}
		open = false;
	}
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape" && open && !busy && modalStore.isTop("recovery")) void dismiss(); }} />

{#if open}
	<div bind:this={dialogEl} class="veil" role="dialog" aria-modal="true" aria-label={t("recovery.title")} tabindex="-1" onkeydown={(e) => trapTabKeydown(dialogEl, e)}>
		<div class="modal">
			<h2 class="dialog-title">{t("recovery.title")}</h2>
			<p class="dialog-body">{t("recovery.body")}</p>
			<div class="recovery-list">
				{#each items as item (item.id)}
					<p class="recovery-item mono" title={item.url}>{item.title}</p>
				{/each}
			</div>
			<div class="dialog-foot">
				<button class="btn btn-ghost btn-sm" onclick={dismiss} disabled={busy}>{t("recovery.dismiss")}</button>
				<button class="btn btn-accent" onclick={restore} disabled={busy}>{t("recovery.restore")}</button>
			</div>
		</div>
	</div>
{/if}

<style>
	.dialog-title {
		font-family: var(--font-display);
		font-weight: 800;
		font-size: 1.4rem;
		letter-spacing: -0.02em;
	}

	.dialog-body {
		color: var(--muted);
		margin: 6px 0 14px;
		font-size: 13px;
	}

	.dialog-foot {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		margin-top: 16px;
	}

	.recovery-list {
		display: flex;
		flex-direction: column;
		gap: 6px;
		max-height: 160px;
		overflow-y: auto;
		border: 1px solid var(--border);
		border-radius: var(--r-sm);
		padding: 10px 12px;
		background: var(--paper);
	}

	.recovery-item {
		font-size: 11px;
		margin: 0;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		color: var(--muted);
	}
</style>
