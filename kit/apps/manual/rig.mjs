// Opens decker Write, Stage, Talk and Library in a browser for the pictures of the manual.
//
// It is the approach of the browser tests (`kit/apps/*/e2e/harness.mjs`): `decker serve`
// holds the documents, the built page of an app is shown in Chromium, and nothing but the
// Tauri window is missing. The differences: all the apps at once, a window of one size
// seen at two pixels a point, and the sample paper and talk of the manual (`samples/`).
//
//   DECKER           the `decker` program (default: kit/target/debug/decker)
//   DECKER_CHROMIUM  the Chromium to use (default: the one Playwright installed)

import { spawn } from "node:child_process";
import { cp, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { launch } from "../ui/e2e/page.mjs";
import { build, preview } from "vite";

/** The folder `kit/apps`. */
export const apps = fileURLToPath(new URL("..", import.meta.url));
/** The sample paper and the sample talk. */
export const samples = fileURLToPath(new URL("samples", import.meta.url));
const decker = process.env.DECKER ?? join(apps, "../target/debug/decker");

/** The size of the windows in the pictures, in points. */
export const WINDOW = { width: 1280, height: 800 };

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

/** Builds and serves the page of an app; gives its address and how to stop it. */
async function serveApp(name, work) {
  const root = join(apps, name);
  const outDir = join(work, `page-${name}`);
  await build({ root, logLevel: "warn", build: { outDir, emptyOutDir: true } });
  const site = await preview({ root, logLevel: "warn", build: { outDir }, preview: { port: await freePort(), strictPort: true } });
  return { address: site.resolvedUrls.local[0], stop: () => new Promise((done) => site.httpServer.close(done)) };
}

/**
 * Starts `decker serve`, the pages of the apps and the browser. `config` holds files to put
 * in the settings folder of the run (`{ "settings.toml": "…" }`).
 */
export async function start(config = {}) {
  // Everything is under one folder, whose name shows in no picture.
  const work = await mkdtemp(join(tmpdir(), "decker-manual-"));
  const settingsFolder = join(work, "config");
  await mkdir(settingsFolder);
  for (const [name, content] of Object.entries(config)) await writeFile(join(settingsFolder, name), content);
  const servePort = await freePort();
  const serve = spawn(decker, ["serve", "--port", String(servePort), "--assistants"], {
    stdio: ["ignore", "pipe", "inherit"],
    env: { ...process.env, DECKER_SETTINGS_FOLDER: settingsFolder },
  });
  await new Promise((resolve, reject) => {
    serve.stdout.once("data", resolve);
    serve.once("error", () => reject(new Error(`cannot run ${decker}: build it with cargo build -p decker`)));
  });
  const sites = {};
  const stopServers = async () => {
    for (const site of Object.values(sites)) await site.stop();
    serve.kill();
    await rm(work, { recursive: true, force: true });
  };
  let browser;
  try {
    for (const name of ["write", "stage", "talk", "library"]) sites[name] = await serveApp(name, work);
    browser = await launch().catch((error) => {
      const why = error.message.split("\n")[0];
      throw new Error(`cannot start Chromium: ${why}\nInstall it with npx playwright install chromium, or give the path of one in DECKER_CHROMIUM.`);
    });
  } catch (error) {
    // A server left running would keep the script from ending.
    await stopServers();
    throw error;
  }
  let copies = 0;
  let paper;

  return {
    work,
    /** The `decker` program. */
    decker,
    settingsFolder,
    /** A fresh copy of a sample (`pendulum`, `pendulum-talk`), in a folder of that name. */
    async copy(name) {
      const folder = join(work, `copy-${++copies}`, name);
      await cp(join(samples, name), folder, { recursive: true });
      return folder;
    },
    /** Opens the sample paper in a window that stays, for what the pictures of decker Library say of it: two would be told apart by their folders. */
    async openPaper() {
      paper ??= this.copy("pendulum").then((folder) => this.open("write", folder));
      await paper;
    },
    /**
     * Opens an app, on its start screen or on the file or folder `path`. Gives the page.
     * `storage` is what the app remembers from one run to the next (its local storage);
     * `size` another size of window.
     */
    async open(app, path = null, { storage = { "decker.author": "Ana Lopes" }, size = WINDOW, query = "" } = {}) {
      const context = await browser.newContext({
        viewport: size,
        deviceScaleFactor: 2,
        locale: "en-GB",
        permissions: ["clipboard-read", "clipboard-write"],
      });
      const page = await context.newPage();
      await context.addInitScript((kept) => {
        for (const [key, value] of Object.entries(kept)) if (localStorage.getItem(key) === null) localStorage.setItem(key, value);
      }, storage);
      page.on("pageerror", (error) => console.error(`error in ${app}:`, error.message));
      const opened = path === null ? "" : `&open=${encodeURIComponent(path)}`;
      const talk = `&talk=${encodeURIComponent(sites.talk.address)}`;
      await page.goto(`${sites[app].address}?serve=${servePort}&addresses=keep${opened}${talk}${query}`);
      if (path !== null) await page.waitForSelector(app === "talk" ? "[data-screen=current] img" : ".sheet img");
      return page;
    },
    /**
     * Opens decker Library on a copy of the sample library, which becomes the person's own.
     * `kind` is `Bibliography`, `Notations` or `Pictures`. Gives the page and the folder of the copy.
     */
    async library(kind, name) {
      const folder = await this.copy("library");
      const path = join(folder, name);
      // An entry of the sample names a paper: only whether it is there shows.
      await mkdir(join(folder, "papers"), { recursive: true });
      await writeFile(join(folder, "papers", "marsh2021.pdf"), "%PDF-1.4\n");
      // Two pictures of the library are those of the sample paper.
      if (kind === "Pictures") await cp(join(samples, "pendulum", "figures"), join(folder, "pictures"), { recursive: true });
      const page = await this.open("library", null, { query: `&kind=${kind}&path=${encodeURIComponent(path)}` });
      await page.getByRole("button", { name: "Use as my library" }).click();
      await page.getByText("My library", { exact: true }).waitFor();
      // The sentence that says so would lie over the picture.
      await page.locator(".toast button").click();
      return { page, folder };
    },
    /** Makes a copy of the small library, which lacks some of the paper's entries and notations, the person's own. */
    async smallLibrary() {
      const folder = await this.copy("small-library");
      const line = (key, name) => `${key} = ${JSON.stringify(join(folder, name))}\n`;
      const text = line("bibliography_library", "library.bib") + line("notations_library", "notations.toml");
      await writeFile(join(settingsFolder, "settings.toml"), text);
    },
    /** Forgets the settings, and the libraries and macros with them: a picture does not depend on those before it. */
    async forgetSettings() {
      await rm(join(settingsFolder, "macros"), { recursive: true, force: true });
      await rm(join(settingsFolder, "settings.toml"), { force: true });
    },
    async stop() {
      await browser.close();
      await stopServers();
    },
  };
}
