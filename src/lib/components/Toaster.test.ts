// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { toastStore } from "#lib/stores/toast.svelte";
import Toaster from "./Toaster.svelte";

// jsdom has no Web Animations API; Svelte transitions call these.
// Stub them as instantly finished so transitions settle immediately.
// Svelte assigns animation.onfinish and waits for it, so the fake fires
// any assigned callback on a microtask (unless cancelled first).
if (!Element.prototype.getAnimations) {
	Element.prototype.getAnimations = () => [];
}
if (!Element.prototype.animate) {
	Element.prototype.animate = (() => {
		let onfinish: (() => void) | null = null;
		return {
			finished: Promise.resolve(),
			cancel: () => {
				onfinish = null;
			},
			finish: () => {
				if (onfinish) queueMicrotask(onfinish);
			},
			playState: "finished",
			currentTime: 0,
			set onfinish(callback: (() => void) | null) {
				onfinish = callback;
				if (callback) queueMicrotask(callback);
			},
			get onfinish() {
				return onfinish;
			},
		};
	}) as unknown as typeof Element.prototype.animate;
}

Object.defineProperty(window, "matchMedia", {
	writable: true,
	value: (query: string) => ({
		matches: false,
		media: query,
		onchange: null,
		addEventListener: vi.fn(),
		removeEventListener: vi.fn(),
		addListener: vi.fn(),
		removeListener: vi.fn(),
		dispatchEvent: vi.fn(() => false),
	}),
});

function resetStore(): void {
	for (const item of [...toastStore.items]) {
		toastStore.dismiss(item.id);
	}
	toastStore.clearHistory();
}

beforeEach(() => {
	resetStore();
});

afterEach(() => {
	cleanup();
	resetStore();
});

describe("Toaster", () => {
	it("renders a labelled region with no toasts initially", () => {
		render(Toaster);
		expect(screen.getByRole("region", { name: "Notifications" })).toBeTruthy();
		expect(screen.queryByRole("status")).toBeNull();
		expect(screen.queryByRole("alert")).toBeNull();
	});

	it("renders success toasts as status and errors as alert", () => {
		toastStore.push("Profile saved", "success");
		toastStore.push("Something failed", "error");
		render(Toaster);
		expect(screen.getByRole("status").textContent).toContain("Profile saved");
		expect(screen.getByRole("alert").textContent).toContain("Something failed");
	});

	it("labels the close button with its message and dismisses on click", async () => {
		toastStore.push("Saved profile", "success");
		render(Toaster);
		const button = screen.getByRole("button", {
			name: "Close notification: Saved profile",
		});
		await fireEvent.click(button);
		expect(toastStore.items).toHaveLength(0);
		await vi.waitFor(() => {
			expect(screen.queryByText("Saved profile")).toBeNull();
		});
	});

	it("ignores Escape while focus is outside the region", async () => {
		toastStore.push("Stay here", "info");
		render(Toaster);
		expect(screen.getByText("Stay here")).toBeTruthy();
		await fireEvent.keyDown(window, { key: "Escape" });
		expect(toastStore.items).toHaveLength(1);
	});

	it("announces via ariaNotify when the platform supports it", async () => {
		const notify = vi.fn();
		Object.defineProperty(Element.prototype, "ariaNotify", {
			configurable: true,
			value: notify,
		});
		try {
			toastStore.push("Boom happened", "error");
			render(Toaster);
			await vi.waitFor(() => {
				expect(notify).toHaveBeenCalledWith("Boom happened", { priority: "high" });
			});
			// The live role is suppressed because ariaNotify takes over.
			expect(screen.queryByRole("alert")).toBeNull();
			expect(screen.getByText("Boom happened")).toBeTruthy();
			toastStore.push("Saved fine", "success");
			await vi.waitFor(() => {
				expect(notify).toHaveBeenCalledWith("Saved fine", { priority: "normal" });
			});
		} finally {
			delete (Element.prototype as unknown as Record<string, unknown>).ariaNotify;
		}
	});

	it("Escape on a focused close button dismisses it and moves focus to the next toast", async () => {
		toastStore.push("First toast", "success");
		toastStore.push("Second toast", "success");
		render(Toaster);
		const buttons = screen.getAllByRole("button");
		buttons[1].focus();
		expect(document.activeElement).toBe(buttons[1]);
		await fireEvent.keyDown(window, { key: "Escape" });
		expect(toastStore.items.map((t) => t.message)).toEqual(["First toast"]);
		await vi.waitFor(() => {
			expect(document.activeElement).toBe(buttons[0]);
		});
	});
});
