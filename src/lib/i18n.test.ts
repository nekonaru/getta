import { describe, expect, it } from "vitest";
import en from "./i18n/en.json";
import id from "./i18n/id.json";
import { setLocale, t } from "./i18n.svelte";

function flatten(value: unknown, prefix = ""): Map<string, unknown> {
	const out = new Map<string, unknown>();
	if (value && typeof value === "object" && !Array.isArray(value)) {
		const entries = Object.entries(value as Record<string, unknown>);
		if (entries.length === 0) out.set(prefix || "(root)", value);
		for (const [key, child] of entries) {
			const path = prefix ? `${prefix}.${key}` : key;
			for (const [k, v] of flatten(child, path)) out.set(k, v);
		}
	} else {
		out.set(prefix, value);
	}
	return out;
}

function placeholders(text: string): string[] {
	return [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
}

const enFlat = flatten(en);
const idFlat = flatten(id);

describe("i18n dictionaries", () => {
	it("keep identical keys in both locales", () => {
		expect([...idFlat.keys()].sort()).toEqual([...enFlat.keys()].sort());
	});

	it("contain only non-empty strings", () => {
		for (const [key, text] of enFlat) {
			expect(typeof text, key).toBe("string");
			expect((text as string).trim(), key).not.toBe("");
		}
		for (const [key, text] of idFlat) {
			expect(typeof text, key).toBe("string");
			expect((text as string).trim(), key).not.toBe("");
		}
	});

	it("keep the same interpolation placeholders in both locales", () => {
		for (const [key, text] of enFlat) {
			expect(placeholders(String(idFlat.get(key) ?? "")), key).toEqual(placeholders(String(text)));
		}
	});

	it("interpolates variables and falls back for missing keys", () => {
		setLocale("en");
		expect(t("home.batchFound", { count: 3 })).toContain("3");
		expect(t("missing.key")).toBe("missing.key");
		setLocale("id");
		expect(t("missing.key")).toBe("missing.key");
		setLocale("en");
	});
});
