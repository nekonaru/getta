import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
	startDownload: vi.fn(),
	open: vi.fn(),
	push: vi.fn(),
	pushError: vi.fn(),
	settings: {
		value: null as null | { always_ask_path: boolean; video_quality: string }
	}
}));

vi.mock("#lib/api", () => ({ api: { startDownload: mocks.startDownload } }));
vi.mock("#lib/stores/settings.svelte", () => ({ settingsStore: mocks.settings }));
vi.mock("#lib/stores/toast.svelte", () => ({
	toastStore: { push: mocks.push, pushError: mocks.pushError }
}));
vi.mock("#lib/i18n.svelte", () => ({ t: (key: string) => key }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: mocks.open }));

import { enqueueFromClipboardText, enqueueText, enqueueUrl } from "./enqueue";

beforeEach(() => {
	vi.clearAllMocks();
	mocks.settings.value = null;
	mocks.startDownload.mockResolvedValue(undefined);
	mocks.open.mockResolvedValue("/tmp/out");
});

describe("enqueueUrl", () => {
	it("queues with the default quality and no folder", async () => {
		const result = await enqueueUrl("https://example.com/v");
		expect(result).toEqual({ queued: true, url: "https://example.com/v" });
		expect(mocks.startDownload).toHaveBeenCalledWith({
			url: "https://example.com/v",
			download_mode: "auto",
			quality: "best",
			format_id: null,
			playlist_items: null,
			output_dir: null
		});
	});

	it("uses the saved quality", async () => {
		mocks.settings.value = { always_ask_path: false, video_quality: "720" };
		await enqueueUrl("https://example.com/v");
		expect(mocks.startDownload).toHaveBeenCalledWith(
			expect.objectContaining({ quality: "720" })
		);
	});

	it("asks for a folder when forced", async () => {
		await enqueueUrl("https://example.com/v", true);
		expect(mocks.open).toHaveBeenCalledWith({ directory: true, multiple: false });
		expect(mocks.startDownload).toHaveBeenCalledWith(
			expect.objectContaining({ output_dir: "/tmp/out" })
		);
	});

	it("cancels when the folder dialog is dismissed", async () => {
		mocks.open.mockResolvedValue(null);
		const result = await enqueueUrl("https://example.com/v", true);
		expect(result.reason).toBe("cancelled");
		expect(mocks.startDownload).not.toHaveBeenCalled();
	});

	it("reports a failed start and shows the error", async () => {
		mocks.startDownload.mockRejectedValue(new Error("boom"));
		const result = await enqueueUrl("https://example.com/v");
		expect(result.reason).toBe("failed");
		expect(mocks.pushError).toHaveBeenCalled();
	});
});

describe("enqueueText", () => {
	it("distinguishes an empty clipboard from text without a link", async () => {
		expect(await enqueueText("   ")).toEqual({ queued: false, reason: "empty-clipboard" });
		expect(await enqueueText("hello there")).toEqual({ queued: false, reason: "no-link" });
	});

	it("finds a link inside prose", async () => {
		expect(await enqueueText("see https://example.com/a for details")).toEqual({
			queued: true,
			reason: null
		});
	});
});

describe("enqueueFromClipboardText", () => {
	it("confirms a queued link", async () => {
		expect(await enqueueFromClipboardText("https://example.com/v")).toBe(true);
		expect(mocks.push).toHaveBeenCalledWith("common.queued", "info");
	});

	it("explains an empty clipboard", async () => {
		expect(await enqueueFromClipboardText("")).toBe(false);
		expect(mocks.push).toHaveBeenCalledWith("enqueue.emptyClipboard", "error");
	});

	it("flags text without a link", async () => {
		expect(await enqueueFromClipboardText("no link here")).toBe(false);
		expect(mocks.push).toHaveBeenCalledWith("home.invalidUrl", "error");
	});
});
