// A smoke test of the real program: the built decker Library, in its own windows.
//
// 1. Started for a `.bib` file, as "Open with" does: its entries show, the search has the
//    keyboard, a change is on the disk, the clipboard and the dialogs of the system are allowed.
// 2. Started again: for the same file, no second window and no second program; for a file of
//    notations, a second window of the same program. The same through the command `decker`.
// 3. decker Write beside it, sharing its settings: its "Open library" brings the window that is
//    there and tells it which document asked, and "Cite" puts the citation in the text of Write.
//
// How to run it, and what it needs: kit/apps/ui/smoke/driver.mjs.
//
//   npm run smoke          (in kit/apps/library)
//
// DECKER_LIBRARY names the program (default: kit/target/debug/decker-library); decker Write and
// the command line are looked for beside it. DECKER_SHOTS is a folder for pictures.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as desktop from "../../ui/smoke/desktop.mjs";
import { INVOKE, onAScreen, startApp, until } from "../../ui/smoke/driver.mjs";
import { menu } from "../../ui/smoke/steps.mjs";
import { LIBRARY, NOTATIONS } from "./samples.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const program = process.env.DECKER_LIBRARY ?? join(here, "../../../target/debug/decker-library");
const shots = process.env.DECKER_SHOTS;
const END = process.platform === "win32" ? ".exe" : "";

/** The path of another program of decker, installed or built beside this one. */
const beside = (name) => join(dirname(program), `${name}${END}`);

/** Takes a picture of the window driven, when DECKER_SHOTS names a folder. */
async function shot(app, name) {
  if (shots) await app.shot(join(shots, `library-${name}.png`)).catch(() => {});
}

/** The script that gives the text of the first element of a page a selector finds. */
const TEXT = "return document.querySelector(arguments[0])?.innerText ?? ''";

/** The script that presses the button with a name. */
const PRESS = `
  const named = [...document.querySelectorAll("button")].find((one) => one.innerText.trim() === arguments[0] && !one.disabled);
  named?.click();
  return named !== undefined;
`;

/** Presses the button with a name, once it can be. */
const press = (app, name) => until(() => app.run(PRESS, name), `the button ${name}`);

/** Runs a program of decker with the settings of an app, and waits for its end. */
async function runBeside(app, name, args) {
  const child = spawn(name, args, { stdio: "inherit", env: { ...process.env, DECKER_CONFIG_FOLDER: app.configFolder } });
  let code = null;
  child.once("exit", (given) => {
    code = given ?? -1;
  });
  await until(async () => code !== null, `${name} ${args.join(" ")} to end`).finally(() => child.kill());
  assert.equal(code, 0, `${name} ${args.join(" ")}`);
}

/** Drives the window whose title starts with a text. */
async function toWindow(app, title) {
  await until(async () => {
    for (const handle of await app.windows()) {
      await app.switchTo(handle);
      if ((await app.run("return document.title")).startsWith(title)) return true;
    }
    return false;
  }, `the window ${title}`);
}

/** Step 1: the window of a file does its work. */
async function works(app, file) {
  await app.watch();
  await app.until("return document.querySelectorAll('.entries [role=option]').length === 4", "the entries");
  await app.until("return document.activeElement?.type === 'search'", "the search with the keyboard");
  await app.type("input[type=search]", "islands");
  await app.until("return document.querySelectorAll('.entries [role=option]').length === 1", "what is found");
  await app.click(".entries [role=option]");
  await app.until("return document.querySelector('.formatted')?.innerText.length > 10", "the entry in its style").catch(() => {});
  await shot(app, "bibliography");
  await press(app, "Duplicate");
  await until(async () => (await readFile(file, "utf8")).match(/@book/g).length === 2, "the copy on the disk");
  await press(app, "Undo").catch(() => app.run("document.querySelector('[aria-label^=Undo]').click()"));
  await until(async () => (await readFile(file, "utf8")) === LIBRARY, "the file as it was");
  const written = await app.runAsync(INVOKE, "plugin:clipboard-manager|write_text", { text: "10.5555/tides.1" });
  assert.deepEqual(written, { ok: true, value: null }, "the clipboard is written");
  const open = () => app.runAsync(INVOKE, "plugin:dialog|open", { options: { multiple: false } });
  assert.deepEqual(await app.cancelDialog(open), { ok: true, value: null }, "the dialog answers nothing chosen");
  const save = () => app.runAsync(INVOKE, "plugin:dialog|save", { options: {} });
  assert.deepEqual(await app.cancelDialog(save), { ok: true, value: null }, "the save box too");
  console.log("ok: a library is searched and changed in its window");
}

/** Step 2: whoever starts the program again, there is one, with a window for each file. */
async function onceOnly(app, file, notations) {
  await runBeside(app, program, ["bibliography", file]);
  await runBeside(app, program, [file]);
  assert.equal((await app.windows()).length, 1, "the window that shows the file is used again");
  await runBeside(app, program, [notations]);
  await until(async () => (await app.windows()).length === 2, "the window of the notations");
  await toWindow(app, "notations.toml");
  await app.until("return document.querySelectorAll('article').length === 4", "the notations");
  await shot(app, "notations");
  if (existsSync(beside("decker"))) {
    await runBeside(app, beside("decker"), ["bibliography", file]);
    await runBeside(app, beside("decker"), ["notations", notations]);
    // What it started has ended by then, or made a window.
    await new Promise((resolve) => setTimeout(resolve, 1500));
  }
  assert.equal((await app.windows()).length, 2, "still one window for each file");
  console.log("ok: one program, one window for each file, however it is started");
}

/** Step 3: decker Write asks for the library, and its window is the one that is there. */
async function withWrite(app, folder, file) {
  if (!existsSync(beside("decker-write"))) return console.log("skipped: no decker Write beside the program");
  // It is the person's own library from now on, as after "Use as my library".
  const choice = { type: "Manager", value: { type: "Choose", value: { kind: "Bibliography", path: file } } };
  const chosen = await app.runAsync(INVOKE, "call", { call: choice });
  assert.ok(chosen.ok && chosen.value.type !== "Failed", JSON.stringify(chosen));
  const paper = join(folder, "Paper");
  await mkdir(paper);
  await writeFile(join(paper, "document.md"), "Bores are seen.\n");
  const write = await startApp(beside("decker-write"), [paper], app);
  try {
    await write.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the page of decker Write");
    await write.click(".sheet[data-page='0'] img");
    await write.until("return document.querySelector('.caret') !== null", "the caret");
    await menu(write, "Insert", "openBibliography");
    await toWindow(app, "library.bib");
    await app.until("return document.querySelector('header select')?.selectedOptions[0]?.innerText === 'Paper'", "the document that asked");
    assert.equal((await app.windows()).length, 2, "the button uses the window that is there");
    await app.run("[...document.querySelectorAll('.entries [role=option]')].at(-1).click()");
    await press(app, "Cite");
    await app.until("return document.body.innerText.includes('Cited in Paper')", "the answer of decker Write");
    await shot(app, "cited");
    await write.until("return document.querySelector('[data-status=saved]')?.innerText !== 'Saved'", "the change in decker Write");
    await menu(write, "File", "save");
    await until(async () => /@\w+/.test(await readFile(join(paper, "document.md"), "utf8")), "the citation in the document");
    console.log("ok: decker Write uses the same window, and an entry is cited in its document");
  } finally {
    await write.stop();
  }
}

/** The whole test. */
async function main() {
  const folder = await mkdtemp(join(tmpdir(), "decker-library-app-"));
  const [file, notations] = [join(folder, "library.bib"), join(folder, "notations.toml")];
  await writeFile(file, LIBRARY);
  await writeFile(notations, NOTATIONS);
  const app = await startApp(program, [file]);
  try {
    await works(app, file);
    await until(async () => desktop.windowTitled("library.bib", "decker-library"), "the title of the window");
    await onceOnly(app, file, notations);
    await withWrite(app, folder, file);
    await toWindow(app, "library.bib");
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
  console.log(`decker Library: the smoke test passed (${process.platform})`);
}

if (!onAScreen()) await main();
