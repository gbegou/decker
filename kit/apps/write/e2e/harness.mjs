// What the end-to-end tests share: they start `decker serve` and the built page of
// decker Write, open a browser, and give each test a fresh copy of a document.
//
// The tests drive the real thing, from a key press in the browser to the file on
// disk; only the Tauri window is replaced by a browser page.
//
// Run them with `npm run e2e` in kit/apps (after `cargo build -p decker`).
// The host is told to keep the person's settings (their word list, their dictionaries) in a
// folder made for the run (DECKER_SETTINGS_FOLDER), so that no test touches the real ones.
// Links are never opened: the page is told `addresses=keep`, and notes in
// `globalThis.deckerAddresses` what it would have opened (see `addressOpener`).
// Two environment variables can help:
//   DECKER           the `decker` program (default: kit/target/debug/decker)
//   DECKER_CHROMIUM  the Chromium to use (default: the one Playwright installed)

import { spawn } from "node:child_process";
import { mkdir, mkdtemp, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { freePort, launch, servePage } from "../../ui/e2e/page.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const app = join(here, "..");
const decker = process.env.DECKER ?? join(app, "../../target/debug/decker");

/**
 * Starts everything. Returns what the tests need, and `stop` to end it all. `env`: variables of the environment for
 * the program that holds the documents.
 */
export async function start({ env = {} } = {}) {
  const servePort = await freePort();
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
    /** The folder the host keeps the person's settings in during this run. */
    settingsFolder,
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
      for (const [name, content] of Object.entries(others)) {
        await mkdir(dirname(join(folder, name)), { recursive: true });
        await writeFile(join(folder, name), content);
      }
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
    /** The program dies in the middle of the work, as in a power cut, and is started again. */
    async crash() {
      const gone = new Promise((resolve) => serve.once("exit", resolve));
      serve.kill("SIGKILL");
      await gone;
      await startServe();
    },
    /** The start screen, with nothing open. */
    async nothingOpen() {
      const page = await browser.newPage({ viewport: { width: 1300, height: 900 } });
      page.on("pageerror", (error) => {
        throw error;
      });
      await page.goto(`${address}?serve=${servePort}&addresses=keep`);
      return page;
    },
    /** Opens in a new page what is on the disk already: a folder, or a file of decker. `prepare` as in `open`. */
    async openAt(path, prepare = async () => {}) {
      const page = await browser.newPage({ viewport: { width: 1300, height: 900 } });
      page.on("pageerror", (error) => {
        throw error;
      });
      await prepare(page);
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
