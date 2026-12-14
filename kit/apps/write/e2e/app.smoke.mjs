// A smoke test of the real app: the built decker Write, in its own window.
//
// It opens a small document, checks that its page is shown, that text typed in the
// window reaches the session and the page, that the document is saved from the File
// menu, that the dialog to open a document is allowed, and that no error shows in the
// page. How to run it, and what it needs: kit/apps/ui/smoke/driver.mjs.
//
//   npm run smoke          (in kit/apps/write)
//
// DECKER_WRITE names the program (default: kit/target/debug/decker-write);
// DECKER_SHOTS a folder for pictures of the window.

import assert from "node:assert/strict";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { INVOKE, onAScreen, startApp, until } from "../../ui/smoke/driver.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const program = process.env.DECKER_WRITE ?? join(here, "../../../target/debug/decker-write");
const shots = process.env.DECKER_SHOTS;

if (!onAScreen()) {
  const folder = await mkdtemp(join(tmpdir(), "decker-write-app-"));
  const file = join(folder, "document.md");
  await writeFile(file, "# Title\n\nSome words.\n");
  const app = await startApp(program, [folder]);
  try {
    await app.watch();
    // The app was started for the document: its page is shown, as a push of the session.
    await app.until("return document.querySelector('.sheet img')?.naturalWidth > 0", "the page");
    const words = "return document.querySelector('[data-status=words]').innerText";
    assert.equal(await app.run(words), "3 words");
    if (shots) await app.shot(join(shots, "write-opened.png"));

    // A click in the outline puts the caret in the heading; typed text goes there.
    await app.click("nav button");
    await app.until("return document.querySelector('.caret') !== null", "the caret");
    await app.type("textarea", "New ");
    await app.until(`${words} === '4 words'`, "the typed word");

    // Saved from the File menu, the first of the menu bar.
    await app.run("document.querySelector('[role=menubar] [role=menuitem]').click()");
    await app.until("return document.querySelector('[data-menu-command=save]') !== null", "the File menu");
    await app.run("document.querySelector('[data-menu-command=save]').click()");
    await until(() => readFile(file, "utf8").then((text) => text.includes("# New Title")), "the file to be saved");
    if (shots) await app.shot(join(shots, "write-edited.png"));

    // The dialog to open a document is allowed and shows; Escape closes it.
    const open = () => app.runAsync(INVOKE, "plugin:dialog|open", { options: { multiple: false } });
    assert.deepEqual(await app.cancelDialog(open), { ok: true, value: null }, "the dialog answers nothing chosen");

    assert.deepEqual(await app.errors(), [], "no error in the page");
    console.log("ok: decker Write starts, shows, edits and saves in its own window");
  } finally {
    await app.stop();
  }
}
