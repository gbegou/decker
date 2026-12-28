// What we and a co-author both changed outside the text: a card in the review panel shows both, and the
// person chooses. The choice changes the file beside the document, and undo changes it back.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => (rig = await start()));
after(async () => rig?.stop());

const waiting = (id, of, name, theirs, more = "") => `[[differences]]
id = ${id}
of = "${of}"
name = "${name}"
author = "Ben"
${more}date = "2026-12-20T10:00:00Z"
${theirs === null ? "" : `theirs = ${JSON.stringify(theirs)}\n`}`;
const OURS = "@book{doe, title = {Waves}, year = 2002}\n";
const TEXT = `+++
title = "Tides"
bibliography = ["refs.bib"]

${waiting(1, "entry", "doe", "@book{doe, title = {Waves}, year = 2003}\n", 'file = "refs.bib"\n')}
${waiting(2, "title", "title", 'title = "Tides of the bay"')}
${waiting(3, "file", "data.csv", null)}+++

The tide rises [@doe].
`;

test("a choice between ours and theirs is made in the review panel, and can be taken back", async () => {
  const { page, file } = await rig.open(TEXT, { "refs.bib": OURS, "data.csv": "1\n" });
  const entries = () => readFile(join(dirname(file), "refs.bib"), "utf8");
  // The panel opens by itself: nothing on the pages says that something waits.
  const cards = page.locator("[data-difference]");
  await until(async () => (await cards.count()) === 3, "the three cards");
  const entry = page.getByRole("article", { name: "Bibliography entry doe" });
  const said = await entry.innerText();
  assert.match(said, /You and Ben both changed this/);
  assert.match(said, /Yours[^]*2002[^]*From Ben[^]*2003/);
  // Two titles cannot both be kept, nor a file that he deleted.
  assert.equal(await page.getByRole("button", { name: "Keep both" }).count(), 1);
  assert.match(await page.getByRole("article", { name: "File data.csv" }).innerText(), /From Ben: Deleted/);
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, "differences.png") });

  await entry.getByRole("button", { name: "Take theirs" }).focus();
  await page.keyboard.press("Enter");
  await until(async () => (await cards.count()) === 2, "the choice to be made");
  assert.match(await entries(), /2003/);
  // The card that took its place has the keyboard, on the same button.
  await until(
    () => page.evaluate(() => document.activeElement.closest("[data-difference]")?.dataset.difference === "2"),
    "the next card to have the keyboard",
  );
  await page.keyboard.press("Enter");
  await until(async () => (await cards.count()) === 1, "the title to be chosen");
  await page.getByRole("button", { name: "Keep mine" }).click();
  await until(async () => (await cards.count()) === 0, "nothing to wait");
  await page.keyboard.press("Control+s");
  // The file may already hold the title from an earlier save: wait for the one without the differences.
  await until(async () => {
    const text = await readFile(file, "utf8");
    return /Tides of the bay/.test(text) && !/differences/.test(text);
  }, "the title to be saved, and no difference left in the file");

  // All three can be taken back, with the file.
  await page.locator(".sheet").first().click();
  for (let left = 1; left <= 3; left += 1) {
    await page.keyboard.press("Control+z");
    await until(async () => (await cards.count()) === left, `${left} to wait again`);
  }
  assert.equal(await entries(), OURS);
  await page.close();
});
