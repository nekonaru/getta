import { describe, expect, it } from "vitest";
import en from "./i18n/en.json";
import id from "./i18n/id.json";

function leafPaths(node: unknown, prefix = "", out: string[] = []): string[] {
	if (Array.isArray(node)) {
		out.push(`${prefix}:array`);
		return out;
	}
	if (node !== null && typeof node === "object") {
		const entries = Object.entries(node);
		if (entries.length === 0 && prefix) {
			out.push(`${prefix}:object`);
			return out;
		}
		for (const [key, value] of entries) {
			leafPaths(value, prefix ? `${prefix}.${key}` : key, out);
		}
		return out;
	}
	out.push(`${prefix}:${typeof node}`);
	return out;
}

describe("i18n locales", () => {
	it("keep en and id key sets identical", () => {
		expect(leafPaths(id).sort()).toEqual(leafPaths(en).sort());
	});
});
