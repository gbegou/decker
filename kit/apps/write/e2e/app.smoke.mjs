// A smoke test of the real app: the built decker Write, in its own window.
//
// Several runs of the app, each checking a way a person uses it:
//
// 1. Started for a folder (as "Open folder with decker Write" does): its page shows, text
//    typed reaches the session and the page, the File menu saves, the clipboard and the
//    dialog to open a document are allowed, the notation manager has its window, an assistant's
//    program finds the window, the diagnostics are copied, no error shows in the page.
// 2. Started with nothing, as from the Start menu, and driven with the system's own mouse
//    and keyboard (desktop.mjs), the way a person does: "New document…", a name typed in
//    the system's save box (in a folder whose name has a space and accents, and without the
//    ending, which the app adds), a click on the page, words typed, Control+S. This is the
//    path where typing reached nothing on Windows while WebDriver's keys still went in.
// 3. Started for the `.dkw` file made in 2 (as a double-click on it does): it opens and
//    holds the words typed.
// 4. On Windows, when the apps are installed (DECKER_INSTALLED, set by CI): the same file
//    opened through the system, as a double-click does, by the association of the installer.
// 5. Started with nothing, a document opened from the list of the recent ones and a word typed
//    as soon as its page shows: how long the first key waits is printed, and must
//    stay short.
// 6. Started for a document of some fifty pages, and letters typed in it: how long each takes to
//    show is printed, and must stay short too.
//
// How to run it, and what it needs: kit/apps/ui/smoke/driver.mjs.
//
//   npm run smoke          (in kit/apps/write)
//
// DECKER_WRITE names the program (default: kit/target/debug/decker-write);
// DECKER_SHOTS a folder for pictures of the window.

import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import * as desktop from "../../ui/smoke/desktop.mjs";
import { INVOKE, onAScreen, startApp, until } from "../../ui/smoke/driver.mjs";
import { assistantSees, copiesDiagnostics, menu } from "../../ui/smoke/steps.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const program = process.env.DECKER_WRITE ?? join(here, "../../../target/debug/decker-write");
const shots = process.env.DECKER_SHOTS;

/** The script that reads the number of words in the status bar, as a number. */
const WORDS = "return Number.parseInt(document.querySelector('[data-status=words]')?.innerText ?? 'NaN', 10)";
/** The script that reads what the status bar says was refused (an error), `null` when nothing. */
const REFUSED = "return document.querySelector('.status .refused')?.innerText ?? null";

/**
 * The longest the first word typed may take to show, in milliseconds. Generous, since the
 * machines of the CI are slow and busy: it catches what makes the keys wait for something else.
 * The steadier measure is in `kit/crates/decker-host/tests/opening.rs`.
 */
const FIRST_KEY = 1000;

/**
 * Run in the page: opens the first of the recent documents, types a word the moment its page
 * shows, and gives when the page and the word showed, in milliseconds. WebDriver is too slow to
 * catch that moment: the page does it by itself, looking each time it is drawn.
 */
const OPEN_AND_TYPE = `
  const done = arguments[arguments.length - 1];
  const words = () => Number.parseInt(document.querySelector("[data-status=words]")?.innerText ?? "NaN", 10);
  const once = (ready, then) => ready() ? then() : requestAnimationFrame(() => once(ready, then));
  const started = performance.now();
  document.querySelector("button.recent").click();
  once(() => document.querySelector(".sheet img")?.naturalWidth > 0, () => {
    const shown = performance.now();
    const before = words();
    document.querySelector("textarea.field").focus();
    document.execCommand("insertText", false, "Ici ");
    once(() => words() === before + 1, () => {
      done({ page: Math.round(shown - started), key: Math.round(performance.now() - shown) });
    });
  });
`;

/** The longest a letter typed in a long document may take to show (half of them), as generous. */
const LONG_KEY = 1000;

/**
 * Run in the page: types letters one after the other, 200 ms apart, and gives how long each
 * took to change a picture on a page, in milliseconds.
 */
const TYPE_AND_TIME = `
  const done = arguments[arguments.length - 1];
  const pictures = () => [...document.querySelectorAll(".sheet img")].map((image) => image.src).join(" ");
  const field = document.querySelector("textarea.field");
  const took = [];
  const next = (rest) => {
    if (rest === "") return done(took);
    const [before, started] = [pictures(), performance.now()];
    field.focus();
    document.execCommand("insertText", false, rest[0]);
    const look = () => {
      if (pictures() === before) return requestAnimationFrame(look);
      took.push(Math.round(performance.now() - started));
      setTimeout(() => next(rest.slice(1)), 200);
    };
    look();
  };
  next("depthsofthetank");
`;

/** Takes a picture of the window driven, when DECKER_SHOTS names a folder. */
async function shot(app, name) {
  if (shots) await app.shot(join(shots, `write-${name}.png`)).catch(() => {});
}

/** Opens the notation manager from the View menu and checks that it comes in a window of its own. */
async function managerWindow(app) {
  const [main] = await app.windows();
  await menu(app, "View", "toggleNotations");
  await until(async () => (await app.windows()).length === 2, "the window of the notation manager");
  await app.switchTo((await app.windows()).find((handle) => handle !== main));
  await app.until("return document.title.startsWith('Notations')", "the title of the manager");
  // It works on the session of the document, and its search box has the keyboard.
  await app.until("return document.activeElement?.getAttribute('aria-label') === 'Search the notations'", "the search box");
  await shot(app, "notations");
  await app.switchTo(main);
}

/** Run 1: a folder given on the command line, driven through WebDriver. */
async function folderRun() {
  const folder = await mkdtemp(join(tmpdir(), "decker-write-app-"));
  const file = join(folder, "document.md");
  await writeFile(file, "# Title\n\nSome words.\n");
  const app = await startApp(program, [folder]);
  try {
    await app.watch();
    // The app was started for the document: its page is shown, as a push of the session.
    await app.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the page");
    assert.equal(await app.run(WORDS), 3);
    await shot(app, "opened");

    // A click in the outline puts the caret in the heading; typed text goes there.
    await app.click("nav button");
    await app.until("return document.querySelector('.caret') !== null", "the caret");
    await app.type("textarea", "New ");
    await app.until(`${WORDS} === 4`, "the typed word");

    // Saved from the File menu, the first of the menu bar.
    await app.run("document.querySelector('[role=menubar] [role=menuitem]').click()");
    await app.until("return document.querySelector('[data-menu-command=save]') !== null", "the File menu");
    await app.run("document.querySelector('[data-menu-command=save]').click()");
    await until(() => readFile(file, "utf8").then((text) => text.includes("# New Title")), "the file to be saved");
    await shot(app, "edited");

    await managerWindow(app);
    await assistantSees(app, program, folder);
    await copiesDiagnostics(app, () => menu(app, "Help", "copyDiagnostics"));

    // The clipboard, as text, through its plugin.
    const written = await app.runAsync(INVOKE, "plugin:clipboard-manager|write_text", { text: "from décker" });
    assert.deepEqual(written, { ok: true, value: null }, "the clipboard is written");
    const read = await app.runAsync(INVOKE, "plugin:clipboard-manager|read_text", {});
    assert.deepEqual(read, { ok: true, value: "from décker" }, "the clipboard is read");

    // The dialog to open a document is allowed and shows; Escape closes it.
    const open = () => app.runAsync(INVOKE, "plugin:dialog|open", { options: { multiple: false } });
    assert.deepEqual(await app.cancelDialog(open), { ok: true, value: null }, "the dialog answers nothing chosen");

    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/**
 * Run 2: a new document made from the start screen, all with the system's mouse and
 * keyboard. Gives the path of the file made and the number of words it holds.
 */
async function personRun() {
  // A space and accents in the folder, as in "Documents de Gérard" or "Thèse 2026".
  const folder = join(await mkdtemp(join(tmpdir(), "decker-write-person-")), "Thèse été 2026");
  await mkdir(folder);
  const file = join(folder, "Mon essai.dkw");
  const app = await startApp(program, []);
  /** The number of words once typed: what the file must hold. */
  let words = 0;
  try {
    await app.watch();
    await app.maximize();
    await app.until("return document.querySelector('.start button.main') !== null", "the start screen");
    await shot(app, "start");

    // "New document…" (the first button), then the save box: the name without its ending.
    await app.answerDialog(() => app.realClick(".start button.main"), join(folder, "Mon essai"));
    await app.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the page of the new document").catch(
      async (error) => {
        // The whole screen: the dialog may still be there, with what was typed in it.
        if (shots) app.screen(join(shots, "write-dialog-failed.png"));
        await shot(app, "new-failed");
        throw error;
      },
    );
    assert.ok(existsSync(file), `the document is one file with its ending: ${file}`);
    // The system's window says which document it holds, in the title bar and the taskbar.
    await until(async () => desktop.windowTitled("Mon essai", "decker-write"), "the title of the window");
    const before = await app.run(WORDS);
    await shot(app, "new");

    // Words typed at once, before any click: the new document must have the keyboard, back
    // from the save box. Told, not fatal yet: what follows says whether a click helps.
    const typedAt = Date.now();
    desktop.type("Alors ");
    const atOnce = await until(async () => (await app.run(WORDS)) === before + 1, "the word typed without a click", 15000).then(
      () => null,
      (error) => error,
    );
    const seenBy = "return JSON.stringify({ seen: window.deckerSeen, page: document.hasFocus(), field: document.activeElement?.className })";
    console.log(`typed without a click: ${atOnce ? "lost" : `shown after ${Date.now() - typedAt} ms`}; ${await app.run(seenBy)}`);
    if (atOnce) await shot(app, "typing-at-once-failed");
    const typed = await app.run(WORDS);

    // A click on the page, then words typed on the keyboard, as a person does.
    await app.realClick(".sheet[data-page='0'] img");
    await app.until("return document.querySelector('.caret') !== null", "the caret");
    const focus = await app.run("return { page: document.hasFocus(), field: document.activeElement?.className ?? null }");
    console.log(`after the click: the page has the focus: ${focus.page}; the keyboard is in: ${focus.field}`);
    desktop.type(" Bonjour ");
    await until(async () => (await app.run(WORDS)) === typed + 1, "the word typed with the keyboard", 15000).catch(
      async (error) => {
        await shot(app, "typing-failed");
        if (shots) app.screen(join(shots, "write-typing-failed-screen.png"));
        const refused = await app.run(REFUSED);
        const seen = await app.run("return JSON.stringify(window.deckerSeen ?? null)");
        const focused = await app.run("return document.hasFocus()");
        throw new Error(
          `${error.message} (words: ${await app.run(WORDS)}, was ${typed}; refused: ${refused}; ` +
            `the page has the keyboard: ${focused}; seen by the page: ${seen})`,
        );
      },
    );
    await shot(app, "typed");
    words = typed + 1;
    if (atOnce) throw atOnce;

    // Control+S saves into the file.
    desktop.shortcut("s");
    await app.until("return document.querySelector('[data-status=saved]')?.innerText === 'Saved'", "the save");
    assert.equal(await app.run(REFUSED), null, "nothing refused");
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
  return { file, words };
}

/** Run 3: the `.dkw` file given on the command line, as a double-click on it does. */
async function fileRun({ file, words }) {
  const app = await startApp(program, [file]);
  try {
    await app.watch();
    await app.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the page of the file");
    assert.equal(await app.run(WORDS), words, "the words typed were saved in the file");
    await shot(app, "reopened");
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/**
 * Run 4 (Windows): the `.dkw` file opened as a double-click does, through the association
 * the installer wrote, with no WebDriver: the window must come with the document's name in
 * its title. Then it is closed.
 */
async function associationRun({ file }) {
  desktop.openWithSystem(file);
  try {
    await until(async () => desktop.titlesOf("decker-write").some((title) => title.includes("Mon essai")), "the window of the file", 60000);
  } finally {
    if (shots) desktop.screenshot(join(shots, "write-association.png"));
    desktop.stopAll("decker-write");
  }
}

/** Run 5: how long the first word typed in a document waits, in an app that has opened none. */
async function firstKeyRun() {
  const folder = await mkdtemp(join(tmpdir(), "decker-write-first-"));
  await writeFile(join(folder, "document.md"), "# Title\n\nSome words.\n");
  const app = await startApp(program, []);
  try {
    await app.until("return document.querySelector('.start button.main') !== null", "the start screen");
    await app.run("localStorage.setItem('decker.recent', JSON.stringify([arguments[0]])); location.reload()", folder);
    // The page before the reload may list a document too, and goes away: the new one is wanted.
    const reloaded = "performance.getEntriesByType('navigation')[0]?.type === 'reload'";
    await app.until(`return ${reloaded} && document.querySelector('button.recent') !== null`, "the recent document");
    const { page, key } = await app.runAsync(OPEN_AND_TYPE);
    console.log(`first key: page shown after ${page} ms, the word typed then after ${key} ms more`);
    assert.ok(key < FIRST_KEY, `the first word typed took ${key} ms to show, more than ${FIRST_KEY}`);
  } finally {
    await app.stop();
  }
}

/** Run 6: how long a letter takes to show in a long document. */
async function longRun() {
  const folder = await mkdtemp(join(tmpdir(), "decker-write-long-"));
  const sentence = "The waves of a tank travel at a speed that depends on its depth $h$ alone. ";
  const section = (rank) => `# Section ${rank}\n\n${`${sentence.repeat(6)}\n\n`.repeat(4)}$$ c_${rank} = sqrt(g h) $$\n\n`;
  await writeFile(join(folder, "document.md"), Array.from({ length: 80 }, (_, rank) => section(rank + 1)).join(""));
  const app = await startApp(program, [folder]);
  try {
    await app.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the first page");
    await app.until("return document.querySelectorAll('.sheet').length > 20", "all the pages");
    await app.click("nav button");
    await app.until("return document.querySelector('.caret') !== null", "the caret");
    const took = (await app.runAsync(TYPE_AND_TIME)).sort((one, other) => one - other);
    const pages = await app.run("return document.querySelectorAll('.sheet').length");
    const middle = took[Math.floor(took.length / 2)];
    console.log(`long document: ${pages} pages, a letter shown after ${middle} ms, at worst ${took.at(-1)} ms`);
    assert.ok(middle < LONG_KEY, `a letter took ${middle} ms to show, more than ${LONG_KEY}`);
  } finally {
    await app.stop();
  }
}

if (!onAScreen()) {
  await folderRun();
  console.log("ok: decker Write starts, shows, edits and saves in its own window");
  await firstKeyRun();
  await longRun();
  if (desktop.available) {
    const made = await personRun();
    console.log("ok: a new document made, typed in and saved with the system's mouse and keyboard");
    await fileRun(made);
    console.log("ok: the .dkw file opens from the command line");
    if (process.platform === "win32" && process.env.DECKER_INSTALLED) {
      await associationRun(made);
      console.log("ok: the .dkw file opens with a double-click (the installer's association)");
    }
  } else {
    console.log("skipped: the system's mouse and keyboard cannot be driven here");
  }
}
