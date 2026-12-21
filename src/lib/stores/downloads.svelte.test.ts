// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("#lib/api", () => ({ api: {}, onQueueChanged: vi.fn() }));
vi.mock("#lib/stores/settings.svelte", () => ({ settingsStore: { value: null } }));
vi.mock("#lib/stores/toast.svelte", () => ({ toastStore: { push: vi.fn() } }));
vi.mock("#lib/i18n.svelte", () => ({ t: (key: string) => key }));
vi.mock("@tauri-apps/plugin-notification", () => ({
	isPermissionGranted: vi.fn(),
	requestPermission: vi.fn(),
	sendNotification: vi.fn()
}));

import { readStats } from "./downloads.svelte";

beforeEach(() => {
	localStorage.clear();
});

describe("readStats", () => {
	it("returns zeros when nothing is stored", () => {
		expect(readStats()).toEqual({ downloads: 0, bytes: 0 });
	});

	it("reads stored counters", () => {
		localStorage.setItem("getta.stats", JSON.stringify({ downloads: 3, bytes: 42 }));
		expect(readStats()).toEqual({ downloads: 3, bytes: 42 });
	});

	it("falls back to zeros on corrupt data", () => {
		localStorage.setItem("getta.stats", "{not json");
		expect(readStats()).toEqual({ downloads: 0, bytes: 0 });
	});
});
