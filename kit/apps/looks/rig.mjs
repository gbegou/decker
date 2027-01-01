// What the walk needs around the pages: `decker serve`, the four apps built and served,
// a browser. Everything is kept in folders made for the run.

import { spawn } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { createServer } from "node:net";
import { createInterface } from "node:readline";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { launch } from "../ui/e2e/page.mjs";
import { build, preview } from "vite";
import { client } from "../talk/e2e/harness.mjs";

const apps = fileURLToPath(new URL("..", import.meta.url));
const decker = process.env.DECKER ?? join(apps, "../target/debug/decker");

/** The windows the walk looks at, by name. */
export const VIEWS = {
  light: { width: 1440, height: 900, scale: 1, scheme: "light" },
  dark: { width: 1440, height: 900, scale: 1, scheme: "dark" },
  small: { width: 1280, height: 720, scale: 1, scheme: "light" },
  /** The smallest window the app lets a person make. */
  tiny: { width: 800, height: 500, scale: 1, scheme: "light" },
  large: { width: 1920, height: 1080, scale: 1, scheme: "light" },
  largedark: { width: 1920, height: 1080, scale: 1, scheme: "dark" },
  fine: { width: 1280, height: 720, scale: 2, scheme: "light" },
  finedark: { width: 1280, height: 720, scale: 2, scheme: "dark" },
  /** The views of the second audit of the looks: a small laptop, a large screen, twice as fine. */
  laptop: { width: 1024, height: 640, scale: 2, scheme: "light" },
  laptopdark: { width: 1024, height: 640, scale: 2, scheme: "dark" },
  desk: { width: 1920, height: 1080, scale: 2, scheme: "light" },
  deskdark: { width: 1920, height: 1080, scale: 2, scheme: "dark" },
  /** Words as long as German ones. */
  long: { width: 1280, height: 800, scale: 2, scheme: "light", long: true },
  /** The words of the French translation. */
  french: { width: 1280, height: 800, scale: 2, scheme: "light", french: true },
  /** A screen of 1920 × 1080 whose person enlarged everything to 200 %. */
  zoomed: { width: 960, height: 540, scale: 2, scheme: "light" },
  /** A laptop of 1280 × 720 enlarged to 200 %: less than the smallest window, so what shows must scroll. */
  half: { width: 640, height: 360, scale: 2, scheme: "light" },
};

function freePort() {
  return new Promise((resolve) => {
    const server = createServer();
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

/** Starts everything for the apps named. */
export async function start(names) {
  const port = await freePort();
  const settingsFolder = await mkdtemp(join(tmpdir(), "decker-looks-config-"));
  const serve = spawn(decker, ["serve", "--assistants", "--port", String(port)], {
    stdio: ["ignore", "pipe", "inherit"],
    env: { ...process.env, DECKER_SETTINGS_FOLDER: settingsFolder },
  });
  await new Promise((resolve, reject) => {
    serve.stdout.once("data", resolve);
    serve.once("error", () => reject(new Error(`cannot run ${decker}: build it with cargo build -p decker`)));
  });
  const outs = [];
  const helpers = [];
  const sites = {};
  for (const name of names) {
    const root = join(apps, name);
    const outDir = await mkdtemp(join(tmpdir(), "decker-looks-page-"));
    outs.push(outDir);
    await build({ root, logLevel: "warn", build: { outDir, emptyOutDir: true } });
    sites[name] = await preview({ root, logLevel: "warn", build: { outDir }, preview: { port: await freePort(), strictPort: true } });
  }
  const browser = await launch();
  const host = await client(port);
  return {
    call: host.call,
    /** The folder of the person's settings, for a program started beside. */
    settingsFolder,
    /** A stub of an assistant on a folder: `ask(tool, arguments)`; its program ends with the walk. */
    assistant(folder) {
      const program = spawn(decker, ["mcp", "--root", folder], { stdio: ["pipe", "pipe", "inherit"], env: { ...process.env, DECKER_SETTINGS_FOLDER: settingsFolder } });
      helpers.push(program);
      const waiting = new Map();
      createInterface({ input: program.stdout }).on("line", (line) => {
        const message = JSON.parse(line);
        waiting.get(message.id)?.(message.result ?? message.error);
      });
      const send = (method, params) =>
        new Promise((resolve) => {
          const id = waiting.size + 1;
          waiting.set(id, resolve);
          program.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`);
        });
      const ready = send("initialize", { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "Helper", version: "1" } }).then(() => {
        program.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" })}\n`);
      });
      return { ask: (name, given) => ready.then(() => send("tools/call", { name, arguments: given })), stop: () => program.kill() };
    },
    /**
     * A page of an app in a view, on what is at `path` (nothing: the start screen).
     * decker Library takes a file and its kind: `{ kind: "Bibliography", path }`.
     * `stored` is put in the page's storage before it loads.
     */
    async page(app, view, path = null, stored = {}) {
      const { width, height, scale, scheme } = VIEWS[view];
      const context = await browser.newContext({
        viewport: { width, height },
        deviceScaleFactor: scale,
        colorScheme: scheme,
        permissions: ["clipboard-read", "clipboard-write"],
      });
      const page = await context.newPage();
      page.setDefaultTimeout(15000);
      page.on("pageerror", (error) => console.error(`  page error: ${error.message}`));
      await page.addInitScript((stored) => {
        for (const [key, value] of Object.entries(stored)) if (!localStorage.getItem(key)) localStorage.setItem(key, value);
      }, stored);
      const file = path?.path ?? path;
      const open = file ? `&${path.kind ? `kind=${path.kind}&path` : "open"}=${encodeURIComponent(file)}` : "";
      await page.goto(`${sites[app].resolvedUrls.local[0]}?serve=${port}&addresses=keep${open}`);
      return page;
    },
    async stop() {
      for (const program of helpers) program.kill();
      host.close();
      await browser.close();
      for (const site of Object.values(sites)) await new Promise((resolve) => site.httpServer.close(resolve));
      serve.kill();
      for (const folder of [settingsFolder, ...outs]) await rm(folder, { recursive: true, force: true });
    },
  };
}
