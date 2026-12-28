// What we and a co-author both changed outside the text: a card in the review panel shows both, and the
// person chooses. The choice changes the file beside the document, and undo changes it back.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu } from "./steps.mjs";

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
  // Each side is read as it prints: the reference, then the field that differs.
  assert.match(said, /Waves\. \(2002\)\.[^]*Year 2002[^]*Year 2003/);
  assert.doesNotMatch(said, /[@{}]/);
  await entry.getByRole("button", { name: "Source" }).click();
  assert.match(await entry.innerText(), /@\w+\{doe[^]*@\w+\{doe/);
  await entry.getByRole("button", { name: "Source" }).click();
  const title = page.getByRole("article", { name: "Title block: Title" });
  assert.match(await title.innerText(), /From Ben\s+Tides of the bay/);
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

/** Whether a button can be clicked where it is, without a scroll. */
const inSight = (button) => button.evaluate((element) => {
  const box = element.getBoundingClientRect();
  const found = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
  return element.contains(found);
});

test("the buttons of a choice are in sight in a small window with three panels open", async () => {
  const NOTATION = "[notations.depth]\nsymbol = \"h\"\ndescription = \"Depth\"\n";
  const text = `+++\n${waiting(1, "notation", "depth", NOTATION.replace("Depth", "Water depth").replace('"h"', '"H"'))}+++\n\nThe depth $depth$.\n`;
  const { page } = await rig.open(text, { "notations.toml": NOTATION });
  await page.setViewportSize({ width: 1024, height: 640 });
  await menu(page, "View", "toggleDocument");
  if ((await page.locator("[data-pane=inspector]").count()) === 0) await menu(page, "View", "toggleInspector");
  await until(async () => (await page.locator(".side-panels > .side-panel").count()) === 3, "three panels");
  const card = page.getByRole("article", { name: "Notation depth" });
  // Both symbols are drawn, and what differs is said in words.
  await until(async () => (await card.locator("[data-symbol]").count()) === 2, "the two symbols");
  assert.match(await card.innerText(), /Yours\s+Meaning Depth\s+From Ben\s+Meaning Water depth/);
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, "differences-small.png") });
  for (const name of ["Keep mine", "Take theirs", "Keep both"]) {
    assert.ok(await inSight(card.getByRole("button", { name })), `${name} is in sight`);
  }
  await page.close();
});

test("a title that a script changed while changes are tracked is accepted like any other change", async () => {
  const proposed = waiting(4, "title", "title", 'title = "Tides of the bay"', "proposed = true\n");
  const { page, file } = await rig.open(`+++\ntitle = "Tides"\n\n${proposed}+++\n\nThe tide rises.\n`);
  const card = page.getByRole("article", { name: "Title block: Title" });
  assert.match(await card.innerText(), /Now\s+Tides[^]*Proposed\s+Tides of the bay/);
  assert.equal(await card.getByRole("button", { name: "Keep mine" }).count(), 0);
  await card.getByRole("button", { name: "Accept" }).click();
  await until(async () => (await page.locator("[data-difference]").count()) === 0, "the title to be accepted");
  await page.keyboard.press("Control+s");
  await until(async () => /title = "Tides of the bay"/.test(await readFile(file, "utf8")), "the title in the file");
});
