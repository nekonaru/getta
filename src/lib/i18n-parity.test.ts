import { describe, expect, it } from "vitest";
import en from "./i18n/en.json";
import enRaw from "./i18n/en.json?raw";
import id from "./i18n/id.json";
import idRaw from "./i18n/id.json?raw";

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

function flatten(
	node: unknown,
	prefix = "",
	out = new Map<string, unknown>(),
): Map<string, unknown> {
	if (node !== null && typeof node === "object" && !Array.isArray(node)) {
		for (const [key, value] of Object.entries(node)) {
			flatten(value, prefix ? `${prefix}.${key}` : key, out);
		}
	} else if (prefix) {
		out.set(prefix, node);
	}
	return out;
}

function placeholdersOf(value: unknown): string {
	if (typeof value !== "string") return `:${typeof value}`;
	return [...value.matchAll(/\{(\w+)\}/g)]
		.map((m) => m[1])
		.sort()
		.join(",");
}

// JSON.parse silently keeps the last duplicate key, so scan the raw text
// for repeated keys within the same object.
function duplicateKeys(raw: string): string[] {
	const duplicates: string[] = [];
	const stack: Set<string>[] = [];
	let i = 0;
	while (i < raw.length) {
		const ch = raw[i];
		if (ch === "{") {
			stack.push(new Set());
			i += 1;
		} else if (ch === "}" || ch === "]") {
			stack.pop();
			i += 1;
		} else if (ch === "[") {
			stack.push(new Set());
			i += 1;
		} else if (ch === '"') {
			let token = "";
			i += 1;
			while (i < raw.length && raw[i] !== '"') {
				if (raw[i] === "\\") {
					token += raw[i + 1] ?? "";
					i += 2;
				} else {
					token += raw[i];
					i += 1;
				}
			}
			i += 1;
			let j = i;
			while (j < raw.length && /\s/.test(raw[j])) j += 1;
			const top = stack[stack.length - 1];
			if (raw[j] === ":" && top) {
				if (top.has(token)) duplicates.push(token);
				top.add(token);
			}
		} else {
			i += 1;
		}
	}
	return duplicates;
}

describe("i18n locales", () => {
	it("keep en and id key sets identical", () => {
		expect(leafPaths(id).sort()).toEqual(leafPaths(en).sort());
	});

	it("contain no duplicate keys in the raw JSON", () => {
		expect(duplicateKeys(enRaw)).toEqual([]);
		expect(duplicateKeys(idRaw)).toEqual([]);
	});

	it("keep placeholders identical and values non-empty in both locales", () => {
		const enFlat = flatten(en);
		const idFlat = flatten(id);
		for (const [key, enValue] of enFlat) {
			expect(placeholdersOf(idFlat.get(key)), key).toBe(placeholdersOf(enValue));
		}
		for (const [locale, flat] of [
			["en", enFlat],
			["id", idFlat],
		] as const) {
			for (const [key, value] of flat) {
				expect(typeof value === "string" && value.trim().length > 0, `${locale}:${key}`).toBe(
					true,
				);
			}
		}
	});
});
