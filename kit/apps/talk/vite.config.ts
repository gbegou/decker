// How decker Talk's windows are built and served during development.
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import { headers } from "../policy.mjs";

// `$ui` is the front end the apps share (kit/apps/ui).
const ui = fileURLToPath(new URL("../ui/src", import.meta.url));

export default defineConfig({
  plugins: [svelte()],
  // Tauri prints in the same terminal: its lines must not be wiped.
  clearScreen: false,
  // Tauri expects the page at this address exactly (decker Write has 1420, decker Stage 1421).
  server: { port: 1422, strictPort: true, fs: { allow: [".", ui] } },
  preview: { port: 1422, strictPort: true, headers: headers() },
  resolve: { alias: { $ui: ui } },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  // The one program holds the pages of all the apps, each in its folder: addresses are relative.
  base: "./",
  build: { target: "es2022", outDir: "../dist/talk", emptyOutDir: true },
});
