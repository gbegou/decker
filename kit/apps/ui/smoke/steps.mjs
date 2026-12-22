// Steps that the smoke tests of several apps share: what every app does the same way, checked
// in the real window. How an app is started and driven is in driver.mjs.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { createInterface } from "node:readline";
import * as desktop from "./desktop.mjs";
import { KEYS, until } from "./driver.mjs";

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
 * there. `program` is the app; the command line is beside it. `root` is the folder the assistant
 * may work in.
 */
export async function assistantSees(app, program, root) {
  const decker = join(dirname(program), `decker${process.platform === "win32" ? ".exe" : ""}`);
  // An app built alone has no command line beside it; an installed one always does.
  if (!existsSync(decker)) return console.log("skipped: no `decker` beside the app");
  const helper = spawn(decker, ["mcp", "--root", root], {
    stdio: ["pipe", "pipe", "inherit"],
    env: { ...process.env, DECKER_CONFIG_FOLDER: app.configFolder },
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
