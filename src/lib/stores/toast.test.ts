import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { toastStore } from "#lib/stores/toast.svelte";

function dismissAll(): void {
	for (const item of [...toastStore.items]) {
		toastStore.dismiss(item.id);
	}
}

beforeEach(() => {
	vi.useFakeTimers();
});

afterEach(() => {
	dismissAll();
	vi.useRealTimers();
});

describe("toastStore", () => {
	it("auto-dismisses info toasts after 4500ms", () => {
		toastStore.push("hello");
		expect(toastStore.items).toHaveLength(1);
		vi.advanceTimersByTime(4499);
		expect(toastStore.items).toHaveLength(1);
		vi.advanceTimersByTime(1);
		expect(toastStore.items).toHaveLength(0);
	});

	it("auto-dismisses error toasts after 8000ms", () => {
		toastStore.push("boom", "error");
		vi.advanceTimersByTime(7999);
		expect(toastStore.items).toHaveLength(1);
		vi.advanceTimersByTime(1);
		expect(toastStore.items).toHaveLength(0);
	});

	it("restarts the timer instead of stacking a duplicate message", () => {
		const first = toastStore.push("same", "info");
		vi.advanceTimersByTime(4000);
		const second = toastStore.push("same", "info");
		expect(second).toBe(first);
		expect(toastStore.items).toHaveLength(1);
		vi.advanceTimersByTime(4000);
		expect(toastStore.items).toHaveLength(1);
		vi.advanceTimersByTime(500);
		expect(toastStore.items).toHaveLength(0);
	});

	it("pause holds dismissal and resume restarts the countdown", () => {
		const id = toastStore.push("hold");
		vi.advanceTimersByTime(1000);
		toastStore.pause(id, "hover");
		vi.advanceTimersByTime(10000);
		expect(toastStore.items).toHaveLength(1);
		toastStore.resume(id, "hover");
		vi.advanceTimersByTime(3499);
		expect(toastStore.items).toHaveLength(1);
		vi.advanceTimersByTime(1);
		expect(toastStore.items).toHaveLength(0);
	});

	it("pausing twice for the same reason does not corrupt the remaining time", () => {
		const id = toastStore.push("hold twice");
		vi.advanceTimersByTime(1000);
		toastStore.pause(id, "hover");
		toastStore.pause(id, "hover");
		toastStore.resume(id, "hover");
		vi.advanceTimersByTime(3499);
		expect(toastStore.items).toHaveLength(1);
		vi.advanceTimersByTime(1);
		expect(toastStore.items).toHaveLength(0);
	});

	it("hover and focus pauses are independent", () => {
		const id = toastStore.push("both");
		vi.advanceTimersByTime(1000);
		toastStore.pause(id, "hover");
		toastStore.pause(id, "focus");
		toastStore.resume(id, "hover");
		vi.advanceTimersByTime(10000);
		expect(toastStore.items).toHaveLength(1);
		toastStore.resume(id, "focus");
		vi.advanceTimersByTime(3499);
		expect(toastStore.items).toHaveLength(1);
		vi.advanceTimersByTime(1);
		expect(toastStore.items).toHaveLength(0);
	});

	it("a duplicate push while paused stays paused with a fresh duration", () => {
		const id = toastStore.push("again");
		vi.advanceTimersByTime(4000);
		toastStore.pause(id, "focus");
		const dup = toastStore.push("again");
		expect(dup).toBe(id);
		vi.advanceTimersByTime(10000);
		expect(toastStore.items).toHaveLength(1);
		toastStore.resume(id, "focus");
		vi.advanceTimersByTime(4499);
		expect(toastStore.items).toHaveLength(1);
		vi.advanceTimersByTime(1);
		expect(toastStore.items).toHaveLength(0);
	});

	it("keeps at most 3 toasts and drops the oldest", () => {
		toastStore.push("m0");
		toastStore.push("m1");
		toastStore.push("m2");
		toastStore.push("m3");
		expect(toastStore.items.map((t) => t.message)).toEqual(["m1", "m2", "m3"]);
	});

	it("evicting a paused toast removes its timer entry", () => {
		const old = toastStore.push("old");
		toastStore.pause(old, "hover");
		toastStore.push("a");
		toastStore.push("b");
		toastStore.push("c");
		expect(toastStore.items.map((t) => t.message)).toEqual(["a", "b", "c"]);
		toastStore.resume(old, "hover");
		expect(vi.getTimerCount()).toBe(3);
	});

	it("resuming twice arms only one timer", () => {
		const id = toastStore.push("once");
		toastStore.pause(id, "hover");
		toastStore.resume(id, "hover");
		toastStore.resume(id, "hover");
		expect(vi.getTimerCount()).toBe(1);
		vi.advanceTimersByTime(4500);
		expect(toastStore.items).toHaveLength(0);
	});

	it("pause and resume on a dismissed id are harmless no-ops", () => {
		const id = toastStore.push("gone");
		toastStore.dismiss(id);
		toastStore.pause(id, "hover");
		toastStore.resume(id, "hover");
		expect(toastStore.items).toHaveLength(0);
		expect(vi.getTimerCount()).toBe(0);
	});

	it("dismissing one toast clears its timer", () => {
		const id = toastStore.push("bye");
		toastStore.dismiss(id);
		expect(toastStore.items).toHaveLength(0);
		vi.advanceTimersByTime(10000);
		expect(toastStore.items).toHaveLength(0);
	});
});
