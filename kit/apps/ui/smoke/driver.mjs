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
// - the app built with its page inside: `npm run build` in kit/apps, then
//   `cargo build -p decker-write -p decker-stage -p decker-talk --features
//   decker-write/custom-protocol,decker-stage/custom-protocol,decker-talk/custom-protocol`
//   in kit (without the feature, the app shows the page of `npm run dev` instead);
// - `tauri-driver` (`cargo install tauri-driver`) and the driver of the web view
//   (`WebKitWebDriver`, in the package `webkit2gtk-driver`);
// - a screen: without one (no DISPLAY), the test starts itself again under `xvfb-run`.
//
// It speaks the WebDriver protocol directly: a few HTTP requests.

import { spawn, spawnSync } from "node:child_process";
import { writeFile } from "node:fs/promises";
import { createServer } from "node:net";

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
export function onAScreen() {
  if (process.env.DISPLAY || process.env.WAYLAND_DISPLAY) return false;
  // The screen is large enough for the windows of the apps, in full colour.
  const run = spawnSync("xvfb-run", ["-a", "-s", "-screen 0 1600x1000x24", process.execPath, ...process.argv.slice(1)], {
    stdio: "inherit",
  });
  if (run.error) throw new Error("no screen, and no xvfb-run to make one: install the package xvfb");
  process.exitCode = run.status ?? 1;
  return true;
}

/** How many windows are shown on the screen, as `xdotool` counts them. */
function visibleWindows() {
  const found = spawnSync("xdotool", ["search", "--onlyvisible", "--name", ""], { encoding: "utf8" });
  if (found.error) throw new Error("xdotool is needed to close the dialogs: install the package xdotool");
  return found.stdout.split("\n").filter(Boolean).length;
}

/** Waits until a function gives something true, and returns it. */
export async function until(check, what = "the expected state", patience = 30000) {
  const end = Date.now() + patience;
  for (;;) {
    const found = await check().catch(() => null);
    if (found) return found;
    if (Date.now() > end) throw new Error(`waited in vain for ${what}`);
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
 * Starts an app (the path of its program) with these arguments, under `tauri-driver`.
 * Gives an object to drive its windows; `stop()` ends it.
 */
export async function startApp(program, args = []) {
  const [port, nativePort] = [await freePort(), await freePort()];
  const address = `http://127.0.0.1:${port}`;
  const driverProcess = spawn("tauri-driver", ["--port", String(port), "--native-port", String(nativePort)], {
    stdio: ["ignore", "ignore", "inherit"],
    // GTK keeps the settings of its dialogs in dconf, which needs a session bus that a
    // virtual screen does not have: kept in memory instead.
    env: { ...process.env, GSETTINGS_BACKEND: "memory" },
  });
  driverProcess.once("error", () => {
    throw new Error("tauri-driver is not installed: cargo install tauri-driver");
  });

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
  await until(() => fetch(`${address}/status`).then(() => true), "tauri-driver");
  const created = await request("POST", "/session", {
    capabilities: { alwaysMatch: { "tauri:options": { application: program, args } } },
  });
  const session = `/session/${created.sessionId}`;

  const app = {
    request,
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
      await request("POST", `${session}/element/${await app.element(selector)}/click`, {});
    },
    /** Presses and releases a key in the window driven; `key` is a WebDriver key (`KEYS`). */
    async press(key) {
      const actions = [{ type: "keyDown", value: key }, { type: "keyUp", value: key }];
      await request("POST", `${session}/actions`, { actions: [{ type: "key", id: "keyboard", actions }] });
    },
    /** The windows of the app, by their WebDriver handles. */
    windows: () => request("GET", `${session}/window/handles`),
    /** Drives another window from now on. */
    switchTo: (handle) => request("POST", `${session}/window`, { handle }),
    /** Saves a picture of the window driven, as PNG. */
    async shot(path) {
      await writeFile(path, await request("GET", `${session}/screenshot`), "base64");
    },
    /** Saves a picture of the whole screen (every window), with ImageMagick's `import`. */
    screen(path) {
      const taken = spawnSync("import", ["-window", "root", path]);
      if (taken.status !== 0) console.log(`no picture of the screen: ${taken.stderr ?? taken.error}`);
    },
    /**
     * Asks for a dialog of the system with `ask` (which gives a promise), waits until
     * its window is on the screen, takes a picture of the screen if `path` is given,
     * and closes the dialog with Escape. Gives what `ask` answered.
     */
    async cancelDialog(ask, path) {
      const before = visibleWindows();
      const asked = ask();
      await until(async () => visibleWindows() > before, "the dialog's window");
      if (path) app.screen(path);
      spawnSync("xdotool", ["key", "Escape"]);
      return asked;
    },
    async stop() {
      await request("DELETE", session).catch(() => {});
      driverProcess.kill();
    },
  };
  return app;
}

/** Keys that are not letters, as WebDriver names them. */
export const KEYS = { escape: "", end: "", home: "", right: "" };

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
