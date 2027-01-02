// What the end-to-end tests of decker Talk share: they start `decker serve` and the
// built page of decker Talk, open a browser, and give each test a fresh copy of a
// presentation.
//
// The tests drive the real thing; only the Tauri windows are replaced by browser pages:
// the audience's window is a second tab of the same page, which follows the session the
// presenter's tab opened (`decker serve` shares its sessions between tabs). This is the
// approach of Stage's tests (kit/apps/stage/e2e/harness.mjs).
//
// Run them with `npm run e2e` in kit/apps/talk (after `cargo build -p decker`).
// Two environment variables can help:
//   DECKER           the `decker` program (default: kit/target/debug/decker)
//   DECKER_CHROMIUM  the Chromium to use (default: the one Playwright installed)

import { spawn } from "node:child_process";
import { cp, mkdtemp, readFile, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { freePort, launch, servePage } from "../../ui/e2e/page.mjs";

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
only = ["draft"]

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
  const changed = await change(folder, toml.replace('section = "Waves"', 'section = "Waves"\nonly = ["handout"]') + FOURTH);
  await writeFile(file, changed);
  return folder;
}

/** Starts everything. Returns what the tests need, and `stop` to end it all. */
export async function start() {
  const servePort = await freePort();
  // The person's settings and the logs are kept in a folder made for the run.
  const settingsFolder = await mkdtemp(join(tmpdir(), "decker-e2e-config-"));
  const serve = spawn(decker, ["serve", "--port", String(servePort)], {
    stdio: ["ignore", "pipe", "inherit"],
    env: { ...process.env, DECKER_SETTINGS_FOLDER: settingsFolder },
  });
  // `decker serve` prints one line once it listens.
  await new Promise((resolve, reject) => {
    serve.stdout.once("data", resolve);
    serve.once("error", () => reject(new Error(`cannot run ${decker}: build it with cargo build -p decker`)));
  });

  const site = await servePage(app);
  const address = site.address;
  const browser = await launch();

  return {
    /** The folder the host keeps the person's settings and the logs in during this run. */
    settingsFolder,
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
     * Opens a fresh copy of the sample as on a computer with one screen, whose window is what
     * the audience sees. `prepare` is called with the page before it loads. Gives the page.
     */
    async openAlone(prepare) {
      const folder = await copyOfSample();
      const context = await browser.newContext({ viewport: { width: 1300, height: 820 }, deviceScaleFactor: 1 });
      const page = await context.newPage();
      page.on("pageerror", (error) => {
        throw error;
      });
      await prepare(page);
      await page.goto(`${address}?serve=${servePort}&screens=1&open=${encodeURIComponent(folder)}`);
      await page.waitForSelector("[data-screen=alone] img");
      return page;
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
      await site.stop();
      serve.kill();
      await rm(settingsFolder, { recursive: true, force: true });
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
 * Holds back what the host answers to the windows of a browser context opened from now on: a busy
 * computer, or a slide with a large photo. Gives the windows in the order they connected, each with
 * `hold`, a function to replace: it is given a call and its rank among those of its type (from 1),
 * and may give a promise, which its answer waits for. `change` may change an answer before it goes on; the one
 * given here is that of every window, from its first answer.
 * An answer held does not hold the others, as in the desktop app, where pictures are asked aside.
 */
export async function heldWindows(context, change = (_call, reply) => reply) {
  const windows = [];
  await context.routeWebSocket(/.*/, (route) => {
    const own = { hold: () => undefined, change };
    windows.push(own);
    const server = route.connectToServer();
    /** The calls that wait for their answer, by number, each with its rank. */
    const calls = new Map();
    const ranks = new Map();
    route.onMessage((text) => {
      const { id, call } = JSON.parse(text);
      const rank = (ranks.get(call.type) ?? 0) + 1;
      ranks.set(call.type, rank);
      calls.set(id, { call, rank, wait: own.hold(call, rank) });
      server.send(text);
    });
    server.onMessage((text) => {
      const received = JSON.parse(text);
      const asked = calls.get(received.id);
      if (!asked) return route.send(text);
      calls.delete(received.id);
      const reply = own.change(asked.call, received.reply, asked.rank);
      const send = () => route.send(JSON.stringify({ ...received, reply }));
      if (asked.wait) void asked.wait.then(send);
      else send();
    });
  });
  return windows;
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
