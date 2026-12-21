import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
	invoke: (...args: unknown[]) => invoke(...args)
}));

import { api, type StartOptions } from "./api";

const options: StartOptions = {
	url: "https://example.com/v",
	download_mode: "auto",
	quality: "best",
	format_id: null,
	playlist_items: null,
	output_dir: null
};

beforeEach(() => {
	invoke.mockReset();
});

describe("api", () => {
	it("passes the command and arguments through", async () => {
		invoke.mockResolvedValue(7);
		await expect(api.startDownload(options)).resolves.toBe(7);
		expect(invoke).toHaveBeenCalledWith("start_download", { options });
	});

	it("turns a string rejection into an Error", async () => {
		invoke.mockRejectedValue("engine missing");
		await expect(api.engineStatus()).rejects.toThrow("engine missing");
	});

	it("keeps an Error message", async () => {
		invoke.mockRejectedValue(new Error("boom"));
		await expect(api.engineStatus()).rejects.toThrow("boom");
	});

	it("stringifies an object rejection", async () => {
		invoke.mockRejectedValue({ code: 3 });
		await expect(api.engineStatus()).rejects.toThrow('{"code":3}');
	});
});
