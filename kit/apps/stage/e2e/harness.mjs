// What the end-to-end tests of decker Stage share: they start `decker serve` and the
// built page of decker Stage, open a browser, and give each test a fresh copy of a
// presentation.
//
// The tests drive the real thing, from a click in the browser to the file on disk; only
// the Tauri window is replaced by a browser page. This is the approach of Write's tests
// (kit/apps/write/e2e/harness.mjs).
//
// Run them with `npm run e2e` in kit/apps/stage (after `cargo build -p decker`).
// Two environment variables can help:
//   DECKER           the `decker` program (default: kit/target/debug/decker)
//   DECKER_CHROMIUM  the Chromium to use (default: the one Playwright installed)

import { spawn } from "node:child_process";
import { cp, mkdtemp, rm, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { freePort, launch, servePage } from "../../ui/e2e/page.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const app = join(here, "..");
/** The program under test. */
export const decker = process.env.DECKER ?? join(app, "../../target/debug/decker");
/** The sample presentation: three slides, a theme, a picture, notations, a bibliography. */
export const sample = join(app, "../../crates/decker-typeset/tests/samples/talk");

/**
 * Starts everything. Returns what the tests need, and `stop` to end it all. `env` is added to the variables of the
 * program.
 */
export async function start({ env = {} } = {}) {
  const servePort = await freePort();
  // The person's settings and macros are kept in a folder made for the run.
  const settingsFolder = await mkdtemp(join(tmpdir(), "decker-e2e-config-"));
  let serve;
  /** Starts the program that holds the documents. */
  const startServe = async () => {
    serve = spawn(decker, ["serve", "--assistants", "--port", String(servePort)], {
      stdio: ["ignore", "pipe", "inherit"],
      env: { ...process.env, DECKER_SETTINGS_FOLDER: settingsFolder, ...env },
    });
    // `decker serve` prints one line once it listens.
    await new Promise((resolve, reject) => {
      serve.stdout.once("data", resolve);
      serve.once("error", () => reject(new Error(`cannot run ${decker}: build it with cargo build -p decker`)));
    });
  };
  await startServe();

  const site = await servePage(app);
  const address = site.address;
  const browser = await launch();

  return {
    /** The folder the host keeps the person's settings and macros in during this run. */
    settingsFolder,
    /**
     * Opens a fresh copy of the sample presentation in a new page of the browser. Gives
     * the page, the path of its presentation.toml and its folder. `scale` is the
     * device scale factor (2 for screenshots); `prepare` is called with the page before it loads;
     * `change` gives the text of the presentation to open instead of the sample's.
     */
    async open(scale = 1, prepare = async () => {}, change = (text) => text) {
      const folder = await mkdtemp(join(tmpdir(), "decker-stage-e2e-"));
      await cp(sample, folder, { recursive: true });
      const own = join(folder, "presentation.toml");
      await writeFile(own, change(await readFile(own, "utf8")));
      const permissions = ["clipboard-read", "clipboard-write"];
      const page = await browser.newPage({ viewport: { width: 1300, height: 860 }, deviceScaleFactor: scale, permissions });
      // An error in the page fails the test that caused it.
      page.on("pageerror", (error) => {
        throw error;
      });
      await prepare(page, folder);
      await page.goto(`${address}?serve=${servePort}&addresses=keep&open=${encodeURIComponent(folder)}`);
      await page.waitForSelector(".sheet img");
      return { page, file: join(folder, "presentation.toml"), folder };
    },
    /** A new page on the start screen, with nothing open. `prepare` is called with the page before it loads. */
    async startScreen(scale = 1, prepare = async () => {}) {
      const page = await browser.newPage({ viewport: { width: 1300, height: 860 }, deviceScaleFactor: scale });
      page.on("pageerror", (error) => {
        throw error;
      });
      await prepare(page);
      await page.goto(`${address}?serve=${servePort}&addresses=keep`);
      return page;
    },
    /** The program dies in the middle of the work, as in a power cut, and is started again. */
    async crash() {
      const gone = new Promise((resolve) => serve.once("exit", resolve));
      serve.kill("SIGKILL");
      await gone;
      await startServe();
    },
    /** Opens in a new page what is on the disk already: a folder, or a file of decker. */
    async openAt(path) {
      const page = await browser.newPage({ viewport: { width: 1300, height: 900 } });
      page.on("pageerror", (error) => {
        throw error;
      });
      await page.goto(`${address}?serve=${servePort}&addresses=keep&open=${encodeURIComponent(path)}`);
      await page.waitForSelector(".sheet img");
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
