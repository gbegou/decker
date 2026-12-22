// What the end-to-end tests of decker Talk share: they start `decker serve` and the
// built page of decker Talk, open a browser, and give each test a fresh copy of a
// presentation.
//
// The tests drive the real thing; only the Tauri windows are replaced by browser pages:
// the audience's window is a second tab of the same page, which follows the session the
// presenter's tab opened (`decker serve` shares its sessions between tabs). This is the
// approach of Stage's tests (kit/apps/stage/e2e/harness.mjs).
//
// Run them with `npm run e2e` in kit/apps/talk (after `cargo build -p decker-cli`).
// Two environment variables can help:
//   DECKER           the `decker` program (default: kit/target/debug/decker)
//   DECKER_CHROMIUM  the Chromium to use (default: the one Playwright installed)

import { spawn } from "node:child_process";
import { cp, mkdtemp, readFile, writeFile, rm } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { build, preview } from "vite";

const here = fileURLToPath(new URL(".", import.meta.url));
const app = join(here, "..");
const decker = process.env.DECKER ?? join(app, "../../target/debug/decker");
/** The sample presentation: three slides, a theme, a picture, notations, a bibliography. */
const sample = join(app, "../../crates/decker-typeset/tests/samples/talk");

/**
 * Two slides added to the copy of the sample: a draft, then a fourth slide that comes in
 * with a fade and has notes in italics. The third slide of the sample is in the handout
 * only in the copy, so the talk goes from the second slide to the fourth, past the draft.
 */
const FOURTH = `
[[slides]]
visibility = "draft"

[[slides.elements]]
type = "text"
rect = [57.6, 27.0, 844.8, 81.0]
placeholder = "title"

[[slides.elements.paragraphs]]
text = "Not yet"

[[slides]]
layout = "Title and content"
transition = "Fade"
transition_duration = 0.4
notes = "Thank them, then take *questions*."

[[slides.elements]]
type = "text"
rect = [57.6, 27.0, 844.8, 81.0]
placeholder = "title"

[[slides.elements.paragraphs]]
text = "Questions"
`;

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

/**
 * A fresh copy of the sample, its third slide in the handout only, then a draft and a
 * fourth slide. Gives its
 * folder. `change`, if given, is called with the folder and the text of the
 * presentation, and gives the text to write: a test changes the copy that way.
 */
async function copyOfSample(change = async (_folder, toml) => toml) {
  const folder = await mkdtemp(join(tmpdir(), "decker-talk-e2e-"));
  await cp(sample, folder, { recursive: true });
  const file = join(folder, "presentation.toml");
  const toml = await readFile(file, "utf8");
  const changed = await change(folder, toml.replace('section = "Waves"', 'section = "Waves"\nvisibility = "handout"') + FOURTH);
  await writeFile(file, changed);
  return folder;
}

/** Starts everything. Returns what the tests need, and `stop` to end it all. */
export async function start() {
  const servePort = await freePort();
  // The person's settings and the logs are kept in a folder made for the run.
  const configFolder = await mkdtemp(join(tmpdir(), "decker-e2e-config-"));
  const serve = spawn(decker, ["serve", "--port", String(servePort)], {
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
    /** The folder the host keeps the person's settings and the logs in during this run. */
    configFolder,
    /**
     * Opens a fresh copy of the sample in the presenter's window, a new page of the
     * browser. Gives the page, the folder and the port of `decker serve`. `scale` is
     * the device scale factor (2 for screenshots); `change` changes the copy (see
     * `copyOfSample`); `prepare` is called with the page before it loads.
     */
    async open(scale = 1, change = undefined, prepare = async () => {}) {
      const folder = await copyOfSample(change);
      // One context a test: the audience's tab it opens belongs to it.
      const context = await browser.newContext({ viewport: { width: 1300, height: 820 }, deviceScaleFactor: scale, permissions: ["clipboard-read", "clipboard-write"] });
      const page = await context.newPage();
      // An error in the page fails the test that caused it.
      page.on("pageerror", (error) => {
        throw error;
      });
      await prepare(page);
      await page.goto(`${address}?serve=${servePort}&open=${encodeURIComponent(folder)}`);
      await page.waitForSelector("[data-screen=current] img");
      return { page, folder, servePort };
    },
    /**
     * Opens a file (a PDF) in the presenter's window. Gives the page and the port of
     * `decker serve`.
     */
    async openFile(path, wait = true) {
      const context = await browser.newContext({ viewport: { width: 1300, height: 820 }, deviceScaleFactor: 1 });
      const page = await context.newPage();
      page.on("pageerror", (error) => {
        throw error;
      });
      await page.goto(`${address}?serve=${servePort}&open=${encodeURIComponent(path)}`);
      if (wait) await page.waitForSelector("[data-screen=current] img");
      return { page, servePort };
    },
    /**
     * Opens the presenter's window on a session another program holds (as decker Stage asks
     * it, `?follow=3&from=12`), without waiting for anything. Gives the page.
     */
    async follow(session, from = null) {
      const context = await browser.newContext({ viewport: { width: 1300, height: 820 }, deviceScaleFactor: 1 });
      const page = await context.newPage();
      page.on("pageerror", (error) => {
        throw error;
      });
      const start = from === null ? "" : `&from=${from}`;
      await page.goto(`${address}?serve=${servePort}&follow=${session}${start}`);
      return page;
    },
    /** A program talking to `decker serve` as decker Stage does: see `client`. */
    client: () => client(servePort),
    /** A fresh copy of the sample presentation; gives its folder. */
    copy: (change) => copyOfSample(change),
    /** A new page on the start screen, with nothing open. */
    async startScreen(scale = 1) {
      const page = await browser.newPage({ viewport: { width: 1300, height: 820 }, deviceScaleFactor: scale });
      page.on("pageerror", (error) => {
        throw error;
      });
      await page.goto(`${address}?serve=${servePort}`);
      return page;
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

/**
 * A program talking to `decker serve` over its web socket, as a window of decker Stage does:
 * `call` sends a call and gives its answer; `pushes` holds every push heard.
 */
export async function client(port) {
  const socket = new WebSocket(`ws://127.0.0.1:${port}`);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = reject;
  });
  const waiting = new Map();
  const pushes = [];
  let next = 1;
  socket.onmessage = (message) => {
    const frame = JSON.parse(message.data);
    if (frame.push) pushes.push(frame.push);
    else waiting.get(frame.id)?.(frame.reply);
  };
  return {
    pushes,
    call(call) {
      const id = next++;
      socket.send(JSON.stringify({ id, call }));
      return new Promise((resolve) => waiting.set(id, resolve));
    },
    close: () => socket.close(),
  };
}
