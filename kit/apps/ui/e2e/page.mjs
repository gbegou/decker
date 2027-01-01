// What the browser tests of the four apps share to show the page: the built page behind an
// address, and the browser.
//
// The page is built once for a whole run (`run.mjs`, which `npm run e2e` starts, gives the
// folder in DECKER_PAGE). A test file started alone (`node --test e2e/one.test.mjs`) builds
// its own, in a folder of its own: two files that build at the same time in one folder would
// each find the other's scripts gone.
//
// With DECKER_COVERAGE set to a folder, what each page ran is written there, for
// `coverage.mjs` (`npm run e2e:coverage` in kit/apps).

import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";
import { build, preview } from "vite";

/** A port nothing listens on: the system picks one, and it is given back at once. */
export function freePort() {
  return new Promise((resolve) => {
    const server = createServer();
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

/** Builds the page of the app in the folder `app` and gives the folder it is built in. */
export async function buildPage(app) {
  const outDir = await mkdtemp(join(tmpdir(), "decker-e2e-page-"));
  // The map from the built scripts to the sources is only needed to count what ran.
  const sourcemap = process.env.DECKER_COVERAGE ? "inline" : false;
  await build({ root: app, logLevel: "warn", build: { outDir, emptyOutDir: true, sourcemap } });
  return outDir;
}

/** Shows the page of the app in the folder `app`. Gives its `address`, and `stop`. */
export async function servePage(app) {
  const outDir = process.env.DECKER_PAGE ?? (await buildPage(app));
  const site = await preview({ root: app, logLevel: "warn", build: { outDir }, preview: { port: await freePort(), strictPort: true } });
  return {
    address: site.resolvedUrls.local[0],
    async stop() {
      // `close` waits for the connections a browser keeps open for the next request: they are cut.
      const closed = new Promise((resolve) => site.httpServer.close(resolve));
      site.httpServer.closeAllConnections();
      await closed;
      if (!process.env.DECKER_PAGE) await rm(outDir, { recursive: true, force: true });
    },
  };
}

/** Whether a line of the console says that the content security policy of the page refused something. */
export const isRefusal = (message) => message.type() === "error" && message.text().includes("Content Security Policy");

/** What each page was refused by its content security policy: its texts, by page. */
const refused = new WeakMap();

/** What a page was refused, for a test that asks for it: it is no longer a fault. */
export function refusals(page) {
  const own = refused.get(page) ?? [];
  own.expected = true;
  refused.set(page, own);
  return own;
}

/**
 * The browser, noting what the policy of a page (kit/apps/policy.mjs) refuses it. A file whose pages were refused something
 * fails, even when nothing else shows it: in the window of the program, that thing would be missing.
 */
function watched(browser) {
  const all = [];
  const newContext = browser.newContext.bind(browser);
  const close = browser.close.bind(browser);
  browser.newContext = async (options) => {
    const context = await newContext(options);
    context.on("console", (message) => {
      if (!isRefusal(message)) return;
      const page = message.page();
      const own = refused.get(page) ?? [];
      refused.set(page, own);
      if (own.length === 0) all.push(own);
      own.push(message.text());
    });
    return context;
  };
  browser.close = async () => {
    await close();
    for (const text of all.filter((own) => !own.expected).flat()) {
      console.error(`refused by the policy of the page: ${text}`);
      process.exitCode = 1;
    }
  };
  return browser;
}

/** Starts the browser of the tests. Its `close` first writes what the pages ran, if asked to. */
export async function launch() {
  const browser = watched(await chromium.launch({ executablePath: process.env.DECKER_CHROMIUM || undefined }));
  return process.env.DECKER_COVERAGE ? counted(browser, process.env.DECKER_COVERAGE) : browser;
}

/** The browser, noting what each page it opens runs in files of the folder `into`. */
function counted(browser, into) {
  const pages = new Set();
  const newContext = browser.newContext.bind(browser);
  const close = browser.close.bind(browser);
  const keep = async (page) => {
    pages.delete(page);
    // A page that is already closed has nothing left to say.
    const ran = await page.coverage.stopJSCoverage().catch(() => []);
    await mkdir(into, { recursive: true });
    await writeFile(join(into, `${randomUUID()}.json`), JSON.stringify(ran));
  };
  // Playwright's own `newPage` goes through `newContext`, and so do the windows a page opens.
  browser.newContext = async (options) => {
    const context = await newContext(options);
    const newPage = context.newPage.bind(context);
    // A window the page opens (the audience's of decker Talk) counts from when it is seen: what
    // it ran before that is missing.
    context.on("page", (page) => {
      if (pages.has(page)) return;
      pages.add(page);
      void page.coverage.startJSCoverage({ resetOnNavigation: false }).catch(() => pages.delete(page));
    });
    context.newPage = async () => {
      const page = await newPage();
      const closePage = page.close.bind(page);
      page.close = async (...given) => {
        if (pages.has(page)) await keep(page);
        return closePage(...given);
      };
      return page;
    };
    return context;
  };
  browser.close = async () => {
    await Promise.all([...pages].map(keep));
    return close();
  };
  return browser;
}

/**
 * The first page shown in a window, or in a part of it, as SVG text. The address of a picture is given back as soon as
 * a newer one takes its place: when the page is drawn again between finding the picture and
 * reading it, its address leads nowhere ("Failed to fetch"), and the picture that took its place
 * is read. An address that stays dead is a fault of the program, and fails the test.
 */
export async function firstSheet(where) {
  for (let left = 40; ; left -= 1) {
    const image = where.locator(".sheet img").first();
    const svg = await image.evaluate((img) => fetch(img.src).then((read) => read.text(), () => null));
    if (svg !== null) return svg;
    if (left === 0) throw new Error("the picture of the first page has an address that leads nowhere");
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}

/**
 * Has what the session draws (the "deltas") reach the page half a second late, as on a slow
 * machine: what the window shows until then is seen. Called before the page loads.
 */
export const latePages = (page) => lateMessages(page, '"type":"(Slide)?Delta"');

/** Has the messages of the session that match a pattern reach the page late: by half a second, or `by` milliseconds. */
export async function lateMessages(page, pattern, by = 500) {
  await page.addInitScript(({ late, by }) => {
    const own = Object.getOwnPropertyDescriptor(WebSocket.prototype, "onmessage");
    Object.defineProperty(WebSocket.prototype, "onmessage", {
      ...own,
      set(hear) {
        own.set.call(this, (message) => {
          if (new RegExp(late).test(message.data)) setTimeout(() => hear.call(this, message), by);
          else hear.call(this, message);
        });
      },
    });
  }, { late: pattern, by });
}

/**
 * Has what the page asks of the session leave late when it matches a pattern, by `by` milliseconds: the answer comes late,
 * and in its order, as when a file is large. Called before the page loads.
 */
export async function lateCalls(page, pattern, by) {
  await page.addInitScript(({ late, by }) => {
    const send = WebSocket.prototype.send;
    WebSocket.prototype.send = function (message) {
      if (new RegExp(late).test(message)) setTimeout(() => send.call(this, message), by);
      else send.call(this, message);
    };
  }, { late: pattern, by });
}

/**
 * Lets what the page asks of the session be kept back, then sent all at once ([`atOnce`]): the keys of someone who
 * types faster than the pages are made. Called before the page loads.
 */
export async function keepsBack(page) {
  await page.addInitScript(() => {
    const send = WebSocket.prototype.send;
    window.keptBack = null;
    WebSocket.prototype.send = function (message) {
      if (window.keptBack) window.keptBack.push(() => send.call(this, message));
      else send.call(this, message);
    };
  });
}

/** Does something, whose keys reach the session together: none finds the pages of the one before made. */
export async function atOnce(page, does) {
  await page.evaluate(() => (window.keptBack = []));
  await does();
  await page.evaluate(() => {
    const all = window.keptBack;
    window.keptBack = null;
    all.forEach((one) => one());
  });
}

/** More words than a line has room for: what they do to the lines, the pages do not show at once. */
const MANY = " and then many more words than there is room for on one line, so that the text goes on over the next lines";

/** Letters, and right after them a key that goes by lines, then more letters: what a person can type in a second. */
export const BY_LINES = [
  [MANY, "Home", "=1=", "End", "=2="],
  ["s tried", "Home", "=3=", "End", "=4="],
  [MANY, "ArrowUp", "=5=", "ArrowDown", "End", "=6="],
  [MANY, "ArrowUp", "ArrowUp", "=7=", "ArrowDown", "=8="],
  [MANY, "Shift+Home", "=9="],
];

/** Types letters and presses keys, in turn; `rest` is waited for before each. */
export async function typesAndPresses(page, all, rest = async () => {}) {
  for (const one of all) {
    await rest();
    if (/^(Shift\+)?(Home|End|Arrow\w+)$/.test(one)) await page.keyboard.press(one);
    else await page.keyboard.type(one);
  }
}
