// The caption and the credit of a picture in decker Stage: kept with the picture, and shown under
// it, in the corner of the slide or at its foot.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { firstSheet, lateMessages } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Opens the sample with the picture of its third slide selected. */
async function withPicture(prepare) {
  const opened = await rig.open(1, prepare);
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
  // The panel has it a moment after the file: what is typed before would be replaced by it.
  await until(async () => (await panel.locator("[data-picture-caption]").inputValue()) === "The wave tank", "the caption");
  await panel.locator("[data-picture-caption]").fill("The long tank");
  await panel.locator("[data-picture-caption]").press("Tab");
  await panel.locator("[data-show-caption]").check();
  await says(page, file, /source = "tank\.png"\ncaption = "The long tank"/);
  await page.close();
});

test("what is typed in a field of a picture stays while the answer to the change before arrives", async () => {
  const { page, file, panel } = await withPicture((made) => lateMessages(made, '"type":"SlidesModel"'));
  const kept = async (name, words, box) => {
    // A change of a moment before, whose answer comes late, and comes while the field is typed in.
    if (name === "caption") await panel.locator("[data-show-caption]").uncheck();
    else {
      await panel.locator(`[data-picture-field=${name}]`).fill("Someone");
      await panel.locator(`[data-picture-field=${name}]`).press("Tab");
    }
    const field = panel.locator(name === "caption" ? "[data-picture-caption]" : `[data-picture-field=${name}]`);
    await field.fill(words);
    await page.waitForTimeout(700);
    assert.equal(await field.inputValue(), words, `${name}: what was typed is still there`);
    await field.press("Tab");
    if (box) await panel.locator(box).check();
  };
  await kept("caption", "The long tank", "[data-show-caption]");
  await kept("author", "Ana Le Gall", "[data-show-credit]");
  await kept("license", "CC BY 4.0");
  await kept("link", "https://example.org/tank");
  await says(page, file, /source = "tank\.png"\ncaption = "The long tank"\n(\w+ = .*\n)*credit = "under"/);
  await says(page, file, /caption = "The long tank"\ncredit = "Ana Le Gall"\nlicense = "CC BY 4\.0"\nlink = "https:\/\/example\.org\/tank"/);
  await page.close();
});

test("what is typed in a field just come to replaces the words that arrive before the first key", async () => {
  const { page, file, panel } = await withPicture((made) => lateMessages(made, '"type":"SlidesModel"'));
  await panel.locator("[data-show-caption]").uncheck();
  const field = panel.locator("[data-picture-caption]");
  await field.focus();
  await until(async () => (await field.inputValue()) === "The wave tank", "the words of the slide in the field");
  await page.keyboard.type("The long tank");
  await field.press("Tab");
  await says(page, file, /\[\[pictures\]\]\nfile = "tank\.png"\ncaption = "The long tank"/);
  await page.close();
});

test("a caption is saved while the keyboard is still in its field", async () => {
  const { page, file, panel } = await withPicture();
  const field = panel.locator("[data-picture-caption]");
  await field.fill("The long tank");
  await page.keyboard.press("Control+s");
  await until(async () => /caption = "The long tank"/.test(await readFile(file, "utf8")), "the caption in the file");
  assert.equal(await field.inputValue(), "The long tank");
  await page.close();
});

test("a slide of all the credits is added, and says what to do while there is none", async () => {
  const { page, file, panel } = await withPicture();
  await page.getByRole("menuitem", { name: "Slide", exact: true }).click();
  await page.getByRole("menuitem", { name: "New credits slide" }).click();
  await page.getByText("The credits of the pictures are listed here.").waitFor();
  await says(page, file, /type = "credits"/);
  await page.locator("[data-slide-item]").nth(2).click();
  const frames = page.locator("rect.frame[data-element]");
  await until(async () => (await frames.count()) === 7, "the elements of the slide");
  const box = await frames.nth(1).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 3);
  await panel.locator("[data-picture-field=author]").fill("Ana Le Gall");
  await panel.locator("[data-picture-field=author]").press("Tab");
  await says(page, file, /credit = "Ana Le Gall"/);
  await page.locator("[data-slide-item]").nth(3).click();
  await until(async () => (await page.getByText("The credits of the pictures are listed here.").count()) === 0, "the list");
  assert.equal(await page.locator("aside.right button.error").count(), 0);
  await page.close();
});
