// What only the real windows of decker Library do, on Linux: papers dropped from another window, files and pictures
// chosen in the system's boxes, and one window for decker Write and decker Stage together, which sends to both.
// What it uses is in kit/apps/ui/smoke/person.mjs; how it runs, in driver.mjs.
//
//   npm run smoke                                        (in kit/apps/library, after e2e/app.smoke.mjs)
//   node e2e/person.smoke.mjs papers --times 5           (one part, five times)

import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { cp, mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { INVOKE, onAScreen, startApp, until } from "../../ui/smoke/driver.mjs";
import * as person from "../../ui/smoke/person.mjs";
import { menu } from "../../ui/smoke/steps.mjs";
import { LIBRARY, pdf } from "./samples.mjs";

const sample = fileURLToPath(new URL("../../../crates/decker-typeset/tests/samples/talk", import.meta.url));

/** Presses the button with a name, once it can be. */
const press = (app, name) =>
  app.until(`const one = [...document.querySelectorAll('button')].find((one) => one.innerText.trim() === ${JSON.stringify(name)} && !one.disabled); one?.click(); return one !== undefined`, `the button ${name}`);
const says = (app, text) => app.until(`return document.body.innerText.includes(${JSON.stringify(text)})`, `“${text}”`);
/** Chooses the entry or the picture whose card says a text. */
const choose = (app, text) =>
  app.until(`const one = [...document.querySelectorAll('[role=option]')].find((one) => one.innerText.includes(${JSON.stringify(text)})); one?.click(); return one !== undefined`, `the line “${text}”`);

/** Makes a library the person's own, as "Use as my library" does. */
async function own(app, kind, path) {
  const call = { type: "Manager", value: { type: "Choose", value: { kind, path } } };
  const chosen = await app.runAsync(INVOKE, "call", { call });
  assert.ok(chosen.ok && chosen.value.type !== "Failed", JSON.stringify(chosen));
}

/** Files of an entry: one chosen in the box, one dropped on its line, and papers dropped on the window. */
async function papers() {
  const folder = await person.folderFor("library-papers");
  const file = join(folder, "library.bib");
  const [sheet, script, known, stranger, notes, alone] = ["Mesures été.ods", "plot.py", "bore.pdf", "Unknown paper.pdf", "Field notes.pdf", "Lonely paper.pdf"].map((name) => join(folder, name));
  await writeFile(file, LIBRARY);
  await writeFile(sheet, "numbers");
  await writeFile(script, "print()");
  await writeFile(known, pdf("doi:10.5555/tides.1"));
  await writeFile(stranger, pdf("Nothing to find here"));
  await writeFile(notes, pdf("Notes of a field trip"));
  await writeFile(alone, pdf("A paper about sand alone"));
  const app = await startApp("library", [file]);
  const text = () => readFile(file, "utf8");
  try {
    await app.watch();
    await choose(app, "Channels of Made-Up");
    await person.fileBox(() => press(app, "Attach file…"), sheet);
    await until(async () => (await text()).includes("Mesures été.ods"), "the file attached");
    await app.run("[...document.querySelectorAll('.entries [role=option]')].find((one) => one.innerText.includes('Channels of Made-Up')).dataset.smoke = 'here'");
    await person.drop(app, [script], "[data-smoke=here]");
    await says(app, "plot.py attached to poe2002");
    // One paper on a line is attached there, whatever it is about.
    await person.drop(app, [notes], "[data-smoke=here]");
    await says(app, "Field notes.pdf attached to poe2002");
    // Under the list, it gets an entry of its own.
    const entries = () => text().then((now) => now.match(/^@(article|book|misc|inproceedings)/gim).length);
    const one = await entries();
    await person.drop(app, [alone], ".middle .status");
    await until(async () => (await entries()) === one + 1, "an entry for the paper dropped beside the lines");
    await says(app, "New entry from PDF");
    // Two papers at once: one finds the entry that has its DOI, the other gets an entry of its own.
    const before = (await text()).match(/^@(article|book|misc|inproceedings)/gim).length;
    await person.drop(app, [known, stranger], ".entries");
    await until(async () => {
      const now = await text();
      return now.includes("bore.pdf") && now.match(/^@(article|book|misc|inproceedings)/gim).length === before + 1;
    }, "both papers in the library");
    assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    await app.stop();
  }
}

/** On a screen of twice the dots, a file still goes to the entry it is dropped on. */
async function scaled() {
  const folder = await person.folderFor("library-scaled");
  const [file, script] = [join(folder, "library.bib"), join(folder, "plot.py")];
  await writeFile(file, LIBRARY);
  await writeFile(script, "print()");
  process.env.GDK_SCALE = "2";
  const app = await startApp("library", [file]).finally(() => delete process.env.GDK_SCALE);
  try {
    await app.until("return document.querySelectorAll('.entries [role=option]').length > 1", "the entries");
    assert.equal(await app.run("return devicePixelRatio"), 2);
    await app.run("[...document.querySelectorAll('.entries [role=option]')].find((one) => one.innerText.includes('Channels of Made-Up')).dataset.smoke = 'here'");
    await person.drop(app, [script], "[data-smoke=here]");
    await app.until("return document.body.innerText.includes('plot.py attached to')", "the file attached");
    assert.match(await app.run("return document.body.innerText"), /plot\.py attached to poe2002/);
  } finally {
    await app.stop();
  }
}

/** The library asked for by decker Write, then by decker Stage: one window, which sends to either. */
async function together() {
  const folder = await person.folderFor("library-together");
  const [file, shown, chosen] = [join(folder, "library.bib"), join(folder, "Pictures"), join(folder, "Cuve à houle.png")];
  await writeFile(file, LIBRARY);
  await mkdir(shown);
  await writeFile(join(shown, "pictures.toml"), "");
  await writeFile(chosen, person.png());
  const [paper, talk] = [join(folder, "Paper"), join(folder, "Talk")];
  await mkdir(paper);
  await writeFile(join(paper, "document.md"), "Bores are seen.\n");
  await cp(sample, talk, { recursive: true });
  const library = await startApp("library", [join(shown, "pictures.toml")]);
  const [write, stage] = [await startApp("write", [paper], library), await startApp("stage", [talk], library)];
  try {
    for (const app of [library, write, stage]) await app.watch();
    await own(library, "Pictures", join(shown, "pictures.toml"));
    await own(library, "Bibliography", file);
    await person.fileBox(() => press(library, "Add pictures…"), chosen);
    await until(async () => (await readFile(join(shown, "pictures.toml"), "utf8")).includes("Cuve"), "the picture in the library");
    assert.ok(existsSync(chosen), "the picture stays where it was");

    await write.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the page of decker Write");
    await write.click(".sheet[data-page='0'] img");
    await write.until("return document.querySelector('.caret') !== null", "the caret");
    await stage.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the slide of decker Stage");
    const [pictures] = await library.windows();
    const target = "return document.querySelector('header select')?.selectedOptions[0]?.innerText";
    for (const [app, name] of [[write, "Paper"], [stage, "Talk"]]) {
      await menu(app, "Insert", "insertLibraryPicture");
      await library.switchTo(pictures);
      await library.until(`${target} === ${JSON.stringify(name)}`, `the window to work for ${name}`);
      assert.equal((await library.windows()).length, 1, "the same window for both");
      await choose(library, "Cuve");
      await press(library, "Insert");
      await says(library, `Inserted in ${name}`);
      await app.until("return document.querySelector('[data-status=saved]')?.innerText === 'Not saved'", `the picture in ${name}`);
      await menu(app, "File", "save");
      await app.until("return document.querySelector('[data-status=saved]')?.innerText === 'Saved'", "the save");
    }
    assert.match(await readFile(join(paper, "document.md"), "utf8"), /Cuve/);
    assert.match(await readFile(join(talk, "presentation.toml"), "utf8"), /Cuve/);

    // The bibliography has a window of its own, the same whoever asks for it.
    await menu(write, "Insert", "openBibliography");
    await until(async () => (await library.windows()).length === 2, "the window of the bibliography");
    await menu(stage, "Insert", "openBibliography");
    await library.switchTo((await library.windows()).find((one) => one !== pictures));
    await library.until(`${target} === 'Talk'`, "the bibliography to work for decker Stage");
    assert.equal((await library.windows()).length, 2, "one window for the bibliography");
    assert.equal(person.librariesOf(library), 1, "one decker Library for both");
    for (const app of [library, write, stage]) assert.deepEqual(await app.errors(), [], "no error in the page");
  } finally {
    for (const app of [stage, write, library]) await app.stop();
  }
}

if (process.platform !== "linux") console.log("skipped: these steps are done on Linux only");
else if (!onAScreen()) await person.runParts({ papers, scaled, together });
