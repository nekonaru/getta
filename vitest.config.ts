import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
	plugins: [svelte()],
	test: {
		include: ["src/**/*.test.ts"],
		exclude: ["reference/**", "rea-main/**", ".dev/**", "node_modules/**"],
		environment: "node"
	}
});
