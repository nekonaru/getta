<script lang="ts">
	import { onMount, tick } from "svelte";
	import { fly, fade } from "svelte/transition";
	import { flip } from "svelte/animate";
	import { toastStore, type Toast } from "#lib/stores/toast.svelte";
	import { settingsStore } from "#lib/stores/settings.svelte";
	import { t } from "#lib/i18n.svelte";

	// Static, trusted SVG icons. Never pass user input into these strings.
	const icons: Record<Toast["kind"], string> = {
		success:
			'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/></svg>',
		error:
			'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="m15 9-6 6"/><path d="m9 9 6 6"/></svg>',
		info:
			'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>',
		warning:
			'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg>',
	};

	const closeIcon =
		'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>';

	let regionEl = $state<HTMLDivElement | null>(null);
	let focusedToastId = $state<number | null>(null);
	let lastOutsideFocus: HTMLElement | null = null;
	let prevIds: number[] = [];
	let reduceMotion = $state(false);
	const supportsAriaNotify =
		typeof Element !== "undefined" && "ariaNotify" in Element.prototype;
	const announced = new Set<number>();

	onMount(() => {
		const query = window.matchMedia("(prefers-reduced-motion: reduce)");
		const update = () => {
			reduceMotion = query.matches;
		};
		update();
		query.addEventListener("change", update);
		return () => query.removeEventListener("change", update);
	});

	// Honor both the OS preference and the in-app accessibility setting.
	const motionReduced = $derived(
		reduceMotion || settingsStore.value?.reduce_motion === true,
	);

	function rememberFocus(event: FocusEvent) {
		const target = event.target;
		if (target instanceof HTMLElement && regionEl && !regionEl.contains(target)) {
			lastOutsideFocus = target;
		}
	}

	function restoreFocus(index: number) {
		void tick().then(() => {
			// During the outro transition a leaving toast is still in the
			// DOM, so only consider close buttons of toasts still in the store.
			const buttons = [
				...(regionEl?.querySelectorAll<HTMLElement>("[data-toast-close]") ?? []),
			].filter((el) =>
				toastStore.items.some((item) => item.id === Number(el.dataset.toastClose)),
			);
			const target = buttons[index] ?? buttons[index - 1];
			if (target) {
				target.focus();
			} else if (lastOutsideFocus?.isConnected) {
				lastOutsideFocus.focus();
			}
		});
	}

	function dismissToast(id: number) {
		toastStore.dismiss(id);
	}

	// When the focused toast disappears (manual dismiss, Escape, expiry, or
	// store eviction), move focus to the next remaining toast, then the
	// previous one, then back to wherever focus was before the region.
	$effect(() => {
		const ids = toastStore.items.map((item) => item.id);
		const id = focusedToastId;
		const index = id === null ? -1 : prevIds.indexOf(id);
		prevIds = ids;
		if (id === null || ids.includes(id)) return;
		focusedToastId = null;
		const active = document.activeElement;
		const onLeavingToast =
			active instanceof HTMLElement && active.dataset.toastClose === String(id);
		if (active && active !== document.body && !onLeavingToast) return;
		restoreFocus(Math.max(0, index));
	});

	// Announce new toasts through ariaNotify when the platform supports it.
	// Where it is missing, the per-toast live roles below do the announcing.
	$effect(() => {
		if (!supportsAriaNotify) return;
		for (const item of toastStore.items) {
			if (announced.has(item.id)) continue;
			const el = regionEl?.querySelector<HTMLElement>(`[data-toast-id="${item.id}"]`);
			if (!el) continue;
			const target = el as HTMLElement & {
				ariaNotify?: (
					message: string,
					options?: { priority?: "normal" | "high" },
				) => void;
			};
			try {
				target.ariaNotify?.(item.message, {
					priority: item.kind === "error" ? "high" : "normal",
				});
			} catch {
				// Announcement is best-effort; never let it break the region.
			}
			announced.add(item.id);
		}
		for (const id of [...announced]) {
			if (!toastStore.items.some((item) => item.id === id)) announced.delete(id);
		}
	});

	function onToastFocusIn(toast: Toast, event: FocusEvent) {
		toastStore.pause(toast.id, "focus");
		const target = event.target;
		if (target instanceof HTMLElement && target.dataset.toastClose !== undefined) {
			focusedToastId = toast.id;
		}
	}

	function onToastFocusOut(toast: Toast, event: FocusEvent) {
		toastStore.resume(toast.id, "focus");
		// If the toast is already gone from the store, this focusout comes
		// from DOM removal: keep focusedToastId so the $effect above can
		// restore focus. Only clear it when the user actually moved away.
		const stillPresent = toastStore.items.some((item) => item.id === toast.id);
		if (!stillPresent) return;
		const related = event.relatedTarget;
		if (!(related instanceof Node) || !regionEl?.contains(related)) {
			focusedToastId = null;
		}
	}

	function onKeydown(event: KeyboardEvent) {
		if (event.key !== "Escape" || event.repeat) return;
		const active = document.activeElement;
		if (!(active instanceof HTMLElement) || !regionEl?.contains(active)) return;
		const focusedId = Number(active.dataset.toastClose);
		if (Number.isInteger(focusedId)) {
			dismissToast(focusedId);
			return;
		}
		const last = toastStore.items[toastStore.items.length - 1];
		if (last) dismissToast(last.id);
	}
</script>

<svelte:window onkeydown={onKeydown} onfocusin={rememberFocus} />

<div class="toast-region" role="region" aria-label={t("toasts.label")} bind:this={regionEl}>
	{#each toastStore.items as toast (toast.id)}
		<div
			class="toast {toast.kind}"
			data-toast-id={toast.id}
			role={supportsAriaNotify
				? undefined
				: toast.kind === "error"
					? "alert"
					: "status"}
			in:fly={{ y: 12, opacity: 0, duration: motionReduced ? 0 : 200 }}
			out:fade={{ duration: motionReduced ? 0 : 150 }}
			animate:flip={{ duration: motionReduced ? 0 : 200 }}
			onmouseenter={() => toastStore.pause(toast.id, "hover")}
			onmouseleave={() => toastStore.resume(toast.id, "hover")}
			onfocusin={(event) => onToastFocusIn(toast, event)}
			onfocusout={(event) => onToastFocusOut(toast, event)}
		>
			<span class="toast-icon" aria-hidden="true">{@html icons[toast.kind]}</span>
			<span class="toast-message">{toast.message}</span>
			<button
				type="button"
				class="toast-close"
				data-toast-close={toast.id}
				aria-label={t("toasts.closeWithMessage", { message: toast.message })}
				onclick={() => dismissToast(toast.id)}
			>
				<span class="toast-close-icon" aria-hidden="true">{@html closeIcon}</span>
			</button>
		</div>
	{/each}
</div>
