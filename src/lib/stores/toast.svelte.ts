export interface Toast {
	id: number;
	message: string;
	kind: "info" | "error" | "success" | "warning";
}

export type ToastPauseReason = "hover" | "focus";

export interface ToastHistoryEntry {
	id: number;
	message: string;
	kind: Toast["kind"];
	endedAt: number;
}

const HISTORY_LIMIT = 20;

interface TimerEntry {
	handle: ReturnType<typeof setTimeout>;
	startedAt: number;
	remaining: number;
	duration: number;
	reasons: Set<ToastPauseReason>;
}

class ToastStore {
	items = $state<Toast[]>([]);
	history = $state<ToastHistoryEntry[]>([]);
	private nextId = 1;
	private timers = new Map<number, TimerEntry>();

	push(message: string, kind: Toast["kind"] = "info"): number {
		const existing = this.items.find((t) => t.message === message && t.kind === kind);
		if (existing) {
			this.restart(existing.id);
			return existing.id;
		}
		const evicted = this.items.slice(0, Math.max(0, this.items.length - 2));
		for (const item of evicted) {
			this.dismiss(item.id);
		}
		const id = this.nextId++;
		this.items = [...this.items, { id, message, kind }];
		const ttl = kind === "error" ? 8000 : 4500;
		this.timers.set(id, {
			handle: setTimeout(() => this.dismiss(id), ttl),
			startedAt: Date.now(),
			remaining: ttl,
			duration: ttl,
			reasons: new Set(),
		});
		return id;
	}

	pushError(error: unknown): number {
		return this.push(error instanceof Error ? error.message : String(error), "error");
	}

	dismiss(id: number): void {
		const item = this.items.find((t) => t.id === id);
		const timer = this.timers.get(id);
		if (timer) clearTimeout(timer.handle);
		this.timers.delete(id);
		this.items = this.items.filter((t) => t.id !== id);
		if (item) {
			const entry: ToastHistoryEntry = {
				...item,
				endedAt: Math.floor(Date.now() / 1000),
			};
			this.history = [entry, ...this.history].slice(0, HISTORY_LIMIT);
		}
	}

	clearHistory(): void {
		this.history = [];
	}

	pause(id: number, reason: ToastPauseReason): void {
		const entry = this.timers.get(id);
		if (!entry || entry.reasons.has(reason)) return;
		if (entry.reasons.size === 0) {
			clearTimeout(entry.handle);
			entry.remaining = Math.max(0, entry.remaining - (Date.now() - entry.startedAt));
		}
		entry.reasons.add(reason);
	}

	resume(id: number, reason: ToastPauseReason): void {
		const entry = this.timers.get(id);
		if (!entry || !entry.reasons.has(reason)) return;
		entry.reasons.delete(reason);
		if (entry.reasons.size > 0) return;
		if (entry.remaining <= 0) {
			this.dismiss(id);
			return;
		}
		entry.startedAt = Date.now();
		entry.handle = setTimeout(() => this.dismiss(id), entry.remaining);
	}

	private restart(id: number): void {
		const entry = this.timers.get(id);
		if (!entry) return;
		clearTimeout(entry.handle);
		entry.remaining = entry.duration;
		if (entry.reasons.size === 0) {
			entry.startedAt = Date.now();
			entry.handle = setTimeout(() => this.dismiss(id), entry.duration);
		}
	}
}

export const toastStore = new ToastStore();
