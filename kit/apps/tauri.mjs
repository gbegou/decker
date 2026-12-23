// Runs Tauri's command line for one app of the one program (kit/crates/decker). In the folder of
// an app:
//
//   npm run tauri dev                      the app in its window, its page served by `npm run dev`
//   npm run tauri dev -- report.dkw        the same, with a file
//
// A change to a Svelte file shows at once; a change to Rust code builds the program and starts the
// app again. Installers are made by `npm run installer`, not by Tauri.

import { spawnSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** The folder of the apps, and the one of the program. */
const apps = dirname(fileURLToPath(import.meta.url));
const program = join(apps, "../crates/decker");

/** The port of each app's page: also in its `vite.config.ts` and in kit/crates/decker/src/identity.rs. */
const PORTS = { write: 1420, stage: 1421, talk: 1422, library: 1423 };

const [app, command, ...rest] = process.argv.slice(2);
if (command !== "dev") {
  console.error("npm run tauri dev [-- a file]: runs the app while you work on it. The installer: npm run installer (in kit/apps).");
  process.exit(1);
}
// What is specific to this app, over tauri.conf.json.
const config = {
  build: { beforeDevCommand: { script: `npm run dev --workspace ${app}`, cwd: apps }, devUrl: `http://localhost:${PORTS[app]}` },
};
// Files are named from the folder the command was typed in: the program starts in another one.
const typed = process.env.INIT_CWD ?? process.cwd();
const files = rest.map((word) => (word.startsWith("-") ? word : resolve(typed, word)));
const tauri = join(apps, "node_modules/@tauri-apps/cli/tauri.js");
const done = spawnSync(process.execPath, [tauri, "dev", "--config", JSON.stringify(config), "--", "--", app, ...files], {
  cwd: program,
  stdio: "inherit",
});
process.exit(done.status ?? 1);
