// A smoke test of the real app: the built decker Stage, in its own window.
//
// It opens a copy of the sample presentation, checks that its slides are shown, that a
// slide is chosen, a text box added and typed in, and the presentation saved, all
// through Tauri; that the clipboard and the dialogs may be used; that a build plays, that slides
// and layouts come from another presentation; that an assistant's program finds the window;
// that the diagnostics are copied; that F5 opens decker Talk; and that no error shows in the page. How to run it, and what it needs: kit/apps/ui/smoke/driver.mjs.
//
//   npm run smoke          (in kit/apps/stage)
//
// DECKER_STAGE names the program (default: kit/target/debug/decker-stage);
// DECKER_SHOTS a folder for pictures of the window.

import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { cp, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as desktop from "../../ui/smoke/desktop.mjs";
import { INVOKE, KEYS, onAScreen, startApp, until } from "../../ui/smoke/driver.mjs";
import { assistantSees, copiesDiagnostics, menu } from "../../ui/smoke/steps.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const program = process.env.DECKER_STAGE ?? join(here, "../../../target/debug/decker-stage");
const sample = join(here, "../../../crates/decker-typeset/tests/samples/talk");
const shots = process.env.DECKER_SHOTS;

/**
 * Chooses a slide by its number, from 1, in the strip. The strip also has the names of the
 * sections, so a slide is found by what marks it as one, never by its place in the list.
 */
async function showSlide(app, number) {
  const ids = await app.run("return [...document.querySelectorAll('[data-slide-item]')].map((item) => item.dataset.slideItem)");
  const id = ids[number - 1];
  await app.click(`[data-slide-item="${id}"]`);
  await app.until(`return document.querySelector('.sheet[data-slide="${id}"] img')?.naturalWidth > 0`, `slide ${number} on the canvas`);
}

/** The builds of a slide play in the preview, in the web view of the system. */
async function buildPlays(app) {
  await showSlide(app, 2);
  await app.click("[data-play='1']");
  await app.until("return document.querySelector('[data-preview] p')?.innerText.startsWith('Click 1 of ')", "the first click to play");
  await app.until("return document.querySelector('[data-preview] [data-screen] img')?.naturalWidth > 0", "the slide that plays");
  if (shots) await app.shot(join(shots, "stage-build.png"));
  await app.press(KEYS.escape);
  await app.until("return document.querySelector('[data-preview]') === null", "the preview to close");
}

/**
 * A slide, then the layouts, taken from another presentation, chosen in the dialog of the
 * system. The other one is the sample with a theme of another name, and a file of layouts of it.
 */
async function reuses(app) {
  const other = join(await mkdtemp(join(tmpdir(), "decker-stage-other-")), "Autre exposé");
  await cp(sample, other, { recursive: true });
  const text = await readFile(join(other, "presentation.toml"), "utf8");
  await writeFile(join(other, "presentation.toml"), text.replaceAll('"Ocean"', '"Desert"'));

  const slides = "return document.querySelectorAll('[data-slide-item]').length";
  const before = await app.run(slides);
  await app.answerDialog(() => menu(app, "Slide", "slidesFrom"), join(other, "presentation.toml"));
  await app.until("return document.querySelector('[data-pick=\"0\"] img')?.naturalWidth > 0", "the slides to choose from");
  if (shots) await app.shot(join(shots, "stage-picker.png"));
  await app.click('[data-pick="0"]');
  await app.click("[data-pick-bring]");
  await app.until(`${slides} === ${before + 1}`, "the slide brought");

  const layouts = join(dirname(other), "Laboratoire.dkl");
  const call = (type, value) => app.runAsync(INVOKE, "call", { call: { type, value } });
  const opened = await call("Open", { path: other, author: "" });
  const { session } = opened.value.value;
  assert.equal((await call("LayoutsSave", { session, path: layouts })).value.type, "Done", "the file of layouts is written");
  await call("Close", { session });
  await app.answerDialog(() => menu(app, "Slide", "applyLayouts"), layouts);
  await menu(app, "Slide", "editLayouts");
  await app.until("return document.querySelector('[data-design-item=\"Theme:Desert\"]') !== null", "the layouts of the file");
  if (shots) await app.shot(join(shots, "stage-layouts.png"));
  await menu(app, "Slide", "editLayouts");
  await app.until("return document.querySelector('[data-slide-item]') !== null", "the slides again");
}

if (!onAScreen()) {
  const folder = await mkdtemp(join(tmpdir(), "decker-stage-app-"));
  await cp(sample, folder, { recursive: true });
  const file = join(folder, "presentation.toml");
  const app = await startApp(program, [folder]);
  try {
    await app.watch();
    // The app was started for the presentation: the sorter lists its slides, the
    // canvas shows the first. Pages come as pushes from the session.
    await app.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the slide on the canvas");
    await app.until("return document.querySelectorAll('[data-slide-item]').length === 3", "the three slides");
    await app.until("return [...document.querySelectorAll('[data-slide-item] img')].every((img) => img.naturalWidth > 0)", "the thumbnails");
    if (shots) await app.shot(join(shots, "stage-opened.png"));

    // The third slide, with its picture, through the sorter.
    await showSlide(app, 3);
    await app.until("return document.querySelectorAll('rect.frame[data-element]').length === 7", "the elements of the third slide");

    // A text box, typed in on the canvas, then saved from the File menu.
    await app.click("[data-command=insertTextBox]");
    await app.until("return document.querySelector('[data-editing]') !== null", "the text box to type in");
    await app.type("textarea[data-editing]", "Smoke");
    await app.until("return document.querySelector('[data-status=saved]')?.innerText === 'Not saved'", "the change");
    await app.run("document.querySelector('[role=menubar] [role=menuitem]').click()");
    await app.until("return document.querySelector('[data-menu-command=save]') !== null", "the File menu");
    await app.run("document.querySelector('[data-menu-command=save]').click()");
    await app.until("return document.querySelector('[data-status=saved]')?.innerText === 'Saved'", "the save");
    assert.match(await readFile(file, "utf8"), /text = "Smoke"/);
    if (shots) await app.shot(join(shots, "stage-edited.png"));

    // The clipboard, as text, through its plugin: what the capabilities allow.
    const written = await app.runAsync(INVOKE, "plugin:clipboard-manager|write_text", { text: "from decker" });
    assert.deepEqual(written, { ok: true, value: null }, "the clipboard is written");
    const read = await app.runAsync(INVOKE, "plugin:clipboard-manager|read_text", {});
    assert.deepEqual(read, { ok: true, value: "from decker" }, "the clipboard is read");

    // The dialog to open a presentation is allowed and shows; Escape closes it, and
    // nothing chosen is an answer like any other.
    const open = () => app.runAsync(INVOKE, "plugin:dialog|open", { options: { multiple: false } });
    const opened = await app.cancelDialog(open, shots && join(shots, "stage-dialog.png"));
    assert.deepEqual(opened, { ok: true, value: null }, "the dialog answers nothing chosen");

    await buildPlays(app);
    console.log("ok: a build plays");
    await reuses(app);
    console.log("ok: a slide and the layouts of another presentation are taken");
    await assistantSees(app, program, folder);
    await copiesDiagnostics(app, () => menu(app, "Help", "copyDiagnostics"));
    console.log("ok: the diagnostics are copied");

    // F5 presents with decker Talk, a program of its own beside Stage, joined to it by pipes.
    const beside = join(dirname(program), `decker-talk${process.platform === "win32" ? ".exe" : ""}`);
    if (existsSync(beside)) {
      const before = desktop.windowCount();
      await app.press(KEYS.f5);
      const shown = async () =>
        process.platform === "win32" ? desktop.titlesOf("decker-talk").length > 0 : desktop.windowCount() > before;
      await until(shown, "the window of decker Talk").catch(async (error) => {
        const refused = await app.run("return document.querySelector('.status .refused')?.innerText ?? null");
        throw new Error(`${error.message} (refused: ${refused})`);
      });
      // Joined: Talk shows the slide of Stage's session a moment later.
      await new Promise((resolve) => setTimeout(resolve, 3000));
      if (shots) app.screen(join(shots, "stage-presents.png"));
      console.log("ok: decker Stage presents with decker Talk");
    }

    assert.deepEqual(await app.errors(), [], "no error in the page");
    console.log("ok: decker Stage starts, shows, edits and saves in its own window");
  } finally {
    await app.stop();
  }
}
