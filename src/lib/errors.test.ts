import { describe, expect, it } from "vitest";
import { humanize } from "./errors";

describe("humanize", () => {
	it("falls back for empty input", () => {
		expect(humanize(null)).toBe("Unknown error.");
		expect(humanize(undefined)).toBe("Unknown error.");
		expect(humanize("   ")).toBe("Unknown error.");
	});

	it("explains blocked browser cookies", () => {
		expect(humanize("ERROR: Failed to decrypt with DPAPI")).toContain("Chrome 127+");
		expect(humanize("could not decrypt cookies from firefox")).toContain("cookies.txt");
	});

	it("explains a missing session", () => {
		expect(humanize("Sign in to confirm your age, cookie required")).toContain("logged-in session");
	});

	it("explains rate limits", () => {
		expect(humanize("HTTP Error 429: Too Many Requests")).toContain("rate limited");
	});

	it("passes unknown text through unchanged", () => {
		expect(humanize("some odd failure")).toBe("some odd failure");
	});
});
