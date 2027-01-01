// Steps that the smoke tests of several apps share: what every app does the same way, checked
// in the real window. How an app is started and driven is in driver.mjs.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { basename } from "node:path";
import { createInterface } from "node:readline";
import * as desktop from "./desktop.mjs";
import { decker, KEYS, until } from "./driver.mjs";

/**
 * Chooses a command of the menu bar by its id, as a person does: the menu is opened by its
 * title, then the line of the command is pressed.
 */
export async function menu(app, title, command) {
  await app.run(
    `[...document.querySelectorAll("[role=menubar] [role=menuitem]")].find((item) => item.innerText.trim() === arguments[0]).click()`,
    title,
  );
  const line = `[data-menu-command=${command}]`;
  await app.until(`return document.querySelector("${line}") !== null`, `${command} in the menu ${title}`);
  await app.run(`document.querySelector("${line}").click()`);
}

/**
 * "Copy diagnostics", which `choose` asks for: the text shows, tells the facts, and is on the
 * clipboard of the system. The box is closed again.
 */
export async function copiesDiagnostics(app, choose) {
  await choose();
  await app.until("return document.querySelector('[data-diagnostics]') !== null", "the diagnostics");
  const text = await app.run("return document.querySelector('[data-diagnostics]').value");
  for (const section of ["Program", "Installation", "Open document 1", "Window"]) {
    assert.ok(text.includes(`== ${section}`), `${section} in the diagnostics:\n${text}`);
  }
  if (desktop.available) {
    // Read as another program would: decker Talk itself may only write the clipboard.
    await until(async () => plain(desktop.clipboard()) === plain(text), "the diagnostics on the clipboard");
  }
  await app.press(KEYS.escape);
  await app.until("return document.querySelector('[data-diagnostics]') === null", "the box to close");
}

/** A text without its last blanks, with the line ends of every system written the same way. */
const plain = (text) => text.replaceAll("\r\n", "\n").trim();

/**
 * Starts `decker mcp` as the program of an assistant does, and checks that it finds the app's
 * window through the app's door (a socket, or a named pipe on Windows) and lists what is open
 * there. `root` is the folder the assistant may work in.
 */
export async function assistantSees(app, root) {
  const helper = spawn(decker, ["mcp", "--root", root], {
    stdio: ["pipe", "pipe", "inherit"],
    env: { ...process.env, DECKER_SETTINGS_FOLDER: app.settingsFolder },
  });
  try {
    /** What the last answer said, once it came. */
    const answers = new Map();
    createInterface({ input: helper.stdout }).on("line", (line) => {
      const message = JSON.parse(line);
      if (message.id !== undefined) answers.set(message.id, message.result ?? message.error);
    });
    const say = (message) => helper.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`);
    const clientInfo = { name: "Smoke", version: "1" };
    say({ id: 1, method: "initialize", params: { protocolVersion: "2025-11-25", capabilities: {}, clientInfo } });
    await until(async () => answers.has(1), "decker mcp to answer");
    say({ method: "notifications/initialized" });
    say({ id: 2, method: "tools/call", params: { name: "list_documents", arguments: {} } });
    await until(async () => answers.has(2), "the list of documents");
    const listed = answers.get(2).content?.[0]?.text ?? JSON.stringify(answers.get(2));
    assert.match(listed, /open in a window/, "decker mcp lists what the window has open");
    assert.ok(listed.includes(basename(root)), `${basename(root)} in: ${listed}`);
    console.log("ok: decker mcp finds the window and lists what is open in it");
  } finally {
    helper.kill();
  }
}

/**
 * Opens the notation manager from the View menu and checks that it comes in a window of its own; `seen` is
 * called while it is the window driven.
 */
export async function managerWindow(app, seen = async () => {}) {
  const [main] = await app.windows();
  await menu(app, "View", "toggleNotations");
  await until(async () => (await app.windows()).length === 2, "the window of the notation manager");
  await app.switchTo((await app.windows()).find((handle) => handle !== main));
  await app.until("return document.title.startsWith('Notations')", "the title of the manager");
  // It works on the session of the main window, and its search box has the keyboard.
  await app.until("return document.activeElement?.getAttribute('aria-label') === 'Search…'", "the search box");
  await seen();
  await app.switchTo(main);
}

/**
 * The window has its content security policy (docs/dev/architecture/apps.md, "What a window may load"): a script put in
 * the page does not run, and nothing is asked of the network. What is refused here is kept out of the log, where a
 * refusal is a fault (`sayRefusals` in driver.mjs).
 */
export async function runsOnlyItsOwn(app) {
  await app.run(`
    window.__refused = [];
    const keep = (event) => {
      event.stopImmediatePropagation();
      window.__refused.push((event.effectiveDirective || event.violatedDirective).split("-")[0]);
    };
    window.addEventListener("securitypolicyviolation", keep, true);
    const script = document.createElement("script");
    script.textContent = "window.__ranInline = true";
    document.body.append(script);
    script.remove();
    // An address of this computer where nothing listens: nothing leaves it if the policy is lost.
    fetch("http://localhost:9/words").catch(() => {});
    new Image().src = "http://localhost:9/picture.png";
  `);
  await app.until("return ['script', 'connect', 'img'].every((kind) => window.__refused.includes(kind))", "the policy to refuse a script, a request and a picture");
  assert.equal(await app.run("return window.__ranInline === undefined"), true, "no script but decker's runs");
  console.log("ok: the window runs only the scripts of decker, and asks nothing of the network");
}

/**
 * Closes the window whose title holds a text by its own button, and answers the question about what is not saved:
 * `stay`, `drop` or `save`, or `Escape`. Waits for the window to be there still, or gone.
 */
export async function answers(app, title, answer) {
  const asked = "document.querySelector('[role=alertdialog]') !== null";
  desktop.closeWindow(title);
  await app.until(`return ${asked}`, "the question");
  if (answer === "Escape") desktop.press("Escape");
  // The window goes with the answer, sometimes before the driver has said where the button is.
  else await app.realClick(`[data-answer=${answer}]`);
  if (answer === "Escape" || answer === "stay") {
    await app.until(`return !${asked}`, "the question to go");
    assert.ok(desktop.windowTitled(title), "the window stays");
  } else {
    await until(async () => !desktop.windowTitled(title), "the window to close");
  }
}
