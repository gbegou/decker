// The caption and the credit of a picture in decker Write: kept with the picture wherever it is used,
// shown under a figure or not.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { lateMessages } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";
import { savedMatching } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** A gray tank, wide enough to click on. */
const TANK = '<svg xmlns="http://www.w3.org/2000/svg" width="300" height="120"><rect width="300" height="120" fill="#89a"/></svg>';

/** Two figures of one picture; the second has words of its own. */
const TEXT = `+++
[[pictures]]
file = "tank.svg"
caption = "The tank."
+++

![The tank.](tank.svg)

![Seen from above.](tank.svg)
`;

/** Opens the document with its first figure selected. */
async function withFigure(options) {
  const opened = await rig.open(TEXT, { "tank.svg": TANK }, options);
  const box = await opened.page.locator(".sheet img").first().boundingBox();
  await opened.page.mouse.click(box.x + box.width / 2, box.y + box.height * 0.13);
  const panel = opened.page.getByRole("region", { name: "Properties" });
  if ((await panel.count()) === 0) await opened.page.keyboard.press("F4");
  await panel.locator("[data-picture-credit]").waitFor();
  return { ...opened, panel };
}

test("a credit is written once and shown under one figure, a caption is changed wherever it is the picture's", async () => {
  const { page, file, panel } = await withFigure();
  const field = (name) => panel.locator(`[data-picture-field=${name}]`);
  assert.equal(await panel.locator("[data-show-credit]").isDisabled(), true, "there is no credit to show yet");
  await field("author").fill("Ana Le Gall");
  await field("license").fill("CC BY 4.0");
  await field("link").fill("https://example.org/tank");
  await field("link").press("Tab");
  await panel.locator("[data-show-credit]").check();
  await panel.locator("[data-picture-caption]").fill("The wave tank.");
  await panel.locator("[data-picture-caption]").press("Tab");
  const text = await savedMatching(page, file, /credit="under"/);
  assert.match(text, /credit = "Ana Le Gall"\nlicense = "CC BY 4\.0"\nlink = "https:\/\/example\.org\/tank"/);
  assert.match(text, /!\[The wave tank\.\]\(tank\.svg\)\{credit="under"\}/);
  assert.match(text, /!\[Seen from above\.\]\(tank\.svg\)\n/, "the words of the second figure are its own");
  await page.close();
});

test("a caption is hidden and shown again without being lost", async () => {
  const { page, file, panel } = await withFigure();
  const shown = panel.locator("[data-show-caption]");
  assert.equal(await shown.isChecked(), true);
  await shown.uncheck();
  assert.match(await savedMatching(page, file, /!\[\]\(tank\.svg\)/), /caption = "The tank\."/);
  await shown.check();
  await until(async () => (await panel.locator("[data-picture-caption]").inputValue()) === "The tank.", "the caption");
  await savedMatching(page, file, /!\[The tank\.\]\(tank\.svg\)/);
  await page.close();
});

test("what is typed about a picture stays while the answer to the change before arrives", async () => {
  const late = { prepare: (made) => lateMessages(made, '"type":"(Whole|Block)"') };
  const { page, file, panel } = await withFigure(late);
  for (const [name, words] of [
    ["author", "Ana Le Gall"],
    ["license", "CC BY 4.0"],
    ["link", "https://example.org/tank"],
    ["caption", "The wave tank."],
  ]) {
    const field = panel.locator(name === "caption" ? "[data-picture-caption]" : `[data-picture-field=${name}]`);
    // A change of a moment before, whose answer comes while the field is typed in.
    await field.fill("Before");
    await field.press("Tab");
    await field.fill(words);
    await page.waitForTimeout(700);
    assert.equal(await field.inputValue(), words, `${name}: what was typed is still there`);
    await field.press("Tab");
  }
  // The figure is sent whole with where its credit is: its caption must not be the one from before.
  await panel.locator("[data-show-credit]").check();
  const text = await savedMatching(page, file, /credit="under"/);
  assert.match(text, /caption = "The wave tank\."\ncredit = "Ana Le Gall"\nlicense = "CC BY 4\.0"\nlink = "https:\/\/example\.org\/tank"/);
  assert.match(text, /!\[The wave tank\.\]\(tank\.svg\)\{credit="under"\}/);
  await page.close();
});

test("a caption is saved while the keyboard is still in its field", async () => {
  const { page, file, panel } = await withFigure();
  await panel.locator("[data-picture-caption]").fill("The wave tank.");
  await page.keyboard.press("Control+s");
  await until(async () => /!\[The wave tank\.\]/.test(await readFile(file, "utf8")), "the caption in the file");
  await page.close();
});
