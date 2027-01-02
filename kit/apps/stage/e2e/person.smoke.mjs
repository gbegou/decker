// What only the real window of decker Stage does, on Linux: the file boxes of the system, pictures dropped from another
// window or pasted from another program, unsaved work when it closes or is killed, `decker file.dks`.
// What it uses is in kit/apps/ui/smoke/person.mjs; how it runs, in driver.mjs.
//
//   npm run smoke                                        (in kit/apps/stage, after e2e/app.smoke.mjs)
//   node e2e/person.smoke.mjs recovery --times 5         (one part, five times)

import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { cp, readFile, readdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import * as desktop from "../../ui/smoke/desktop.mjs";
import { onAScreen, processesOf, startApp, until } from "../../ui/smoke/driver.mjs";
import * as person from "../../ui/smoke/person.mjs";
import { answers, menu } from "../../ui/smoke/steps.mjs";

const sample = fileURLToPath(new URL("../../../crates/decker-typeset/tests/samples/talk", import.meta.url));
const SLIDE = "return document.querySelector('.sheet img')?.naturalWidth > 0";
const saved = (word) => `return document.querySelector('[data-status=saved]')?.innerText === '${word}'`;

/** A copy of the sample presentation, in a folder named "Marées". Gives the file of its slides. */
async function copied(name) {
  const folder = join(await person.folderFor(`stage-${name}`), "Marées");
  await cp(sample, folder, { recursive: true });
  return join(folder, "presentation.toml");
}

/** Starts decker Stage on a presentation. */
async function opened(file) {
  const app = await startApp("stage", [join(file, "..")]);
  await app.watch();
  await app.until(SLIDE, "the slide");
  return app;
}

/** Adds a box of text on the slide, typed with the keyboard. */
async function write(app, text) {
  await app.click("[data-command=insertTextBox]");
  await app.until("return document.querySelector('[data-editing]') !== null", "the text box to type in");
  await person.type(app, text);
  await app.until(saved("Not saved"), "the change");
}

/** Saves with the keyboard, and waits for it. */
async function save(app) {
  await app.until(saved("Not saved"), "the change");
  await person.press(app, "ctrl+s");
  await app.until(saved("Saved"), "the save");
}

/** A presentation of one file goes through every box: made, saved under another name, opened, exported. */
async function files() {
  const folder = await person.folderFor("stage-files");
  const app = await startApp("stage", []);
  try {
    await app.watch();
    await app.until("return document.querySelector('.start button.main') !== null", "the start screen");
    const made = await person.fileBox(() => app.realClick(".start button.main"), join(folder, "Été"), { proposes: true });
    assert.equal(made.title, "New presentation");
    assert.match(made.proposed, /\.dks$/);
    await app.until(SLIDE, "the slide of the new presentation");
    assert.ok(existsSync(join(folder, "Été.dks")), (await readdir(folder)).join(", "));

    const copy = await person.fileBox(() => menu(app, "File", "saveAs"), join(folder, "Copie"), { proposes: true });
    assert.equal(copy.proposed, "Été.dks");
    await person.windowCalled("Copie — decker Stage");
    assert.ok(existsSync(join(folder, "Copie.dks")));
    // A folder has no ending.
    const parts = await person.fileBox(() => menu(app, "File", "saveAsFolder"), join(folder, "Dossier"), { proposes: true });
    assert.equal(parts.proposed, "Copie");
    assert.equal(parts.title, "Save as folder");
    await person.windowCalled("Dossier — decker Stage");
    assert.ok(existsSync(join(folder, "Dossier", "presentation.toml")), (await readdir(folder)).join(", "));

    await person.fileBox(() => person.press(app, "ctrl+o"), join(folder, "Été.dks"));
    await person.windowCalled("Été — decker Stage");
    await app.until(SLIDE, "the slide of the presentation opened");

    await menu(app, "File", "exportPdf");
    await app.until("return document.querySelector('[data-pdf-dialog] .body:not([inert])') !== null", "the box of the PDF");
    const pdf = await person.fileBox(() => app.realClick("[data-pdf-dialog] button[type=submit]"), join(folder, "Imprimé"), { proposes: true });
    assert.equal(pdf.proposed, "Été.pdf");
    await until(async () => (await readFile(join(folder, "Imprimé.pdf"))).subarray(0, 5).toString() === "%PDF-", "the PDF");
    await person.press(app, "ctrl+w");
    await app.until("return document.querySelectorAll('button.recent').length === 3", "the recent presentations");
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
  // `decker file.dks`: the ending says which program it is.
  const alone = person.startBeside(app, [join(folder, "Copie.dks")]);
  await person.windowCalled("Copie — decker Stage").finally(alone.end);
}

/**
 * The keys as the system sends them: Shift+Tab has another name for it than Tab, and the web view does not know it. Then
 * texts other programs copied.
 */
async function keys() {
  const file = await copied("keys");
  const app = await opened(file);
  try {
    // The points of the second slide, whose last is one level in.
    const second = await app.run("return document.querySelectorAll('[data-slide-item]')[1].dataset.slideItem");
    await app.realClick(`[data-slide-item="${second}"]`);
    await app.until(`return document.querySelector('.sheet[data-slide="${second}"] img')?.naturalWidth > 0 && document.querySelectorAll('rect.frame[data-element]').length > 1`, "the second slide");
    const points = await app.run("return document.querySelectorAll('rect.frame[data-element]')[1].dataset.element");
    await app.realClick(`rect.frame[data-element="${points}"]`);
    await person.press(app, "Return");
    await app.until("return document.querySelector('[data-editing]') !== null", "the text to type in");
    await person.press(app, "ctrl+End", "Return");
    await person.type(app, "under it");
    await person.press(app, "Return", "shift+Tab");
    await person.type(app, "Second");
    // What other programs copied: lines, then a web page.
    await person.giveClipboard("Third\nFourth");
    await person.press(app, "Return");
    await save(app);
    await person.press(app, "ctrl+v");
    await save(app);
    await person.giveClipboard("<ul><li>a <b>site</b><ul><li>its mouth</li></ul></li></ul>", "text/html");
    await person.press(app, "Return");
    await save(app);
    await person.press(app, "ctrl+v");
    await save(app);
    const text = await readFile(file, "utf8");
    assert.match(text, /text = "Third"\nbullet = 0\n[^]*text = "Fourth"\nbullet = 0\n/, "lines pasted stay points");
    assert.match(text, /text = "a \*\*site\*\*"\nbullet = 0\n[^]*text = "its mouth"\nbullet = 1\n/, "a list of a page too");
    assert.match(text, /text = "under it"\nbullet = 1\n/, "a new point is on the level of the one before");
    assert.match(text, /text = "Second"\nbullet = 0\n/, "Shift+Tab takes it back, and the keyboard stays in the text");
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/** A picture comes from a box, from the window of another program, and from the clipboard. */
async function pictures() {
  const file = await copied("pictures");
  const folder = join(file, "../..");
  const [chosen, dropped] = ["Cuve à houle.png", "Mer d'été.png"].map((name) => join(folder, name));
  await writeFile(chosen, person.png());
  await writeFile(dropped, person.png(120, 120, [200, 80, 0]));
  const app = await opened(file);
  const shown = () => app.run("return document.querySelectorAll('rect.frame[data-element]').length");
  try {
    const before = await until(shown, "the elements of the slide");
    await person.fileBox(() => menu(app, "Insert", "insertPicture"), chosen);
    await until(async () => (await shown()) === before + 1, "the picture chosen");
    await person.drop(app, [dropped], ".sheet[data-slide]", { across: 0.3, down: 0.7 });
    await until(async () => (await shown()) === before + 2, "the picture dropped");
    await person.giveClipboard(person.png(60, 60, [0, 160, 60]), "image/png");
    await person.press(app, "ctrl+v");
    await until(async () => (await shown()) === before + 3, "the picture pasted");
    await save(app);
    const sources = [...(await readFile(file, "utf8")).matchAll(/source = "([^"]+\.png)"/g)].map((one) => one[1]);
    assert.ok(sources.some((one) => /Cuve/.test(one)) && sources.some((one) => /Mer/.test(one)), sources.join(", "));
    for (const one of sources) assert.ok(existsSync(join(file, "..", one)), `${one} is kept with the presentation`);
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/** Killed with unsaved work, decker offers it at the next start; closed by its button, it asks first. */
async function recovery() {
  const file = await copied("recovery");
  const text = await readFile(file, "utf8");
  const app = await opened(file);
  await write(app, "Kept");
  await until(async () => (await person.copiesIn(app.settingsFolder)).some((copy) => copy.includes("Kept")), "the recovery copy");
  await person.kill(app);
  assert.equal(await readFile(file, "utf8"), text, "the presentation is as it was");
  const again = await startApp("stage", [join(file, "..")], app);
  try {
    await again.until("return document.querySelector('[data-answer=take]') !== null", "the question");
    await again.realClick("[data-answer=take]");
    await again.until(saved("Not saved"), "the work that was kept");
    await answers(again, "Marées", "Escape");
    await answers(again, "Marées", "stay");
    await answers(again, "Marées", "save");
    assert.match(await readFile(file, "utf8"), /text = "Kept"/);
  } finally {
    await again.stop();
  }
}

/** The page of the window has died with unsaved work: the button that closes it asks, and the work is offered at the next start. */
async function deadPage() {
  const file = await copied("dead-page");
  const text = await readFile(file, "utf8");
  const app = await opened(file);
  try {
    await write(app, "Kept");
    // "Not saved" shows as soon as the text box is there, before the typed words reach the
    // program. Only once the recovery copy holds them can the page die without losing them.
    await until(async () => (await person.copiesIn(app.settingsFolder)).some((copy) => copy.includes("Kept")), "the recovery copy");
    await person.killPage(app);
    for (const answer of ["Wait", "Close window"]) {
      const before = person.screenWindows();
      desktop.closeWindow("Marées");
      const box = await person.newWindow(before);
      // The box starts on one of its two buttons.
      person.pressIn(box, answer === "Wait" ? "Escape" : "Return");
      if (answer === "Wait") {
        await until(async () => !person.screenWindows().some(({ id }) => id === box.id), "the box to go");
        assert.ok(desktop.windowTitled("Marées"), "the window stays");
      }
    }
    await until(async () => processesOf(app).length === 0, "the program to end");
    assert.equal(await readFile(file, "utf8"), text, "the presentation is as it was");
    await app.leave();
    const again = await startApp("stage", [join(file, "..")], app);
    try {
      await again.until("return document.querySelector('[data-answer=take]') !== null", "the question");
      await again.realClick("[data-answer=take]");
      await again.until(saved("Not saved"), "the work that was kept");
      await answers(again, "Marées", "save");
      assert.match(await readFile(file, "utf8"), /text = "Kept"/);
    } finally {
      await again.stop();
    }
  } finally {
    await person.kill(app);
  }
}

if (process.platform !== "linux") console.log("skipped: these steps are done on Linux only");
else if (!onAScreen()) await person.runParts({ files, keys, pictures, recovery, deadPage });
