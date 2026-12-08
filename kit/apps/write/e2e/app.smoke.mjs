// A smoke test of the real app: the built decker Write, in its own window.
//
// The other end-to-end tests run the front end in Chromium. The app shows it in the
// web view of the system instead (WebKit on Linux and macOS, WebView2 on Windows), and
// talks to Rust through Tauri rather than a web socket. This test checks that this
// path works too: the app starts for a document, shows its page, takes typed text and
// saves it.
//
// It needs a built app with its page inside (`npm run build`, then
// `cargo build -p decker-write --features custom-protocol`), and
// `tauri-driver` (`cargo install tauri-driver`) with the driver of the web view
// (`webkit2gtk-driver` on Linux). On a machine without a screen, run it under
// `xvfb-run`. It speaks the WebDriver protocol directly: a few HTTP requests.
//
//   xvfb-run -a node e2e/app.smoke.mjs

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { until } from "./harness.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const app = process.env.DECKER_WRITE ?? join(here, "../../../target/debug/decker-write");
const DRIVER = "http://127.0.0.1:4444";

/** Sends a WebDriver request and gives the `value` of its answer. */
async function driver(method, path, body) {
  const answer = await fetch(DRIVER + path, {
    method,
    headers: { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const { value } = await answer.json();
  if (value?.error) throw new Error(`${value.error}: ${value.message}`);
  return value;
}

/** Runs JavaScript in the window and gives what it returns. */
const inWindow = (session, script) => driver("POST", `/session/${session}/execute/sync`, { script, args: [] });

const folder = await mkdtemp(join(tmpdir(), "decker-app-"));
const file = join(folder, "document.md");
await writeFile(file, "# Title\n\nSome words.\n");

const tauriDriver = spawn("tauri-driver", [], { stdio: "ignore" });
let session;
try {
  // The driver needs a moment before it listens.
  await until(() => fetch(DRIVER + "/status").then(() => true, () => false), "tauri-driver");
  const created = await driver("POST", "/session", {
    capabilities: { alwaysMatch: { "tauri:options": { application: app, args: [folder] } } },
  });
  session = created.sessionId;

  // The app was started for the document: its page is shown.
  await until(() => inWindow(session, "return document.querySelector('.sheet img')?.naturalWidth > 0"), "the page");
  const words = () => inWindow(session, "return document.querySelector('[data-status=words]').innerText");
  assert.equal(await words(), "3 words");

  // A click in the outline puts the caret in the heading; typed text goes there.
  await inWindow(session, "document.querySelector('nav button').click()");
  await until(() => inWindow(session, "return document.querySelector('.caret') !== null"), "the caret");
  const field = await driver("POST", `/session/${session}/element`, { using: "css selector", value: "textarea" });
  const id = Object.values(field)[0];
  await driver("POST", `/session/${session}/element/${id}/value`, { text: "New " });
  await until(async () => (await words()) === "4 words", "the typed word");

  // Save is in the File menu, the first of the menu bar.
  await inWindow(session, "document.querySelector('[role=menubar] [role=menuitem]').click()");
  await until(() => inWindow(session, "return document.querySelector('[data-menu-command=save]') !== null"), "the menu");
  await inWindow(session, "document.querySelector('[data-menu-command=save]').click()");
  await until(async () => (await readFile(file, "utf8")).includes("# New Title"), "the file to be saved");

  if (process.env.DECKER_SHOT) {
    await writeFile(process.env.DECKER_SHOT, await driver("GET", `/session/${session}/screenshot`), "base64");
  }
  console.log("ok: decker Write starts, shows, edits and saves in its own window");
} finally {
  if (session) await driver("DELETE", `/session/${session}`).catch(() => {});
  tauriDriver.kill();
}
