import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
	plugins: [svelte()],
	resolve: {
		conditions: ["browser"]
	},
	test: {
		include: ["src/**/*.test.ts"],
		exclude: ["reference/**", "rea-main/**", ".dev/**", "node_modules/**"],
		environment: "node"
	}
});
