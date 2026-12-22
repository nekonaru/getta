// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
	getRecoveryItems: vi.fn(),
	restoreRecovery: vi.fn(),
	dismissRecovery: vi.fn(),
	push: vi.fn(),
	pushError: vi.fn(),
	refresh: vi.fn()
}));

vi.mock("#lib/api", () => ({
	api: {
		getRecoveryItems: mocks.getRecoveryItems,
		restoreRecovery: mocks.restoreRecovery,
		dismissRecovery: mocks.dismissRecovery
	}
}));
vi.mock("#lib/stores/toast.svelte", () => ({
	toastStore: { push: mocks.push, pushError: mocks.pushError }
}));
vi.mock("#lib/stores/downloads.svelte", () => ({
	downloadsStore: { refresh: mocks.refresh }
}));
vi.mock("#lib/i18n.svelte", () => ({ t: (key: string) => key }));

import RecoveryDialog from "./RecoveryDialog.svelte";

const entry = {
	id: 1,
	url: "https://example.com/v",
	title: "Interrupted download",
	download_mode: "auto",
	quality: "best",
	format_id: null,
	playlist_items: null,
	output_dir: null,
	start_at: null
};

beforeEach(() => {
	vi.clearAllMocks();
	mocks.getRecoveryItems.mockResolvedValue([entry]);
	mocks.restoreRecovery.mockResolvedValue(1);
	mocks.dismissRecovery.mockResolvedValue(undefined);
});

afterEach(() => cleanup());

describe("RecoveryDialog", () => {
	it("opens with the interrupted items", async () => {
		render(RecoveryDialog);
		expect(await screen.findByRole("dialog")).toBeTruthy();
		expect(screen.getByText("Interrupted download")).toBeTruthy();
	});

	it("stays closed when nothing was interrupted", async () => {
		mocks.getRecoveryItems.mockResolvedValue([]);
		render(RecoveryDialog);
		await vi.waitFor(() => expect(mocks.getRecoveryItems).toHaveBeenCalled());
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("restores and closes", async () => {
		render(RecoveryDialog);
		const restore = await screen.findByRole("button", { name: "recovery.restore" });
		await fireEvent.click(restore);
		expect(mocks.restoreRecovery).toHaveBeenCalled();
		expect(mocks.refresh).toHaveBeenCalled();
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("dismisses through the backend", async () => {
		render(RecoveryDialog);
		const dismiss = await screen.findByRole("button", { name: "recovery.dismiss" });
		await fireEvent.click(dismiss);
		expect(mocks.dismissRecovery).toHaveBeenCalled();
		expect(screen.queryByRole("dialog")).toBeNull();
	});

	it("reports a failed restore", async () => {
		mocks.restoreRecovery.mockRejectedValue(new Error("boom"));
		render(RecoveryDialog);
		const restore = await screen.findByRole("button", { name: "recovery.restore" });
		await fireEvent.click(restore);
		expect(mocks.pushError).toHaveBeenCalled();
		expect(screen.queryByRole("dialog")).not.toBeNull();
	});
});
