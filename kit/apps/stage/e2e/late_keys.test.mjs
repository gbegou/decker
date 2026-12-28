// Home, End and the arrows up and down in the text of a slide, pressed before the slide shows the letters
// typed just before: they go where they would have gone on a slide with those letters.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { BY_LINES, atOnce, keepsBack, typesAndPresses } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Waits until the caret stays where it is for longer than a key takes to come back. */
async function atRest(page) {
  let last = null;
  await until(async () => {
    const at = await page.locator("line[data-caret]").evaluateAll((all) => all.map((one) => ["x1", "y1", "y2"].map((name) => one.getAttribute(name)).join()));
    const still = at.length === 1 && at[0] === last;
    last = at[0] ?? null;
    if (!still) await new Promise((resolve) => setTimeout(resolve, 250));
    return still;
  }, "the caret to rest");
}

/** Opens the sample with the caret at the end of the text of its second slide. */
async function typing() {
  const opened = await rig.open(1, keepsBack);
  const { page } = opened;
  await page.locator("[data-slide-item]").nth(1).click();
  await until(async () => (await page.locator("rect.frame[data-element]").count()) > 2, "the elements of the second slide, which has more than the first");
  const box = await page.locator("rect.frame[data-element]").nth(1).boundingBox();
  await page.mouse.dblclick(box.x + 60, box.y + 20);
  await page.locator("textarea[data-editing]").waitFor({ state: "attached" });
  await page.keyboard.press("Control+End");
  await atRest(page);
  return opened;
}

/** Saves and gives the text of the file. */
async function saved({ page, file }) {
  const state = page.locator("[data-status=saved]");
  await until(async () => (await state.innerText()) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await state.innerText()) === "Saved", "the presentation to be saved");
  return readFile(file, "utf8");
}

test("a key that goes by lines waits for the letters typed before it, and nothing overtakes it", async () => {
  for (const all of BY_LINES) {
    const [slow, fast] = [await typing(), await typing()];
    await typesAndPresses(slow.page, all, () => atRest(slow.page));
    await atOnce(fast.page, () => typesAndPresses(fast.page, all));
    assert.equal(await saved(fast), await saved(slow), JSON.stringify(all));
    for (const { page } of [slow, fast]) await page.close();
  }
});
