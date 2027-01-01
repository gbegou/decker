// What the smoke tests of the real apps share: they start a built app in its own
// window and drive it through WebDriver.
//
// The end-to-end tests in each app's `e2e/` run the front end in Chromium against
// `decker serve`. The app shows it in the web view of the system instead (WebKitGTK on
// Linux) and talks to Rust through Tauri. A smoke test checks that this path works: the
// window opens, the page loads without an error, calls go through `invoke`, pushes come
// back as events.
//
// It needs:
// - the program built with the pages inside: `npm run build` in kit/apps, then
//   `cargo build -p decker --features custom-protocol` in kit (without the feature, an app
//   shows the page of `npm run dev` instead). DECKER_PROGRAM names another one: the `decker` of an
//   installation;
// - on Linux, `tauri-driver` (`cargo install tauri-driver`) and the driver of the web view,
//   `WebKitWebDriver` (package `webkit2gtk-driver`);
// - on Windows, `msedgedriver.exe` of the same version as the WebView2 runtime, on the PATH
//   or named by DECKER_NATIVE_DRIVER (the CI workflow `.github/workflows/kit.yml` shows how
//   to get it);
// - a screen: on Linux without one (no DISPLAY), the test starts itself again under
//   `xvfb-run`. Windows always has one.
//
// The app runs in debug mode, with its settings and its logs in a folder of their own. What a
// person would send us is written at the end of every run, passed or not: the zip of "Save a
// diagnostics file…", in `diagnostics/` of DECKER_SHOTS. The text is also printed, with the end
// of the log when the test fails: see docs/dev/diagnosing.md for how to read it.
//
// It speaks the WebDriver protocol directly: a few HTTP requests. Real mouse and keyboard
// input, as a person's, is in desktop.mjs.

import { spawn, spawnSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, readlinkSync } from "node:fs";
import { cp, mkdir, mkdtemp, readdir, readFile, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as desktop from "./desktop.mjs";

/** What the name of a program ends with. */
const END = process.platform === "win32" ? ".exe" : "";

/** The `decker` command, as typed in a terminal. */
export const decker =
  process.env.DECKER_PROGRAM ?? join(dirname(fileURLToPath(import.meta.url)), `../../../target/debug/decker${END}`);

/** The program of an app (`write`): installed on Windows, `decker.exe` is only the door of the terminal,
 *  and each app has a name of its own beside it (docs/dev/installer.md). */
export function programOf(app) {
  const named = join(dirname(decker), `decker-${app}.exe`);
  return existsSync(named) ? named : decker;
}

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
 * Starts the test again under a virtual screen when there is no screen, and gives
 * whether it did (the caller then stops: the run under `xvfb-run` does the work).
 */
export function onAScreen({ width = 1600 } = {}) {
  // Only Linux may be without a screen (a server, CI).
  if (process.platform !== "linux" || process.env.DISPLAY || process.env.WAYLAND_DISPLAY) return false;
  // The screen is large enough for the windows of the apps, in full color, and stays as it is between two programs.
  const run = spawnSync("xvfb-run", ["-a", "-s", `-screen 0 ${width}x1000x24 -noreset`, process.execPath, ...process.argv.slice(1)], {
    stdio: "inherit",
  });
  if (run.error) throw new Error("no screen, and no xvfb-run to make one: install the package xvfb");
  process.exitCode = run.status ?? 1;
  return true;
}

/** How many things were waited for in vain, which numbers the pictures. */
let vain = 0;

/** Waits until a function gives something true, and returns it. */
export async function until(check, what = "the expected state", patience = 30000) {
  const end = Date.now() + patience;
  for (;;) {
    const found = await check().catch(() => null);
    if (found) return found;
    if (Date.now() > end) {
      // The screen as it is now: the windows are closed once the test has failed.
      const shots = process.env.DECKER_SHOTS;
      if (shots && patience >= 30000) desktop.screenshot(join(shots, `in-vain-${process.pid}-${++vain}.png`));
      throw new Error(`waited in vain for ${what}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
}

/**
 * Collects what goes wrong in a page from now on: errors thrown, promises rejected,
 * `console.error`. What failed before this runs shows as a page that does not appear.
 */
const WATCH = `
  if (!window.__smokeErrors) {
    window.__smokeErrors = [];
    const keep = (what) => window.__smokeErrors.push(String(what));
    window.addEventListener("error", (event) => keep(event.message || event.error));
    window.addEventListener("unhandledrejection", (event) => keep(event.reason && (event.reason.message || event.reason)));
    const error = console.error.bind(console);
    console.error = (...parts) => { keep(parts.join(" ")); error(...parts); };
  }
`;

/**
 * Starts `tauri-driver`, which starts the app itself when a session is asked for. Gives the
 * address to send requests to, what to ask for, and how to end what was started.
 */
async function underTauriDriver(program, args, environment) {
  const [port, nativePort] = [await freePort(), await freePort()];
  const driverProcess = spawn("tauri-driver", ["--port", String(port), "--native-port", String(nativePort)], {
    stdio: ["ignore", "ignore", "inherit"],
    // GTK keeps the settings of its dialogs in dconf, which needs a session bus that a
    // virtual screen does not have: kept in memory instead.
    env: { ...environment, GSETTINGS_BACKEND: "memory" },
  });
  driverProcess.once("error", () => {
    throw new Error("tauri-driver is not installed: cargo install tauri-driver");
  });
  return {
    address: `http://127.0.0.1:${port}`,
    capabilities: { "tauri:options": { application: program, args } },
    end: () => driverProcess.kill(),
  };
}

/**
 * On Windows, starts the app as the system does (its own process, its arguments as they are)
 * with a debugging port open in its web view, then `msedgedriver` attached to that port.
 * `tauri-driver` is not used there: msedgedriver would start the app, and it writes `--` in
 * front of the path of the document, which the app then takes for an option. The app opens
 * the port only because of DECKER_DRIVEN (see kit/crates/decker-host/src/webview.rs).
 */
async function underEdgeDriver(program, args, environment) {
  const [port, appPort] = [await freePort(), await freePort()];
  const appProcess = spawn(program, args, {
    stdio: "ignore",
    env: {
      ...environment,
      DECKER_DRIVEN: "1",
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${appPort}`,
      // Fresh for each run: no window sizes or settings left by another.
      WEBVIEW2_USER_DATA_FOLDER: await mkdtemp(join(tmpdir(), "decker-webview-")),
    },
  });
  appProcess.once("error", (error) => {
    throw new Error(`the app does not start: ${error.message}`);
  });
  const options = [`--port=${port}`];
  if (process.env.DECKER_SHOTS) options.push("--verbose", "--append-log", `--log-path=${join(process.env.DECKER_SHOTS, "msedgedriver.log")}`);
  const driverProcess = spawn(process.env.DECKER_NATIVE_DRIVER ?? "msedgedriver", options, { stdio: ["ignore", "ignore", "inherit"] });
  driverProcess.once("error", () => {
    throw new Error("msedgedriver is not installed: see docs/dev/building.md");
  });
  const pages = () => fetch(`http://127.0.0.1:${appPort}/json/list`).then((answer) => answer.json());
  // The first window WebView2 makes on a machine takes 7 to 13 s, and once took more than half a
  // minute in CI (measured: docs/dev/installer.md, "The first start on a new Windows machine").
  const began = Date.now();
  await until(async () => (await pages()).some((page) => page.type === "page"), "the app's web view", 90000);
  const took = Date.now() - began;
  if (took > 10000) console.log(`slow: the web view answered after ${Math.round(took / 1000)} s`);
  return {
    address: `http://127.0.0.1:${port}`,
    capabilities: { browserName: "webview2", "ms:edgeOptions": { debuggerAddress: `127.0.0.1:${appPort}` } },
    end() {
      driverProcess.kill();
      // With the processes of its web view (/T).
      spawnSync("taskkill", ["/PID", String(appProcess.pid), "/T", "/F"], { stdio: "ignore" });
    },
  };
}

/**
 * Starts an app (`write`, `stage`, `talk` or `library`) with these arguments and a WebDriver
 * server for its web view. Gives an object to drive its windows; `stop()` ends it. `beside` is an app
 * started before, whose settings it shares: the two then find each other, as those of one person.
 */
export async function startApp(name, args = [], beside = null) {
  const settingsFolder = beside?.settingsFolder ?? (await mkdtemp(join(tmpdir(), "decker-smoke-config-")));
  const environment = { DECKER_DEBUG: "1", ...process.env, DECKER_SETTINGS_FOLDER: settingsFolder };
  // What the web view keeps for a page (the recent files) goes beside them, not with that of the person who runs the test.
  if (process.platform === "linux") environment.XDG_DATA_HOME = join(settingsFolder, "data");
  const started = await (process.platform === "win32" ? underEdgeDriver : underTauriDriver)(programOf(name), [name, ...args], environment);
  const { address } = started;

  /** Sends a WebDriver request and gives the `value` of its answer. */
  async function request(method, path, body) {
    const answer = await fetch(address + path, {
      method,
      headers: { "content-type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const { value } = await answer.json();
    if (value?.error) throw new Error(`${value.error}: ${value.message}`);
    return value;
  }

  // The driver needs a moment before it listens.
  await until(() => fetch(`${address}/status`).then(() => true), "the WebDriver server");
  const created = await request("POST", "/session", {
    capabilities: { alwaysMatch: started.capabilities },
  });
  const session = `/session/${created.sessionId}`;

  const app = {
    request,
    /** The folder of the settings, the logs and the door for assistants of this run. */
    settingsFolder,
    /** Runs JavaScript in the window driven and gives what it returns. */
    run: (script, ...args) => request("POST", `${session}/execute/sync`, { script, args }),
    /**
     * Runs JavaScript that ends by calling its last argument (`done`) with the answer:
     * for what has to wait for a promise, such as `invoke`.
     */
    runAsync: (script, ...args) => request("POST", `${session}/execute/async`, { script, args }),
    /** Waits until a script returns something true in the window driven. */
    until: (script, what, patience) => until(() => app.run(script), what, patience),
    /** Starts collecting the errors of the window driven. */
    watch: () => app.run(WATCH),
    /** The errors collected in the window driven since `watch`. */
    errors: () => app.run("return window.__smokeErrors || []"),
    /** The WebDriver id of the first element a CSS selector finds. */
    async element(selector) {
      const found = await request("POST", `${session}/element`, { using: "css selector", value: selector });
      return Object.values(found)[0];
    },
    /** Types text in the element a CSS selector finds. */
    async type(selector, text) {
      await request("POST", `${session}/element/${await app.element(selector)}/value`, { text });
    },
    /** Clicks with the mouse on the element a CSS selector finds, as a person does. */
    async click(selector) {
      // The panels come a moment after the page.
      await app.until(`return document.querySelector(${JSON.stringify(selector)}) !== null`, `${selector} to click`);
      await request("POST", `${session}/element/${await app.element(selector)}/click`, {});
    },
    /** Presses and releases a key in the window driven; `key` is a WebDriver key (`KEYS`). */
    async press(key) {
      const actions = [{ type: "keyDown", value: key }, { type: "keyUp", value: key }];
      await request("POST", `${session}/actions`, { actions: [{ type: "key", id: "keyboard", actions }] });
    },
    /** Makes the window driven as large as the screen, so that all of it can be clicked. */
    maximize: () => request("POST", `${session}/window/maximize`, {}).catch(() => {}),
    /** The windows of the app, by their WebDriver handles. */
    windows: () => request("GET", `${session}/window/handles`),
    /** Drives another window from now on. */
    switchTo: (handle) => request("POST", `${session}/window`, { handle }),
    /** Saves a picture of the window driven, as PNG. */
    async shot(path) {
      await writeFile(path, await request("GET", `${session}/screenshot`), "base64");
    },
    /**
     * The point of the screen at the middle of the part of an element that shows, in pixels:
     * where a real click (desktop.mjs) lands on it; or a point at other parts of its width and height. The page's place in the window is the
     * window's frame: the borders are the same on the left, right and bottom; the title bar
     * is the rest of the height. A screen scaled above 100% is not taken into account.
     */
    async screenPoint(selector, { across = 0.5, down = 0.5 } = {}) {
      const script = `
        const box = document.querySelector(arguments[0]).getBoundingClientRect();
        const left = Math.max(box.left, 0), right = Math.min(box.right, innerWidth);
        const top = Math.max(box.top, 0), bottom = Math.min(box.bottom, innerHeight);
        const border = (outerWidth - innerWidth) / 2;
        // GTK counts in the pixels of the page (GDK_SCALE), the mouse in the dots of the screen.
        const dots = /Linux/.test(navigator.userAgent) ? devicePixelRatio : 1;
        return {
          x: dots * (screenX + border + left + (right - left) * arguments[1]),
          y: dots * (screenY + (outerHeight - innerHeight - border) + top + (bottom - top) * arguments[2]),
        };`;
      return app.run(script, selector, across, down);
    },
    /** Clicks an element with the system's mouse, as a person does (desktop.mjs). */
    async realClick(selector) {
      const { x, y } = await app.screenPoint(selector);
      desktop.click(x, y);
    },
    /** Saves a picture of the whole screen (every window): see `desktop.screenshot`. */
    screen: (path) => desktop.screenshot(path),
    /**
     * Asks for a dialog of the system with `ask` (which gives a promise), waits until
     * its window is on the screen, takes a picture of the screen if `path` is given,
     * and closes the dialog with Escape. Gives what `ask` answered.
     */
    async cancelDialog(ask, path) {
      const before = desktop.windowCount();
      const asked = ask();
      await until(async () => desktop.dialogShown(before), "the dialog's window");
      if (path) app.screen(path);
      desktop.focusDialog();
      desktop.press("Escape");
      return within(asked, "the dialog to close");
    },
    /**
     * Fills in a file dialog asked for by `ask`: waits for it, pastes `path` into its name
     * box and presses Enter, as a person would. Gives what `ask` answered.
     */
    async answerDialog(ask, path) {
      const before = desktop.windowCount();
      const asked = ask();
      await until(async () => desktop.dialogShown(before), "the dialog's window");
      // The box needs a moment to take the keyboard after it shows.
      await new Promise((resolve) => setTimeout(resolve, 800));
      desktop.focusDialog();
      desktop.paste(path);
      // The clipboard is given over between programs: the text is there a moment after the keys.
      await new Promise((resolve) => setTimeout(resolve, 500));
      desktop.press("Enter");
      return within(asked, "the dialog to close");
    },
    /** Ends the driver of a program that is gone already: nothing is asked of it. */
    async leave() {
      await sayRefusals(join(settingsFolder, "logs"));
      started.end();
    },
    async stop() {
      await keepDiagnostics(app, `decker-${name}`, settingsFolder);
      await sayRefusals(join(settingsFolder, "logs"));
      await request("DELETE", session).catch(() => {});
      started.end();
      // Beside another app, the settings are that one's, and so are some of the programs.
      if (process.platform === "linux" && !beside) await endAll(app);
    },
  };
  return app;
}

/** The processes of decker that run with the settings of an app: the ones this test started. */
export function processesOf(app) {
  const mark = `DECKER_SETTINGS_FOLDER=${app.settingsFolder}`;
  return readdirSync("/proc").filter((pid) => {
    if (!/^\d+$/.test(pid)) return false;
    try {
      return /\/decker[^/]*$/.test(readlinkSync(`/proc/${pid}/exe`)) && readFileSync(`/proc/${pid}/environ`, "utf8").split("\0").includes(mark);
    } catch {
      // It ended meanwhile, or is another person's.
      return false;
    }
  });
}

/** Ends the programs of a run that outlive their driver: the window of one would be taken for that of the next. */
async function endAll(app) {
  await until(async () => processesOf(app).length === 0, "the programs to end", 3000).catch(() => {
    for (const pid of processesOf(app)) process.kill(Number(pid), "SIGKILL");
  });
}

/** Fails the test when the content security policy refused something to a window: it is in the logs (`watchPage` in lines.ts). */
async function sayRefusals(logs) {
  for (const name of await readdir(logs).catch(() => [])) {
    const lines = await readFile(join(logs, name), "utf8").catch(() => "");
    for (const line of lines.split("\n").filter((line) => line.includes("refused by the policy of the page"))) {
      console.error(line);
      process.exitCode = 1;
    }
  }
}

/** How many runs of an app were made, which numbers their files. */
let runs = 0;

/**
 * Keeps what the app says of itself at the end of a run: the file a person would send, in
 * `diagnostics/` of DECKER_SHOTS, and its text on the screen, with the end of the log if the test fails. An app
 * that does not answer any more leaves its logs.
 */
async function keepDiagnostics(app, name, settingsFolder) {
  runs += 1;
  const run = runs;
  const shots = process.env.DECKER_SHOTS;
  const ask = (type, value) =>
    within(app.runAsync(INVOKE, "call", { call: { type: "Diagnosis", value: { type, value } } }), "the diagnostics");
  // The window's own lines are sent a few times a second: the last ones get there first.
  await new Promise((resolve) => setTimeout(resolve, 300));
  const page = await within(app.run("return window.deckerPage()"), "the page").catch(
    (error) => `the page does not answer: ${error.message}`,
  );
  const answer = await ask("Text", { page }).catch((error) => ({ ok: false, error: error.message }));
  const text = answer.value?.value?.value ?? `no diagnostics: ${answer.error}`;
  process.once("exit", (code) => {
    // Passed, the facts are enough, and only where the files are kept (CI); failed, the log too.
    if (code === 0 && !shots) return;
    const said = code === 0 ? text.split("\n== End of ")[0] : text;
    console.log(`\n---- ${name}, run ${run}: diagnostics ----\n${said}`);
  });
  if (!shots) return;
  const folder = join(shots, "diagnostics");
  await mkdir(folder, { recursive: true });
  const file = join(folder, `${name}-${run}.zip`);
  const saved = await ask("Save", { path: file, page, pictures: false }).catch(() => null);
  if (saved?.value?.type !== "Path") {
    await cp(join(settingsFolder, "logs"), join(folder, `${name}-${run}-logs`), { recursive: true }).catch(() => {});
  }
}

/**
 * Waits for a promise, but not for ever: a dialog that the keys did not reach would keep the
 * test waiting until the CI job is stopped, with nothing said.
 */
function within(promise, what, patience = 20000) {
  let timer;
  const late = new Promise((_, reject) => {
    timer = setTimeout(() => {
      // The whole screen, to see what is in the way.
      if (process.env.DECKER_SHOTS) desktop.screenshot(join(process.env.DECKER_SHOTS, `late-${Date.now()}.png`));
      reject(new Error(`waited in vain for ${what} (on the screen: ${desktop.foreground()})`));
    }, patience);
  });
  return Promise.race([promise, late]).finally(() => clearTimeout(timer));
}

/** Keys that are not letters, as WebDriver names them. */
export const KEYS = { escape: "", end: "", home: "", right: "", f1: "", f5: "" };

/**
 * The script that calls a Tauri command from the page and hands back
 * `{ ok, value }` or `{ ok: false, error }`: run it with `runAsync(CALL, name, args)`.
 * `__TAURI_INTERNALS__` is what `@tauri-apps/api` itself calls.
 */
export const INVOKE = `
  const [name, args, done] = arguments;
  window.__TAURI_INTERNALS__.invoke(name, args).then(
    (value) => done({ ok: true, value }),
    (error) => done({ ok: false, error: String(error) }),
  );
`;
