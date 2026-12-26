// The caption and the credit of a picture in decker Stage: kept with the picture, and shown under
// it, in the corner of the slide or at its foot.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { firstSheet } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Opens the sample with the picture of its third slide selected. */
async function withPicture() {
  const opened = await rig.open();
  const { page } = opened;
  await page.locator("[data-slide-item]").nth(2).click();
  const frames = page.locator("rect.frame[data-element]");
  await until(async () => (await frames.count()) === 7, "the elements of the slide");
  const box = await frames.nth(1).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 3);
  const panel = page.locator("[data-element-panel] [data-picture-credit]");
  await panel.waitFor();
  return { ...opened, panel };
}

/** Saves until the file says something. */
async function says(page, file, pattern) {
  await until(async () => {
    await page.keyboard.press("Control+s");
    return pattern.test(await readFile(file, "utf8"));
  }, `${pattern} in the file`);
}

test("the credit of a picture is written once and shown where it is asked", async () => {
  const { page, file, panel } = await withPicture();
  assert.equal(await panel.locator("[data-show-caption]").isChecked(), true);
  await panel.locator("[data-picture-field=author]").fill("Ana Le Gall");
  await panel.locator("[data-picture-field=license]").fill("CC BY 4.0");
  await panel.locator("[data-picture-field=license]").press("Tab");
  await says(page, file, /\[\[pictures\]\]\nfile = "tank\.png"\ncredit = "Ana Le Gall"\nlicense = "CC BY 4\.0"/);
  let before = await firstSheet(page.locator("main"));
  await panel.locator("[data-show-credit]").check();
  for (const place of ["Under", "Corner", "Footer"]) {
    await panel.locator("[data-credit-place]").selectOption(place);
    await says(page, file, new RegExp(`^credit = "${place.toLowerCase()}"`, "m"));
    await until(async () => (await firstSheet(page.locator("main"))) !== before, `the slide with its credit: ${place}`);
    before = await firstSheet(page.locator("main"));
  }
  assert.equal(await page.locator("aside.right button.error").count(), 0);
  await page.close();
});

test("a caption taken from the slide is kept with the picture, and comes back", async () => {
  const { page, file, panel } = await withPicture();
  await panel.locator("[data-show-caption]").uncheck();
  await says(page, file, /\[\[pictures\]\]\nfile = "tank\.png"\ncaption = "The wave tank"/);
  assert.equal((await readFile(file, "utf8")).match(/The wave tank/g).length, 1);
  await panel.locator("[data-picture-caption]").fill("The long tank");
  await panel.locator("[data-picture-caption]").press("Tab");
  await panel.locator("[data-show-caption]").check();
  await says(page, file, /source = "tank\.png"\ncaption = "The long tank"/);
  await page.close();
});
