// decker Stage from end to end: leaving a presentation asks about unsaved changes, as in decker
// Write (kit/apps/write/e2e/leaving.test.mjs, which goes through every way out).

import assert from "node:assert/strict";
import { mkdtemp, readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const status = (page, name) => page.locator(`[data-status=${name}]`).innerText();
const question = (page) => page.getByRole("alertdialog");
/** The number of slides in the file. */
const inFile = async (file) => (await readFile(file, "utf8")).split("[[slides]]").length - 1;

/** Adds a slide and waits until the session has it. */
async function addSlide(page, count) {
  await page.keyboard.press("Control+Shift+n");
  await until(async () => (await status(page, "slides")) === `${count} slides`, `${count} slides`);
}

test("Close asks about unsaved changes, and what is dropped is not offered again", async () => {
  const { page, file } = await rig.open();
  await addSlide(page, 4);
  // Notes typed a moment ago wait for a pause: they are part of what is asked about.
  await page.locator("[data-notes]").fill("Said at last.");
  await page.keyboard.press("Control+w");
  await question(page).getByRole("button", { name: "Cancel" }).click();
  assert.equal(await status(page, "slides"), "4 slides");

  await page.keyboard.press("Control+w");
  await question(page).getByRole("button", { name: "Don't save" }).click();
  await page.getByRole("button", { name: "New presentation…" }).waitFor();
  assert.equal(await page.title(), "decker Stage");
  assert.equal(await inFile(file), 3);
  await page.locator("button.recent").first().click();
  await page.waitForSelector(".sheet img");
  assert.equal(await status(page, "slides"), "3 slides");
  assert.equal(await page.locator("[data-answer=take]").count(), 0);
  await page.close();
});

test("a presentation that is open in another window stays among the recent ones", async () => {
  const { page, folder } = await rig.open();
  await page.keyboard.press("Control+w");
  const recent = page.locator("button.recent", { hasText: folder.split("/").at(-1) });
  await recent.waitFor();
  const other = await rig.openAt(folder);
  await recent.click();
  await page.getByText("is already open in another decker window").waitFor();
  assert.equal(await recent.count(), 1, "it is only open elsewhere");
  // Closed there, it opens here.
  await other.keyboard.press("Control+w");
  await other.getByRole("button", { name: "New presentation…" }).waitFor();
  await recent.click();
  await page.waitForSelector(".sheet img");
  await other.close();
  await page.close();
});

test("a new presentation asks what becomes of the one that is open", async () => {
  const { page, file } = await rig.open();
  await addSlide(page, 4);
  const made = join(await mkdtemp(join(tmpdir(), "decker-stage-leaving-")), "made.dks");
  page.once("dialog", (dialog) => dialog.accept(made));
  await page.keyboard.press("Control+n");
  await question(page).getByRole("button", { name: "Save", exact: true }).click();
  await until(async () => (await page.title()).includes("made"), "the new presentation");
  assert.equal(await inFile(file), 4);
  await page.close();
});
