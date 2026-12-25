import { describe, expect, it } from "vitest";
import en from "./i18n/en.json";

const sources = import.meta.glob<string>(["/src/**/*.svelte", "/src/**/*.ts"], {
	query: "?raw",
	import: "default",
	eager: true,
});

function leafKeys(node: unknown, prefix = "", out = new Set<string>()): Set<string> {
	if (node !== null && typeof node === "object" && !Array.isArray(node)) {
		for (const [key, value] of Object.entries(node)) {
			leafKeys(value, prefix ? `${prefix}.${key}` : key, out);
		}
	} else if (prefix) {
		out.add(prefix);
	}
	return out;
}

const defined = leafKeys(en);
const literalCallPattern = /\bt\(\s*"([a-z][\w.]*)"\s*[,)]/g;
const quotedKeyPattern = /["'`]([a-z][\w]*\.[a-zA-Z][\w.]*)["'`]/g;
// Dotted strings in source that are not i18n keys.
const nonI18nDotted = new Set([
	"cookies.txt",
	"getta.stats",
	"getta.theme",
	"getta.accent",
	"i18n.locale",
	"youtube.com",
]);
const used = new Set<string>();
const quotedUsed = new Set<string>();
for (const [path, text] of Object.entries(sources)) {
	if (path.includes(".test.")) continue;
	for (const match of text.matchAll(literalCallPattern)) {
		used.add(match[1]);
	}
	for (const match of text.matchAll(quotedKeyPattern)) {
		quotedUsed.add(match[1]);
	}
}

describe("i18n usage", () => {
	it("every literal t() key exists in the en dictionary", () => {
		// Guard against the glob silently matching nothing.
		expect(used.size).toBeGreaterThan(100);
		const missing = [...used].filter((key) => !defined.has(key)).sort();
		expect(missing).toEqual([]);
	});

	it("every quoted key-like string is an i18n key or a known non-i18n string", () => {
		// Covers variable-key sites such as labelKey records and kind-key
		// maps, whose values are full quoted keys.
		const missing = [...quotedUsed]
			.filter((key) => !defined.has(key) && !nonI18nDotted.has(key))
			.sort();
		expect(missing).toEqual([]);
	});
});
