// decker Write from end to end, when things go wrong: the program dies before a save, or
// someone else (a co-author's sync folder, another program) writes the file meanwhile.
//
// What a person can lose here is their text: each test ends by reading the file on the disk.

import assert from "node:assert/strict";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const TEXT = "The tide moves water.\n";
const status = (page, name) => page.locator(`[data-status=${name}]`).innerText();

/** Types at the end of the document and waits until the session has it. */
async function type(page, words) {
  await page.keyboard.press("Control+End");
  const before = await status(page, "words");
  await page.keyboard.type(words);
  await until(async () => (await status(page, "words")) !== before, "the words to be counted");
  await until(async () => (await status(page, "saved")) === "Not saved", "the change to be shown");
}

/** Saves and gives the file. */
async function saved(page, file) {
  await page.keyboard.press("Control+s");
  await until(async () => (await status(page, "saved")) === "Saved", "the document to be saved");
  return readFile(file, "utf8");
}

test("work typed without a pause is kept aside: when the program dies, it is offered at the next opening", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  await type(page, " Sand too.");
  // A copy is written aside every 15 seconds; the person never stops typing meanwhile.
  const end = Date.now() + 17_000;
  while (Date.now() < end) {
    await page.keyboard.type("a");
    await page.keyboard.press("Backspace");
    await new Promise((resolve) => setTimeout(resolve, 150));
  }
  await rig.crash();
  await page.close();
  assert.equal(await readFile(file, "utf8"), TEXT, "nothing was saved");

  const again = await rig.openAt(folder);
  await again.locator("[data-answer=take]").click();
  await until(async () => (await status(again, "words")) === "6 words", "the words typed before the crash");
  assert.match(await saved(again, file), /^The tide moves water\.\sSand too\.a?\n$/);
  await again.close();
});

test("work taken back and lost again before a save is offered again; dropped, it is not", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  await writeFile(join(folder, ".document.md.recovery"), "Work of the last time.\n");
  await page.close();
  // Taken back, and the program dies at once.
  await rig.crash();
  let again = await rig.openAt(folder);
  await again.locator("[data-answer=take]").click();
  await until(async () => (await status(again, "words")) === "5 words", "the work of the last time");
  await rig.crash();
  await again.close();
  again = await rig.openAt(folder);
  await again.locator("[data-answer=drop]").click();
  await again.locator("[data-answer=drop]").waitFor({ state: "detached" });
  assert.equal(await status(again, "words"), "4 words");
  await rig.crash();
  await again.close();
  again = await rig.openAt(folder);
  assert.equal(await again.locator("[data-answer=take]").count(), 0, "it is not offered any more");
  await again.close();
  assert.equal(await readFile(file, "utf8"), TEXT);
});

test("a file changed outside is read again when nothing was typed here", async () => {
  const { page, file } = await rig.open(TEXT);
  await writeFile(file, "The tide moves water, says Ben.\n");
  await page.getByText("Reloaded: the document changed on disk").waitFor();
  await until(async () => (await status(page, "words")) === "6 words", "the words of the co-author");
  await page.close();
});

test("a file changed outside while something is typed here: mine is kept, or theirs is read, as the person says", async () => {
  for (const [answer, expected] of [["Keep my version", /^The tide moves water\.\sSand too\.\n$/], ["Reload from disk", /^The tide moves water, says Ben\.\n$/]]) {
    const { page, file } = await rig.open(TEXT);
    await type(page, " Sand too.");
    await writeFile(file, "The tide moves water, says Ben.\n");
    await page.getByText("The document changed on disk, and you have unsaved changes.").waitFor();
    await page.getByRole("button", { name: answer }).click();
    if (answer === "Keep my version") {
      assert.match(await saved(page, file), expected);
    } else {
      await until(async () => (await status(page, "words")) === "6 words", "the words of the co-author");
      assert.match(await readFile(file, "utf8"), expected);
    }
    await page.close();
  }
});

test("a .dkw file another program replaced is not written over before the person says so", async () => {
  // A document file made by the program itself, then a second one put in its place.
  const folder = await mkdtemp(join(tmpdir(), "decker-e2e-rescue-"));
  const [mine, theirs] = [join(folder, "paper.dkw"), join(folder, "theirs.dkw")];
  for (const path of [mine, theirs]) {
    const { page } = await rig.open(TEXT);
    page.on("dialog", (dialog) => void dialog.accept(path));
    await page.keyboard.press("Control+Shift+s");
    await until(async () => (await readFile(path).catch(() => null)) !== null, `${path} to be written`);
    await page.close();
  }
  const page = await rig.openAt(mine);
  await type(page, " Sand too.");
  const other = await readFile(theirs);
  await writeFile(mine, other);
  await page.keyboard.press("Control+s");
  await page.locator("[data-question=file-changed]").waitFor();
  assert.deepEqual(await readFile(mine), other, "the file of the co-author is still there");
  assert.equal(await status(page, "saved"), "Not saved", "the window does not say the work is in the file");
  await page.locator("[data-answer=replace]").click();
  await until(async () => (await status(page, "saved")) === "Saved", "the document to be saved over");
  assert.notDeepEqual(await readFile(mine), other);
  await page.close();
  const again = await rig.openAt(mine);
  assert.equal(await status(again, "words"), "6 words", "the file holds the work");
  await again.close();
});
