// The shared front end is not built on its own (the apps build it with their pages);
// this file only tells the test runner, Vitest, how to read Svelte files.
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte()],
  // `css`: the test of the theme reads the text of these files, which the runner else empties.
  test: { include: ["src/**/*.test.ts"], css: { include: /src\/(theme|controls)\.css/ } },
});
