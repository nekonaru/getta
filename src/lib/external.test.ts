// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ openUrl: vi.fn() }));

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: mocks.openUrl }));

import { openExternal } from "./external";

beforeEach(() => {
	vi.clearAllMocks();
	vi.spyOn(window, "open").mockImplementation(() => null);
	vi.spyOn(console, "debug").mockImplementation(() => {});
});

describe("openExternal", () => {
	it("uses the opener plugin when available", async () => {
		mocks.openUrl.mockResolvedValue(undefined);
		await openExternal("https://example.com");
		expect(mocks.openUrl).toHaveBeenCalledWith("https://example.com");
		expect(window.open).not.toHaveBeenCalled();
	});

	it("falls back to window.open without opener", async () => {
		mocks.openUrl.mockRejectedValue(new Error("no plugin"));
		await openExternal("https://example.com");
		expect(window.open).toHaveBeenCalledWith(
			"https://example.com",
			"_blank",
			"noopener,noreferrer"
		);
	});
});
