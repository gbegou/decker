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
// 7. Started for a `.dkw` file with chapters in files: one is opened in a window of its own, which
//    goes on when the first window is closed, and saves in the file.
// 8. Started for a folder, a word typed and the window closed by its own button: the app asks
//    what becomes of the word, and closes once it is saved.
// 9. Started for a folder with chapters in files, one in a window of its own, with unsaved work in
//    both: Quit asks in each, and ends the app once both have answered.
// 10. Started for a folder, a word typed, and the app ended as the system ends it, without a question:
//    the word is kept aside.
//
// How to run it, and what it needs: kit/apps/ui/smoke/driver.mjs.
//
//   npm run smoke          (in kit/apps/write)
//
// DECKER_PROGRAM names the program (default: kit/target/debug/decker);
// DECKER_SHOTS a folder for pictures of the window.

import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readdir, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import * as desktop from "../../ui/smoke/desktop.mjs";
import { INVOKE, onAScreen, startApp, until } from "../../ui/smoke/driver.mjs";
import { assistantSees, copiesDiagnostics, menu, runsOnlyItsOwn } from "../../ui/smoke/steps.mjs";

const shots = process.env.DECKER_SHOTS;

/** The script that reads the number of words in the status bar, as a number. */
const WORDS = "return Number.parseInt(document.querySelector('[data-status=words]')?.innerText ?? 'NaN', 10)";
/** The script that reads what the status bar says was refused (an error), `null` when nothing. */
const REFUSED = "return document.querySelector('[data-refused]')?.innerText ?? null";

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
  await app.until("return document.activeElement?.getAttribute('aria-label') === 'Search…'", "the search box");
  await shot(app, "notations");
  await app.switchTo(main);
}

/** Run 1: a folder given on the command line, driven through WebDriver. */
async function folderRun() {
  const folder = await mkdtemp(join(tmpdir(), "decker-write-app-"));
  const file = join(folder, "document.md");
  await writeFile(file, "# Title\n\nSome words.\n");
  const app = await startApp("write", [folder]);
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
    await assistantSees(app, folder);
    await copiesDiagnostics(app, () => menu(app, "Help", "copyDiagnostics"));

    // The clipboard, as text, through its plugin.
    const written = await app.runAsync(INVOKE, "plugin:clipboard-manager|write_text", { text: "from décker" });
    assert.deepEqual(written, { ok: true, value: null }, "the clipboard is written");
    const read = await app.runAsync(INVOKE, "plugin:clipboard-manager|read_text", {});
    assert.deepEqual(read, { ok: true, value: "from décker" }, "the clipboard is read");

    // The dialog to open a document is allowed and shows; Escape closes it.
    const open = () => app.runAsync(INVOKE, "plugin:dialog|open", { options: { multiple: false } });
    assert.deepEqual(await app.cancelDialog(open), { ok: true, value: null }, "the dialog answers nothing chosen");

    await runsOnlyItsOwn(app);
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
  const app = await startApp("write", []);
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
    await until(async () => desktop.windowTitled("Mon essai"), "the title of the window");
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
  const app = await startApp("write", [file]);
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
    await until(async () => desktop.titles().some((title) => title.includes("Mon essai")), "the window of the file", 60000);
  } finally {
    if (shots) desktop.screenshot(join(shots, "write-association.png"));
    desktop.stopAll();
  }
}

/** Run 5: how long the first word typed in a document waits, in an app that has opened none. */
async function firstKeyRun() {
  const folder = await mkdtemp(join(tmpdir(), "decker-write-first-"));
  await writeFile(join(folder, "document.md"), "# Title\n\nSome words.\n");
  const app = await startApp("write", []);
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

/** Run 8: the window closed by its button while the document has unsaved changes. */
async function closingRun() {
  const folder = await mkdtemp(join(tmpdir(), "decker-write-closing-"));
  const file = join(folder, "document.md");
  await writeFile(file, "# Title\n\nSome words.\n");
  const app = await startApp("write", [folder]);
  try {
    await app.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the page");
    await app.click("nav button");
    await app.until("return document.querySelector('.caret') !== null", "the caret");
    await app.type("textarea", "New ");
    await app.until(`${WORDS} === 4`, "the typed word");
    const asked = "document.querySelector('[role=alertdialog]') !== null";
    // By the name of the document: the window of the run before may not be gone yet.
    desktop.closeWindow(basename(folder));
    await app.until(`return ${asked}`, "the question");
    await shot(app, "closing");
    await app.click("[data-answer=stay]");
    await app.until(`return !${asked}`, "the question to go");
    desktop.closeWindow(basename(folder));
    await app.until(`return ${asked}`, "the question, again");
    // The window goes with the answer, sometimes before the driver has said that it clicked.
    await app.click("[data-answer=save]").catch(() => {});
    await until(async () => !desktop.windowTitled(basename(folder)), "the window to close");
    assert.match(await readFile(file, "utf8"), /^# New Title/m);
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
  const app = await startApp("write", [folder]);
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

/** Writes a document of two chapters, each in a file, in a folder. */
async function writeThesis(folder) {
  const header = '+++\nmain = "../document.md"\n+++\n\n';
  await mkdir(join(folder, "chapters"), { recursive: true });
  await writeFile(join(folder, "document.md"), '::: {.chapter file="chapters/theory.md"}\n:::\n\n::: {.chapter file="chapters/tank.md"}\n:::\n');
  await writeFile(join(folder, "chapters", "theory.md"), `${header}# Theory\n\nLong waves.\n`);
  await writeFile(join(folder, "chapters", "tank.md"), `${header}# Tank\n\nDeep.\n`);
}

/** Opens the last chapter of that document in a window of its own, from the outline. */
async function openTank(app) {
  // The outline comes after the page.
  const last = "[...document.querySelectorAll('nav.outline button')].at(-1)";
  await app.until(`return ${last}?.innerText.includes('Tank') ?? false`, "the chapter in the outline");
  await app.run(`${last}.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 60, clientY: 200 }))`);
  await app.until("return document.querySelector('[role=menu] [role=menuitem]') !== null", "the menu of the chapter");
  await app.run("[...document.querySelectorAll('[role=menu] [role=menuitem]')].find((line) => line.innerText.includes('Open chapter alone')).click()");
}

/** Run 7: a chapter in a window of its own, that outlives the window of the whole document. */
async function chapterRun() {
  const folder = join(await mkdtemp(join(tmpdir(), "decker-write-chapter-")), "Thèse été");
  await writeThesis(folder);
  const file = `${folder}.dkw`;
  const page = "return document.querySelector('.sheet img')?.naturalWidth > 0";
  let app = await startApp("write", [folder]);
  try {
    await app.watch();
    await app.until(page, "the page");
    // One file, so that the two windows share its lock and its working folder.
    const copy = { type: "SaveAs", value: { session: 1, path: file, go_on: false } };
    assert.deepEqual(await app.runAsync(INVOKE, "call", { call: copy }), { ok: true, value: { type: "Done" } });
  } finally {
    await app.stop();
  }
  app = await startApp("write", [file]);
  try {
    await app.watch();
    await app.until(page, "the page of the file");
    const [main] = await app.windows();
    await openTank(app);
    await until(async () => (await app.windows()).length === 2, "the window of the chapter");
    // Asked again, it is the same window that comes to the front.
    await openTank(app);
    await new Promise((resolve) => setTimeout(resolve, 1000));
    const all = await app.windows();
    assert.equal(all.length, 2, "one window for a chapter");
    const chapter = all.find((handle) => handle !== main);

    await app.runAsync(INVOKE, "close_self", {}).catch(() => null);
    await app.switchTo(chapter);
    await app.watch();
    await app.until(page, "the page of the chapter");
    assert.equal(await app.run("return document.title"), "tank.md — Thèse été — decker Write");
    await app.click("nav button");
    await app.until("return document.querySelector('.caret') !== null", "the caret");
    await app.type("textarea", "New ");
    await app.until("return document.querySelector('[data-status=saved]')?.innerText === 'Not saved'", "the typed word");
    await shot(app, "chapter");
    await menu(app, "File", "save");
    await app.until("return document.querySelector('[data-status=saved]')?.innerText === 'Saved'", "the save");
    assert.equal(await app.run(REFUSED), null, "nothing refused");
    // The whole is not open any more: it takes the place of the chapter here.
    await app.click("[data-chapter-alone] button");
    await app.until("return document.querySelectorAll('nav.outline button').length === 2", "the whole document");
    assert.match(await app.run("return document.querySelector('nav.outline').innerText"), /Theory\s+New Tank/);
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/** Run 9: quitting with unsaved work in two windows. */
async function quitRun() {
  const folder = await mkdtemp(join(tmpdir(), "decker-write-quit-"));
  await writeThesis(folder);
  const texts = () => Promise.all(["document.md", "chapters/theory.md", "chapters/tank.md"].map((name) => readFile(join(folder, name), "utf8")));
  const before = await texts();
  const page = "return document.querySelector('.sheet img')?.naturalWidth > 0";
  const asked = "document.querySelector('[role=alertdialog]') !== null";
  const app = await startApp("write", [folder]);
  /** Types a word in the first heading of the window driven. */
  const type = async () => {
    await app.click("nav.outline button");
    await app.until("return document.querySelector('.caret') !== null", "the caret");
    await app.type("textarea", "New ");
    await app.until("return document.querySelector('[data-status=saved]')?.innerText === 'Not saved'", "the typed word");
    // The app is told a moment after the page knows.
    await new Promise((resolve) => setTimeout(resolve, 500));
  };
  try {
    await app.until(page, "the page");
    const [main] = await app.windows();
    await openTank(app);
    await until(async () => (await app.windows()).length === 2, "the window of the chapter");
    const chapter = (await app.windows()).find((handle) => handle !== main);
    await type();
    await app.switchTo(chapter);
    await app.until(page, "the page of the chapter");
    await type();

    // The chapter is asked first; to stay in it is not to quit, for the other window either.
    await menu(app, "File", "quit");
    await app.until(`return ${asked}`, "the question of the chapter");
    await app.click("[data-answer=stay]");
    await app.until(`return !${asked}`, "the question to go");
    await app.switchTo(main);
    await new Promise((resolve) => setTimeout(resolve, 500));
    assert.equal(await app.run(`return ${asked}`), false, "the other window is not asked");
    assert.equal((await app.windows()).length, 2);

    // Quit from the other window: the chapter is asked again, and then it.
    await menu(app, "File", "quit");
    await app.switchTo(chapter);
    await app.until(`return ${asked}`, "the question of the chapter, again");
    await app.click("[data-answer=drop]").catch(() => {});
    await app.switchTo(main);
    await app.until(`return ${asked}`, "the question of the whole document");
    assert.equal((await app.windows()).length, 1, "the chapter is closed");
    await app.click("[data-answer=drop]").catch(() => {});
    await until(async () => (await app.windows().catch(() => [])).length === 0, "the app to end");
    assert.deepEqual(await texts(), before, "nothing was written");
  } finally {
    await app.stop();
  }
}

/** The recovery copies under a folder, as texts. */
async function copiesIn(folder) {
  const names = (await readdir(folder, { recursive: true })).filter((name) => name.endsWith(".recovery"));
  return Promise.all(names.map((name) => readFile(join(folder, name), "utf8")));
}

/**
 * Run 10: the app ended without a question, as the system ends one (Quit in the Dock of a Mac, a computer
 * that shuts down): what was typed a moment before is kept.
 */
async function endedRun() {
  const folder = await mkdtemp(join(tmpdir(), "decker-write-ended-"));
  await writeFile(join(folder, "document.md"), "# Tides\n");
  const app = await startApp("write", [folder]);
  try {
    await app.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the page");
    await app.click("nav.outline button");
    await app.until("return document.querySelector('.caret') !== null", "the caret");
    await app.type("textarea", "Kept ");
    await app.until("return document.querySelector('[data-status=saved]')?.innerText === 'Not saved'", "the typed word");
    // The app is told a moment after the page knows; told that nothing is unsaved, it asks no window.
    await new Promise((resolve) => setTimeout(resolve, 500));
    await app.runAsync(INVOKE, "holds_unsaved", { unsaved: false });
    await app.runAsync(INVOKE, "quit", {}).catch(() => {});
    await until(async () => (await app.windows().catch(() => [])).length === 0, "the app to end");
    await until(async () => (await copiesIn(app.settingsFolder)).some((text) => text.includes("Kept ")), "the work that is kept", 5000);
    assert.equal(await readFile(join(folder, "document.md"), "utf8"), "# Tides\n", "nothing was written");
  } finally {
    await app.stop();
  }
}

if (!onAScreen()) {
  await folderRun();
  console.log("ok: decker Write starts, shows, edits and saves in its own window");
  await chapterRun();
  console.log("ok: a chapter has a window of its own, which goes on without that of the whole");
  await quitRun();
  console.log("ok: quitting asks in every window that has unsaved changes");
  await endedRun();
  console.log("ok: an app that the system ends keeps what was typed a moment before");
  await firstKeyRun();
  await longRun();
  if (desktop.available) {
    await closingRun();
    console.log("ok: closing the window asks about the changes that are not saved");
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
