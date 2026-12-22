// What the end-to-end tests share: they start `decker serve` and the built page of
// decker Write, open a browser, and give each test a fresh copy of a document.
//
// The tests drive the real thing, from a key press in the browser to the file on
// disk; only the Tauri window is replaced by a browser page.
//
// Run them with `npm run e2e` in kit/apps (after `cargo build -p decker-cli`).
// The host is told to keep the person's settings (their word list, their dictionaries) in a
// folder made for the run (DECKER_CONFIG_FOLDER), so that no test touches the real ones.
// Links are never opened: the page is told `addresses=keep`, and notes in
// `globalThis.deckerAddresses` what it would have opened (see `addressOpener`).
// Two environment variables can help:
//   DECKER           the `decker` program (default: kit/target/debug/decker)
//   DECKER_CHROMIUM  the Chromium to use (default: the one Playwright installed)

import { spawn } from "node:child_process";
import { mkdtemp, writeFile, rm } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { build, preview } from "vite";

const here = fileURLToPath(new URL(".", import.meta.url));
const app = join(here, "..");
const decker = process.env.DECKER ?? join(app, "../../target/debug/decker");

/** A port nothing listens on: the system picks one, and it is given back at once. */
function freePort() {
  return new Promise((resolve) => {
    const server = createServer();
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

/** Starts everything. Returns what the tests need, and `stop` to end it all. */
export async function start() {
  const servePort = await freePort();
  const configFolder = await mkdtemp(join(tmpdir(), "decker-e2e-config-"));
  const serve = spawn(decker, ["serve", "--assistants", "--port", String(servePort)], {
    stdio: ["ignore", "pipe", "inherit"],
    env: { ...process.env, DECKER_CONFIG_FOLDER: configFolder },
  });
  // `decker serve` prints one line once it listens.
  await new Promise((resolve, reject) => {
    serve.stdout.once("data", resolve);
    serve.once("error", () => reject(new Error(`cannot run ${decker}: build it with cargo build -p decker-cli`)));
  });

  // The page is built into a folder of its own. The test files of an app run at the
  // same time (`node --test` runs files in parallel), each with its own build, and a
  // build empties its folder first: in a shared `dist` a page could find its scripts
  // gone while another file builds.
  const outDir = await mkdtemp(join(tmpdir(), "decker-e2e-page-"));
  await build({ root: app, logLevel: "warn", build: { outDir, emptyOutDir: true } });
  const site = await preview({ root: app, logLevel: "warn", build: { outDir }, preview: { port: await freePort(), strictPort: true } });
  const address = site.resolvedUrls.local[0];

  const browser = await chromium.launch({ executablePath: process.env.DECKER_CHROMIUM || undefined });

  return {
    /** The folder the host keeps the person's settings in during this run. */
    configFolder,
    /**
     * Opens a document with this text in a new page of the browser. `others` are the
     * other files of its folder, by name. Gives the page, the path of the document's
     * file and its folder.
     *
     * The managers (notations, bibliography) open in a window of their own unless the person
     * docked them. Most tests drive them beside the pages, so the page starts with them docked;
     * `docked: false` leaves the choice as a new person has it (the tests of the windows).
     * `prepare` is called with the page before it loads.
     */
    async open(text, others = {}, { docked = true, prepare = async () => {} } = {}) {
      const folder = await mkdtemp(join(tmpdir(), "decker-e2e-"));
      const file = join(folder, "document.md");
      await writeFile(file, text);
      // The other files of the document: a bibliography, notations.
      for (const [name, content] of Object.entries(others)) await writeFile(join(folder, name), content);
      // The page may read and write the clipboard, as the app may: copy and paste.
      const permissions = ["clipboard-read", "clipboard-write"];
      const page = await browser.newPage({ viewport: { width: 1300, height: 900 }, permissions });
      if (docked) {
        await page.addInitScript(() => {
          // Only the first page of the run sets it: a manager's window must not be docked again.
          if (!localStorage.getItem("decker.panels")) {
            localStorage.setItem("decker.panels", JSON.stringify({ notations: "docked", bibliography: "docked" }));
          }
        });
      }
      // An error in the page fails the test that caused it.
      page.on("pageerror", (error) => {
        throw error;
      });
      await prepare(page);
      await page.goto(`${address}?serve=${servePort}&addresses=keep&open=${encodeURIComponent(folder)}`);
      await page.waitForSelector(".sheet img");
      return { page, file, folder };
    },
    async stop() {
      await browser.close();
      await new Promise((resolve) => site.httpServer.close(resolve));
      serve.kill();
      await rm(configFolder, { recursive: true, force: true });
      await rm(outDir, { recursive: true, force: true });
    },
  };
}

/**
 * Waits until a function gives something true, and returns it. The patience is only how
 * long to wait before saying the test failed: a test that passes waits no longer than it
 * must, so it is generous, for a machine busy with other work.
 */
export async function until(check, what = "the expected state", patience = 20000) {
  const end = Date.now() + patience;
  for (;;) {
    const found = await check();
    if (found) return found;
    if (Date.now() > end) throw new Error(`waited in vain for ${what}`);
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}
