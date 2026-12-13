import { describe, expect, it, vi } from "vitest";
import {
	formatBytes,
	formatDuration,
	formatEta,
	formatRelativeTime,
	formatSpeed,
} from "./format";

describe("formatBytes", () => {
	it("formats sub-KB bytes", () => {
		expect(formatBytes(512)).toBe("512 B");
	});
	it("formats megabytes", () => {
		expect(formatBytes(5 * 1024 * 1024)).toBe("5.0 MB");
	});
	it("formats gigabytes", () => {
		expect(formatBytes(2.5 * 1024 * 1024 * 1024)).toBe("2.5 GB");
	});
	it("handles null", () => {
		expect(formatBytes(null)).toBe("-");
		expect(formatBytes(undefined)).toBe("-");
	});
});

describe("formatSpeed", () => {
	it("formats speed", () => {
		expect(formatSpeed(3 * 1024 * 1024)).toBe("3.0 MB/s");
	});
	it("handles zero", () => {
		expect(formatSpeed(0)).toBe("-");
	});
});

describe("formatEta", () => {
	it("formats seconds", () => {
		expect(formatEta(42)).toBe("42s");
	});
	it("formats minutes", () => {
		expect(formatEta(125)).toBe("2m 5s");
	});
	it("formats hours", () => {
		expect(formatEta(3725)).toBe("1h 2m");
	});
	it("handles null", () => {
		expect(formatEta(null)).toBe("-");
	});
});

describe("formatDuration", () => {
	it("formats short durations", () => {
		expect(formatDuration(95)).toBe("1:35");
	});
	it("formats long durations", () => {
		expect(formatDuration(3725)).toBe("1:02:05");
	});
	it("handles null", () => {
		expect(formatDuration(null)).toBe("-");
	});
});

describe("formatRelativeTime", () => {
	const labels = {
		justNow: "just now",
		minutesAgo: "{n}m ago",
		hoursAgo: "{n}h ago",
		daysAgo: "{n}d ago",
	};

	it("uses labels for recent timestamps", () => {
		const now = Date.UTC(2026, 0, 8, 12) / 1000;
		vi.useFakeTimers();
		vi.setSystemTime(now * 1000);
		try {
			expect(formatRelativeTime(now - 30, labels)).toBe("just now");
			expect(formatRelativeTime(now - 300, labels)).toBe("5m ago");
			expect(formatRelativeTime(now - 7200, labels)).toBe("2h ago");
			expect(formatRelativeTime(now - 172800, labels)).toBe("2d ago");
		} finally {
			vi.useRealTimers();
		}
	});

	it("formats old timestamps with the given locale", () => {
		const ts = Date.UTC(2026, 0, 1, 12) / 1000;
		expect(formatRelativeTime(ts, labels, "en-US")).toBe("1/1/2026");
		expect(formatRelativeTime(ts, labels, "en-GB")).toBe("01/01/2026");
	});
});
