// What only the real window of decker Write does, on Linux: the file boxes of the system, files dropped from another
// window, the clipboard of other programs, unsaved work when it closes or is killed, the language, and a document
// shared with a second decker Write. What it uses is in kit/apps/ui/smoke/person.mjs; how it runs, in driver.mjs.
//
//   npm run smoke                                        (in kit/apps/write, after e2e/app.smoke.mjs)
//   node e2e/person.smoke.mjs recovery --times 5         (one part, five times)

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { basename, dirname, join } from "node:path";
import * as desktop from "../../ui/smoke/desktop.mjs";
import { onAScreen, processesOf, startApp, until } from "../../ui/smoke/driver.mjs";
import * as person from "../../ui/smoke/person.mjs";
import { answers, menu } from "../../ui/smoke/steps.mjs";

const PAGE = "return document.querySelector('.sheet img')?.naturalWidth > 0";
const saved = (word) => `return document.querySelector('[data-status=saved]')?.innerText === '${word}'`;
const TEXT = "# Title\n\nSome words.\n";

/** Makes a document that is a folder, with a text, and gives the path of its file. */
async function written(name, text = TEXT) {
  const folder = join(await person.folderFor(`write-${name}`), "Marées");
  await mkdir(folder);
  await writeFile(join(folder, "document.md"), text);
  return join(folder, "document.md");
}

/** Starts decker Write on a document, and puts the caret in its first heading. */
async function opened(file) {
  const app = await startApp("write", [dirname(file)]);
  await app.watch();
  await app.until(PAGE, "the page");
  await caret(app);
  return app;
}

/** Puts the caret in the first heading, and the keyboard in the window. */
async function caret(app) {
  await app.click("nav.outline button");
  await app.until("return document.querySelector('.caret') !== null", "the caret");
}

/** Saves with the keyboard, and waits for it. */
async function save(app) {
  await app.until(saved("Not saved"), "the change");
  await person.press(app, "ctrl+s");
  await app.until(saved("Saved"), "the save");
}

/** A document of one file goes through every box: opened, saved under another name, exported, listed as recent. */
async function files() {
  const folder = await person.folderFor("write-files");
  const app = await startApp("write", []);
  try {
    await app.watch();
    await app.until("return document.querySelector('.start button.main') !== null", "the start screen");
    // One file is what is proposed; the ending is added to a name without one.
    const made = await person.fileBox(() => app.realClick(".start button.main"), join(folder, "Été"), { proposes: true });
    assert.equal(made.title, "New document");
    assert.match(made.proposed, /\.dkw$/);
    await app.until(PAGE, "the page of the new document");
    assert.ok(existsSync(join(folder, "Été.dkw")), (await readdir(folder)).join(", "));
    await person.type(app, "Alors ");
    await save(app);

    const copy = await person.fileBox(() => menu(app, "File", "saveAs"), join(folder, "Copie"), { proposes: true });
    assert.equal(copy.proposed, "Été.dkw");
    assert.equal(copy.title, "Save as");
    await person.windowCalled("Copie — decker Write");
    assert.ok(existsSync(join(folder, "Copie.dkw")));

    // A folder has no ending.
    const parts = await person.fileBox(() => menu(app, "File", "saveAsFolder"), join(folder, "Dossier"), { proposes: true });
    assert.equal(parts.proposed, "Copie");
    assert.equal(parts.title, "Save as folder");
    await person.windowCalled("Dossier — decker Write");
    assert.ok(existsSync(join(folder, "Dossier", "document.md")), (await readdir(folder)).join(", "));

    // A box left with Escape changes nothing.
    await person.fileBox(() => person.press(app, "ctrl+o"), null);
    assert.match(await app.run("return document.title"), /^Dossier/);
    await person.fileBox(() => person.press(app, "ctrl+o"), join(folder, "Été.dkw"));
    await person.windowCalled("Été — decker Write");
    await app.until(PAGE, "the page of the document opened");

    await menu(app, "File", "exportPdf");
    await app.until("return document.querySelector('[data-pdf-dialog] .body:not([inert])') !== null", "the box of the PDF");
    const pdf = await person.fileBox(() => app.realClick("[data-pdf-dialog] button[type=submit]"), join(folder, "Imprimé"), { proposes: true });
    assert.equal(pdf.proposed, "Été.pdf");
    await until(async () => (await readFile(join(folder, "Imprimé.pdf"))).subarray(0, 5).toString() === "%PDF-", "the PDF");

    // A box that is taken as it opens writes beside the document, wherever decker was started.
    const word = await person.fileBox(() => menu(app, "File", "exportWord"), null, { proposes: true, whole: true });
    assert.deepEqual([word.title, word.proposed], ["Export as Word", "Été.docx"]);
    await until(async () => existsSync(join(folder, "Été.docx")), "the Word file beside the document");

    // Closed, all three are listed, the last one first, and a click opens it.
    await person.press(app, "ctrl+w");
    await app.until("return document.querySelectorAll('button.recent').length === 3", "the recent documents");
    const names = await app.run("return [...document.querySelectorAll('button.recent strong')].map((one) => one.innerText)");
    assert.deepEqual(names, ["Été", "Dossier", "Copie"]);
    await app.realClick("button.recent:nth-of-type(3)");
    await person.windowCalled("Copie — decker Write");
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/** A picture chosen in a box, and a picture and a bibliography dropped from the window of another program. */
async function drops() {
  const file = await written("drops");
  const folder = dirname(dirname(file));
  const [chosen, dropped, entries] = ["Cuve à houle.png", "Mer d'été.png", "refs.bib"].map((name) => join(folder, name));
  await writeFile(chosen, person.png());
  await writeFile(dropped, person.png(120, 120, [200, 80, 0]));
  await writeFile(entries, "@book{roe2001,\n  author = {Roe, Anna},\n  title = {Tides},\n  year = {2001}\n}\n");
  const app = await opened(file);

  try {

    await person.fileBox(() => menu(app, "Insert", "insertFigure"), chosen);
    await save(app);
    await until(async () => /Cuve/.test(await readFile(file, "utf8")), "the picture chosen, in the text");
    // Beside the pages, a file changes nothing: a web view would open it in the place of the document.
    await person.drop(app, [dropped], "[role=menubar]");
    await person.drop(app, [dropped], ".sheet[data-page='0']", { down: 0.15 });
    await save(app);
    const text = await until(async () => {
      const now = await readFile(file, "utf8");
      return /Mer/.test(now) ? now : null;
    }, "the picture dropped, in the text");
    const kept = [...text.matchAll(/\]\(<?([^)>]+\.png)>?\)/g)].map((one) => decodeURIComponent(one[1]));
    assert.equal(kept.length, 2, text);
    for (const one of kept) assert.ok(existsSync(join(dirname(file), one)), `${one} is kept with the document`);
    await person.drop(app, [entries], ".sheet[data-page='0']", { down: 0.15 });
    await until(async () => (await readFile(join(dirname(file), "references.bib"), "utf8")).includes("roe2001"), "the entries dropped");
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/** The clipboard: words and a picture of another program come in, a selection goes out with its styles. */
async function clipboard() {
  const file = await written("clipboard");
  const app = await opened(file);
  try {
    await person.press(app, "End");
    await person.giveClipboard(" à marée");
    await person.press(app, "ctrl+v");
    await save(app);
    assert.match(await readFile(file, "utf8"), /^# Title à marée$/m);

    await person.press(app, "ctrl+End");
    await person.giveClipboard("<p>Read <b>twice</b></p>", "text/html");
    await person.press(app, "ctrl+v");
    await save(app);
    assert.match(await readFile(file, "utf8"), /Read \*\*twice\*\*/);

    await person.giveClipboard(person.png(), "image/png");
    await person.press(app, "ctrl+v");
    await save(app);
    const [, name] = await until(async () => /\]\(<?([^)>]+\.png)>?\)/.exec(await readFile(file, "utf8")), "the picture pasted");
    assert.ok(existsSync(join(dirname(file), name)));

    await caret(app);
    await person.press(app, "ctrl+a");
    await person.press(app, "ctrl+c");
    const html = await until(async () => {
      const held = person.clipboardAs("text/html").toString();
      return held.includes("<h1>Title à marée</h1>") ? held : null;
    }, "the selection as HTML");
    assert.match(html, /<strong>twice<\/strong>/);
    assert.match(desktop.clipboard(), /^# Title à marée/);
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/** Killed with unsaved work, decker offers it at the next start: taken once, dropped the other time. */
async function recovery() {
  const file = await written("recovery");
  for (const answer of ["take", "drop"]) {
    const app = await opened(file);
    await person.type(app, "Kept ");
    await app.until(saved("Not saved"), "the change");
    // A copy is made every fifteen seconds.
    await until(async () => (await person.copiesIn(app.settingsFolder)).some((text) => text.includes("Kept ")), "the recovery copy");
    await person.kill(app);
    assert.equal(await readFile(file, "utf8"), TEXT, "the document is as it was");

    const again = await startApp("write", [dirname(file)], app);
    try {
      await again.until(`return document.querySelector('[data-answer=${answer}]') !== null`, "the question");
      await again.realClick(`[data-answer=${answer}]`);
      const heading = answer === "take" ? "Kept Title" : "Title";
      await again.until(`return document.querySelector('nav.outline button')?.innerText.trim() === '${heading}'`, `the heading “${heading}”`);
      await again.until(`return document.querySelector('[data-answer=${answer}]') === null`, "the question to go");
      await until(async () => (await person.copiesIn(app.settingsFolder)).length === (answer === "take" ? 1 : 0) || answer === "take", "the copy to go");
      // Taken, it is work that is not saved: the window closes on "Don't save", and the document stays as it was.
      if (answer === "take") await answers(again, "Marées", "drop");
    } finally {
      await again.stop();
    }
    assert.equal(await readFile(file, "utf8"), TEXT);
  }
}

/** The window closed by its button with unsaved work: Escape and Cancel stay, "Don't save" loses it. */
async function closing() {
  const file = await written("closing");
  const app = await opened(file);
  try {
    await person.type(app, "Lost ");
    await app.until(saved("Not saved"), "the change");
    await answers(app, "Marées", "Escape");
    await answers(app, "Marées", "stay");
    await app.until(saved("Not saved"), "the change, still there");
    await answers(app, "Marées", "drop");
    assert.equal(await readFile(file, "utf8"), TEXT);
    // Nothing is offered at the next start: the person said so.
    const again = await startApp("write", [dirname(file)], app);
    try {
      await again.until(PAGE, "the page");
      assert.equal(await again.run("return document.querySelector('[data-answer=take]')"), null);
    } finally {
      await again.stop();
    }
  } finally {
    await app.stop();
  }
}

/**
 * The page dies with unsaved work: the close button still answers. The system offers to close, and to wait; the work
 * is offered at the next start.
 */
async function deadPage() {
  const file = await written("dead-page");
  const app = await opened(file);
  try {
    await person.type(app, "Kept ");
    await app.until(saved("Not saved"), "the change");
    // Shown at the first letter: the page may die once the recovery copy has them all.
    await until(async () => (await person.copiesIn(app.settingsFolder)).some((copy) => copy.includes("Kept ")), "the recovery copy");
    await person.killPage(app);
    for (const answer of ["Wait", "Close window"]) {
      const before = person.screenWindows();
      desktop.closeWindow("Marées");
      const box = await person.newWindow(before);
      if (process.env.DECKER_SHOTS) desktop.screenshot(join(process.env.DECKER_SHOTS, "dead-page.png"));
      // The box starts on one of its two buttons.
      person.pressIn(box, ...(answer === "Wait" ? ["Escape"] : ["Return"]));
      if (answer === "Wait") {
        await until(async () => !person.screenWindows().some(({ id }) => id === box.id), "the box to go");
        assert.ok(desktop.windowTitled("Marées"), "the window stays");
      }
    }
    await until(async () => processesOf(app).length === 0, "the program to end");
    assert.equal(await readFile(file, "utf8"), TEXT, "the document is as it was");
    await app.leave();
    const again = await startApp("write", [dirname(file)], app);
    try {
      await again.until("return document.querySelector('[data-answer=take]') !== null", "the question");
      await again.realClick("[data-answer=take]");
      await again.until("return document.querySelector('nav.outline button')?.innerText.trim() === 'Kept Title'", "the work, back");
    } finally {
      await again.stop();
    }
  } finally {
    await person.kill(app);
  }
}

/** The language chosen in the settings reaches the menus, the titles of the windows and those of the file boxes. */
async function language() {
  const file = await written("language");
  const app = await opened(file);
  try {
    await person.press(app, "ctrl+comma");
    await app.until("return document.querySelector('[role=dialog] select option[value=fr]') !== null", "the settings");
    await app.run(`const field = document.querySelector('[role=dialog] select option[value=fr]').closest('select');
      field.value = 'fr'; field.dispatchEvent(new Event('change', { bubbles: true }));`);
    await app.realClick("[role=dialog] button.main");
    await app.until("return document.querySelector('[role=menubar]').innerText.includes('Fichier')", "the menus in French");
    const box = await person.fileBox(() => menu(app, "Fichier", "openFolder"), null);
    assert.equal(box.title, "Ouvrir un dossier");
    for (const [entry, title] of [["saveAs", "Enregistrer sous"], ["exportWord", "Exporter en Word"], ["open", "Ouvrir un document"]]) {
      assert.equal((await person.fileBox(() => menu(app, "Fichier", entry), null)).title, title);
    }
    await menu(app, "Affichage", "toggleNotations");
    await person.windowCalled("Notations —");
    // A program started next speaks it from its first window.
    const library = join(dirname(file), "refs.bib");
    await writeFile(library, "");
    const other = person.startBeside(app, [library]);
    await person.windowCalled("refs.bib – Bibliographie").finally(other.end);
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/** The first macro asks which Python runs it: one chosen in the box of the system does. */
async function python() {
  const real = execFileSync("python3", ["-c", "import sys; print(sys.executable)"], { encoding: "utf8" }).trim();
  const app = await opened(await written("python"));
  try {
    await mkdir(join(app.settingsFolder, "macros"), { recursive: true });
    await writeFile(join(app.settingsFolder, "macros", "hello.py"), '"""Say hello"""\nprint("hello")\n');
    await app.run("[...document.querySelectorAll('[role=menubar] [role=menuitem]')].find((one) => one.innerText.trim() === 'Macros').click()");
    await app.click('[data-menu-entry="Say hello"]');
    // The lines move down as the Pythons of the computer are found: a click before that falls on the one above.
    await app.until("return document.querySelector('.pythons li') !== null && document.querySelector('.pythons li[role=presentation]') === null", "the Pythons of this computer");
    await app.click("[data-python=path]");
    const box = await person.fileBox(() => press(app, "Browse…"), real);
    assert.equal(box.title, "Python interpreter");
    await app.until("return document.querySelector('[data-outcome=Done]') !== null", "the macro to run on it");
    assert.ok((await readFile(join(app.settingsFolder, "settings.toml"), "utf8")).includes(real), "the choice is kept");
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/** Types the address of a shared folder in the field that asks for it. */
async function inField(app, text) {
  const field = "[aria-label='Folder or web address']";
  await app.until(`return document.querySelector("${field}") !== null`, "the field of the address");
  await app.type(field, text);
}
/** Presses the button with a name, once it can be. */
const press = (app, name) =>
  app.until(`const one = [...document.querySelectorAll('button')].find((one) => one.innerText.trim() === ${JSON.stringify(name)} && !one.disabled); one?.click(); return one !== undefined`, `the button ${name}`);

/** Two programs, of two people, on one shared document: what one sends the other receives. */
async function shared() {
  const file = await written("shared", '+++\ntitle = "Report"\n+++\n\n# Beam\n\nThe beam bends.\n');
  const folder = dirname(dirname(file));
  const place = join(folder, "place");
  const ana = await opened(file);
  let ben = null;
  try {
    await menu(ana, "View", "toggleVersions");
    await inField(ana, place);
    await press(ana, "Share");
    await press(ana, "Send");
    await until(async () => (await readdir(join(place, "refs", "heads"))).length > 0, "the document to be sent");

    ben = await startApp("write", []);
    await ben.watch();
    await press(ben, "Join shared document…");
    await inField(ben, place);
    const box = await person.fileBox(() => press(ben, "Download copy…"), join(folder, "Ben"), { proposes: true });
    assert.equal(box.proposed, "Report.dkw");
    await ben.until(PAGE, "the copy");

    // Typed by its driver: the keyboard of the screen is in one window at a time.
    await caret(ana);
    await ana.type("textarea", "Steel ");
    await ana.until(saved("Not saved"), "the change");
    await menu(ana, "File", "save");
    await ana.until(saved("Saved"), "the save");
    await press(ana, "Send");
    await ana.until("return document.body.innerText.includes('Sent')", "the answer");
    await menu(ben, "View", "toggleVersions");
    await press(ben, "Receive changes");
    await ben.until("return document.querySelector('nav.outline').innerText.includes('Steel')", "the change, received");
    for (const app of [ana, ben]) assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await ben?.stop();
    await ana.stop();
  }
}

/** `decker file.dkw` opens decker Write by the ending of the file, which a second start does not open twice. */
async function commandLine() {
  const folder = await person.folderFor("write-line");
  const app = await startApp("write", []);
  try {
    await app.until("return document.querySelector('.start button.main') !== null", "the start screen");
    await person.fileBox(() => app.realClick(".start button.main"), join(folder, "Note"));
    await person.windowCalled("Note — decker Write");
    const file = join(folder, "Note.dkw");
    // Its own window holds the file: another program says so, and does not write over it.
    const second = person.startBeside(app, [file]);
    try {
      await until(async () => person.screenWindows().filter(({ title }) => /decker Write|Note/.test(title)).length === 2, "the second window");
    } finally {
      second.end();
    }
    await app.stop();
    const alone = person.startBeside(app, [file]);
    await person.windowCalled("Note — decker Write").finally(alone.end);
  } finally {
    await app.stop().catch(() => {});
  }
}

if (process.platform !== "linux") console.log("skipped: these steps are done on Linux only");
else if (!onAScreen()) await person.runParts({ files, drops, clipboard, recovery, closing, deadPage, language, python, shared, commandLine });
