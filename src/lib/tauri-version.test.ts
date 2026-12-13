import { describe, expect, it } from "vitest";
import lock from "../../package-lock.json";
import cargoLock from "../../src-tauri/Cargo.lock?raw";

function minor(version: string): string {
	return version.split(".").slice(0, 2).join(".");
}

describe("Tauri package alignment", () => {
	it("keeps the JavaScript API and Rust crate on the same minor version", () => {
		const packages = (lock as { packages?: Record<string, { version?: string }> }).packages ?? {};
		const jsVersion = packages["node_modules/@tauri-apps/api"]?.version;
		expect(jsVersion).toBeTruthy();

		const match = cargoLock.match(/\[\[package\]\]\r?\nname = "tauri"\r?\nversion = "([^"]+)"/);
		expect(match).not.toBeNull();

		expect(minor(jsVersion!)).toBe(minor(match![1]));
	});
});
