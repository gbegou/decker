// The desk of a trial: people, each with a program of their own (`decker serve`), settings, files and
// a browser, and the windows they have open. `server.mjs` acts on them.
//
// It is the approach of the browser tests (`ui/e2e/page.mjs`): the built page of an app, in Chromium,
// on the real program. What the system draws in the installed app has no picture here, and becomes a
// question that waits (`person.box`): the boxes for files, and those that ask before a window closes.

import { spawn } from "node:child_process";
import { createWriteStream } from "node:fs";
import { mkdir, readdir, rename, rm } from "node:fs/promises";
import { basename, join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { preview } from "vite";
import { buildPage, freePort, isRefusal } from "../ui/e2e/page.mjs";

/** The folder `kit/apps`. */
const apps = fileURLToPath(new URL("..", import.meta.url));
/** The program. */
const decker = process.env.DECKER ?? join(apps, "../target/debug/decker");
/** The apps a tester may open. */
export const APPS = ["write", "stage", "talk", "library"];
/** The size of a new window. */
const WINDOW = { width: 1280, height: 800 };

/** The built page of an app: made once for a trial, or once for all in the folder DECKER_TRIAL_PAGES. */
async function pageOf(app) {
  const shared = process.env.DECKER_TRIAL_PAGES;
  if (!shared) return { outDir: await buildPage(join(apps, app)), isOwn: true };
  const outDir = join(shared, app);
  if (await readdir(outDir).catch(() => null)) return { outDir, isOwn: false };
  await mkdir(shared, { recursive: true });
  const built = await buildPage(join(apps, app));
  // Another trial may have put it there in the meantime: then either will do.
  await rename(built, outDir).catch(() => rm(built, { recursive: true, force: true }));
  return { outDir, isOwn: false };
}

/** Starts a desk without anybody at it. `folder` is the folder of the trial. */
export function startDesk(folder) {
  /** The page of each app, by its name: its address, once it is built. */
  const sites = new Map();
  /** The people, by name. */
  const people = new Map();
  /** The windows, by name, in the order they opened. */
  const windows = new Map();
  /** How many windows of a kind were opened: their names are never used again. */
  const counts = new Map();
  const desk = { people, windows, front: null };

  const siteOf = (app) => {
    const make = async () => {
      const { outDir, isOwn } = await pageOf(app);
      const root = join(apps, app);
      const site = await preview({ root, logLevel: "warn", build: { outDir }, preview: { port: await freePort(), strictPort: true } });
      return { address: site.resolvedUrls.local[0], site, outDir: isOwn ? outDir : null };
    };
    if (!sites.has(app)) sites.set(app, make());
    return sites.get(app);
  };

  /** The name of a window: that of its app, with what it is for, and a number. */
  const nameFor = async (page) => {
    await page.waitForURL((url) => url.href !== "about:blank", { timeout: 5000 }).catch(() => {});
    const url = new URL(page.url());
    let kind = "page";
    for (const [app, site] of sites) if (page.url().startsWith((await site).address)) kind = app;
    const what = url.searchParams.get("panel") ?? (url.searchParams.has("audience") ? "audience" : null);
    kind = [kind, what].filter(Boolean).join("-").toLowerCase().replace(/[^a-z-]/g, "");
    counts.set(kind, (counts.get(kind) ?? 0) + 1);
    return `${kind}-${counts.get(kind)}`;
  };

  /** Takes a new page on: it comes to the front, as a new window does. */
  const welcome = (person, page) => {
    const window = { name: null, page, person, pointer: [WINDOW.width / 2, WINDOW.height / 2], addresses: 0, asked: new Set(), heard: 0 };
    page.on("dialog", (dialog) => person.ask({ kind: dialog.type(), says: dialog.message(), proposed: dialog.defaultValue(), window, dialog }));
    page.on("filechooser", (chooser) => person.ask({ kind: "chooser", says: "", proposed: "", window, chooser }));
    // What the page has asked of the program and not been answered: a window that waits is not still.
    page.on("websocket", (socket) => {
      const idOf = (frame) => /^\{"id":(\d+)/.exec(String(frame.payload).slice(0, 30))?.[1];
      socket.on("framesent", (frame) => void window.asked.add(idOf(frame)));
      socket.on("framereceived", (frame) => {
        window.asked.delete(idOf(frame));
        window.heard = Date.now();
      });
      socket.on("close", () => window.asked.clear());
    });
    page.on("pageerror", (error) => person.unseen.push(`error in the page: ${error.message}`));
    // What the content security policy refuses, the tester does not see: in the window of the program it would be missing.
    page.on("console", (message) => {
      if (isRefusal(message)) person.unseen.push(`refused by the policy of the page: ${message.text()}`);
    });
    page.on("crash", () => person.unseen.push("the page crashed"));
    page.on("close", () => {
      windows.delete(window.name);
      // The window under it comes to the front: the one opened last by the same person, else by anybody.
      if (desk.front === window) desk.front = [...windows.values()].reverse().find((one) => one.person === person) ?? [...windows.values()].pop() ?? null;
    });
    window.ready = nameFor(page).then((name) => {
      window.name = name;
      windows.set(name, window);
      desk.front = window;
    });
    person.opening.push(window.ready);
    return window;
  };

  /** Shows the window of a library that the program asks for: the one it has already, or a new one. */
  const library = async (person, { kind, path, from }) => {
    const { address } = await siteOf("library");
    const about = Object.entries({ kind, path, from }).map(([name, value]) => (value ? `&${name}=${encodeURIComponent(value)}` : ""));
    const wanted = `${address}?serve=${person.port}&addresses=keep${about.join("")}`;
    // As the program does (`crates/decker/src/apps/library.rs`): a file has one window, whichever document asks for it.
    const shows = ({ page }) => {
      const said = new URL(page.url()).searchParams;
      return page.url().startsWith(address) && said.get("kind") === kind && said.get("path") === (path ?? null);
    };
    const open = [...windows.values()].find((one) => one.person === person && shows(one));
    if (open) {
      await open.page.evaluate((from) => window.dispatchEvent(new CustomEvent("decker-asked", { detail: from })), from ?? null);
      return void (desk.front = open);
    }
    await (await person.context.newPage()).goto(wanted);
  };

  /** Starts the program of somebody, and their browser: two people do not share a clipboard. */
  const start = async (name, files) => {
    await mkdir(files, { recursive: true });
    const settings = join(folder, "settings", name);
    await mkdir(settings, { recursive: true });
    const port = await freePort();
    const said = createWriteStream(join(folder, `program-${name}.log`));
    const program = spawn(decker, ["serve", "--windows", "--port", String(port)], { cwd: files, stdio: ["ignore", "pipe", "pipe"], env: { ...process.env, DECKER_SETTINGS_FOLDER: settings } });
    program.stderr.pipe(said);
    const person = { name, files, port, program, box: null, unseen: [], opening: [], hearers: new Set() };
    await new Promise((resolve, reject) => {
      createInterface({ input: program.stdout }).on("line", (line) => {
        // The first line says that it listens; the others ask for the window of a library.
        resolve();
        if (line.startsWith("{")) person.opening.push(library(person, JSON.parse(line).library));
      });
      program.once("error", () => reject(new Error(`cannot run ${decker}: build it with cargo build -p decker`)));
    });
    program.once("exit", (code, signal) => (person.isGone = `The program of ${name} has stopped (${signal ?? code}).`));
    /** A question of the system waits, and every action stops until it is answered. */
    person.ask = (box) => {
      person.box = box;
      for (const hear of person.hearers) hear();
    };
    // Nothing of a trial reaches the network.
    const args = ["--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost"];
    person.browser = await chromium.launch({ executablePath: process.env.DECKER_CHROMIUM || undefined, args });
    person.context = await person.browser.newContext({ viewport: WINDOW, deviceScaleFactor: 1, locale: "en-GB", permissions: ["clipboard-read", "clipboard-write"] });
    person.context.on("page", (page) => welcome(person, page));
    people.set(name, person);
    return person;
  };

  return Object.assign(desk, {
    start,
    /** Opens an app for somebody, on its start screen or on a file. */
    async open(person, app, path) {
      const { address } = await siteOf(app);
      // Write and Stage open the window of a library: its page is made while the tester looks.
      if (app !== "library") void siteOf("library");
      // Stage opens Talk by itself, and must know where it is.
      const talk = app === "stage" ? `&talk=${encodeURIComponent((await siteOf("talk")).address)}` : "";
      const opened = path ? `&open=${encodeURIComponent(path)}` : "";
      const page = await person.context.newPage();
      await page.goto(`${address}?serve=${person.port}&addresses=keep${opened}${talk}`);
      await this.opened(person);
      return desk.front;
    },
    /** Waits until the windows that are being opened for somebody have a name; one may open another. */
    async opened(person) {
      while (person.opening.length > 0) await Promise.all(person.opening.splice(0));
    },
    /** The addresses the app has given to the system's web browser since the last time. */
    async addressesOf(window) {
      const all = await window.page.evaluate(() => globalThis.deckerAddresses ?? []);
      return all.slice(window.addresses, (window.addresses = all.length));
    },
    async stop() {
      for (const person of people.values()) {
        await person.browser.close();
        person.program.kill();
      }
      for (const made of sites.values()) {
        const { site, outDir } = await made;
        site.httpServer.closeAllConnections();
        await new Promise((done) => site.httpServer.close(done));
        if (outDir) await rm(outDir, { recursive: true, force: true });
      }
    },
  });
}

/** The name of a file as the title of a question shows it. */
export const nameOf = (path) => basename(path);
