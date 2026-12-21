// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";

const settingsGet = vi.fn();
const settingsUpdate = vi.fn();
const settingsReset = vi.fn();

vi.mock("#lib/api", () => ({
	api: {
		settingsGet: () => settingsGet(),
		settingsUpdate: (patch: unknown) => settingsUpdate(patch),
		settingsReset: () => settingsReset()
	}
}));

import { i18n } from "#lib/i18n.svelte";
import { settingsStore } from "./settings.svelte";

function sample(overrides: Record<string, unknown> = {}) {
	return {
		theme: "dark",
		language: "id",
		reduce_motion: true,
		compact_mode: false,
		accent: "#123456",
		...overrides
	};
}

beforeEach(() => {
	vi.clearAllMocks();
	settingsStore.value = null;
	settingsStore.error = null;
	settingsStore.loading = false;
	localStorage.clear();
	delete document.documentElement.dataset.theme;
	delete document.documentElement.dataset.reduceMotion;
	delete document.documentElement.dataset.compact;
	document.documentElement.style.removeProperty("--accent");
	i18n.locale = "en";
});

describe("settingsStore", () => {
	it("loads settings and applies the appearance", async () => {
		settingsGet.mockResolvedValue(sample());
		await settingsStore.load();

		expect(settingsStore.value?.theme).toBe("dark");
		expect(settingsStore.error).toBeNull();
		expect(settingsStore.loading).toBe(false);
		expect(document.documentElement.dataset.theme).toBe("dark");
		expect(document.documentElement.dataset.reduceMotion).toBe("true");
		expect(localStorage.getItem("getta.theme")).toBe("dark");
		expect(i18n.locale).toBe("id");
	});

	it("records a load failure without throwing", async () => {
		settingsGet.mockRejectedValue(new Error("backend down"));
		await settingsStore.load();

		expect(settingsStore.error).toBe("backend down");
		expect(settingsStore.loading).toBe(false);
	});

	it("updates through the API and rethrows on failure", async () => {
		settingsUpdate.mockResolvedValue(sample({ theme: "light" }));
		await settingsStore.update({ theme: "light" });
		expect(settingsStore.value?.theme).toBe("light");

		settingsUpdate.mockRejectedValue(new Error("save failed"));
		await expect(settingsStore.update({ theme: "dark" })).rejects.toThrow("save failed");
		expect(settingsStore.error).toBe("save failed");
	});

	it("resets to the backend defaults", async () => {
		settingsReset.mockResolvedValue(sample({ theme: "system", language: "en" }));
		await settingsStore.reset();
		expect(settingsStore.value?.theme).toBe("system");
		expect(document.documentElement.dataset.theme).toBe("system");
		expect(i18n.locale).toBe("en");
	});
});
