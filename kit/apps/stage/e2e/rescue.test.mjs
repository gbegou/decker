// decker Stage from end to end, when things go wrong: the program dies before a save, or
// someone else writes the file meanwhile. The same as Write's (kit/apps/write/e2e/
// rescue.test.mjs): a presentation has a session, a thread and a page of its own.

import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const status = (page, name) => page.locator(`[data-status=${name}]`).innerText();

/** Adds a slide and waits until the session has it. */
async function addSlide(page, count) {
  await page.keyboard.press("Control+Shift+n");
  await until(async () => (await status(page, "slides")) === `${count} slides`, `${count} slides`);
  await until(async () => (await status(page, "saved")) === "Not saved", "the change to be shown");
}

/** The number of slides in the file. */
const inFile = async (file) => (await readFile(file, "utf8")).split("[[slides]]").length - 1;

test("the slides made without a pause are offered after the program died; dropped, the file is untouched", async () => {
  const { page, file, folder } = await rig.open();
  await addSlide(page, 4);
  // A copy is written aside every 15 seconds; the person never stops typing meanwhile.
  const end = Date.now() + 17_000;
  while (Date.now() < end) {
    await page.keyboard.type("a");
    await page.keyboard.press("Backspace");
    await new Promise((resolve) => setTimeout(resolve, 150));
  }
  await rig.crash();
  await page.close();
  assert.equal(await inFile(file), 3, "nothing was saved");

  let again = await rig.openAt(folder);
  await again.locator("[data-answer=take]").click();
  await until(async () => (await status(again, "slides")) === "4 slides", "the slide made before the crash");
  await rig.crash();
  await again.close();

  // Not saved yet: offered again, and dropped this time.
  again = await rig.openAt(folder);
  await again.locator("[data-answer=drop]").click();
  await again.locator("[data-answer=drop]").waitFor({ state: "detached" });
  assert.equal(await status(again, "slides"), "3 slides");
  await rig.crash();
  await again.close();
  again = await rig.openAt(folder);
  assert.equal(await again.locator("[data-answer=take]").count(), 0, "it is not offered any more");
  await again.close();
  assert.equal(await inFile(file), 3);
});

test("a presentation changed outside is read again, or asked about when it changed here too", async () => {
  const { page, file } = await rig.open();
  const text = await readFile(file, "utf8");
  await writeFile(file, `${text}\n[[slides]]\nlayout = "Title and content"\n`);
  await page.getByText("Reloaded: the document changed on disk").waitFor();
  await until(async () => (await status(page, "slides")) === "4 slides", "the slide of the co-author");
  await page.getByRole("button", { name: "Close" }).click();

  await addSlide(page, 5);
  await writeFile(file, text);
  await page.getByText("The document changed on disk, and you have unsaved changes.").waitFor();
  assert.equal(await status(page, "slides"), "5 slides", "nothing is lost before the answer");
  await page.getByRole("button", { name: "Keep my version" }).click();
  await page.keyboard.press("Control+s");
  await until(async () => (await status(page, "saved")) === "Saved", "the presentation to be saved");
  assert.equal(await inFile(file), 5);

  await addSlide(page, 6);
  await writeFile(file, text);
  await page.getByRole("button", { name: "Reload from disk" }).click();
  await until(async () => (await status(page, "slides")) === "3 slides", "the slides of the file");
  assert.equal(await readFile(file, "utf8"), text);
  await page.close();
});
