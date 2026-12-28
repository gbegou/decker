// The size of the slides, in the panel of decker Stage: chosen by name or typed, what is on the
// slides goes along, and one step of undo takes it back.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Saves until the file says something, and gives its text. */
const saved = (page, file, pattern) =>
  until(async () => {
    await page.keyboard.press("Control+s");
    const text = await readFile(file, "utf8");
    return pattern.test(text) && text;
  }, `${pattern} in the file`);

/** The first rectangle the file gives an element of a slide. */
const firstRect = (text) => /\[\[slides\.elements\]\][^[]*rect = \[([^\]]*)\]/.exec(text)[1].split(",").map(Number);

test("a size chosen by name scales what is on the slides, and one undo takes it back", async () => {
  const { page, file } = await rig.open();
  const [x, , width] = firstRect(await readFile(file, "utf8"));
  const sizes = page.getByRole("combobox", { name: "Slide size" });
  await sizes.selectOption({ label: "Standard (4:3)" });
  const narrow = await saved(page, file, /width = 720/);
  const [toX, , toWidth] = firstRect(narrow);
  assert.ok(Math.abs(toX - x * 0.75) < 0.1 && Math.abs(toWidth - width * 0.75) < 0.1, `${toX}, ${toWidth}`);
  const image = await page.locator("main .sheet img").first().boundingBox();
  assert.ok(Math.abs(image.width / image.height - 4 / 3) < 0.02, "the slide shown is 4:3");
  await page.locator('[data-command="undo"]').first().click();
  await until(async () => (await sizes.inputValue()) === "wide", "the size of before");
  assert.deepEqual(firstRect(await saved(page, file, /\[\[slides\]\]/)).map(Math.round), firstRect(await readFile(file, "utf8")).map(Math.round));
  await page.close();
});

test("a width and a height typed are sent together, and a size no slide can have is refused", async () => {
  const { page, file } = await rig.open();
  const size = page.locator("[data-slide-size]");
  await size.getByLabel("Width").fill("1920");
  await page.keyboard.press("Tab");
  await page.keyboard.type("1200");
  await page.locator("[data-resize-slides]").click();
  const [x] = firstRect(await saved(page, file, /width = 1920[^[]*height = 1200|height = 1200[^[]*width = 1920/));
  // Twice as large: not once for the width, and again for the height.
  assert.ok(x > 80, `${x}`);
  await until(async () => (await size.getAttribute("data-slide-size")) === "custom", "a size without a name");
  await size.getByLabel("Width").fill("5");
  await page.keyboard.press("Enter");
  await page.getByText("A slide is 24 to 14,400 points wide, and as high.").waitFor();
  assert.match(await readFile(file, "utf8"), /1920/);
  await page.close();
});
