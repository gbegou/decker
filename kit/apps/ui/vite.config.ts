// The shared front end is not built on its own (the apps build it with their pages);
// this file only tells the test runner, Vitest, how to read Svelte files.
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte()],
  test: { include: ["src/**/*.test.ts"] },
});
