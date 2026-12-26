// decker Stage from end to end: a gradient, and the numbers of a list.
//
// The sample presentation has a theme, "Ocean", with an accent; its second slide has a text.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Saves the change just made, and gives the text of the file. */
async function saved(page, file) {
  await until(async () => (await page.locator("[data-status=saved]").innerText()) !== "Saved", "the change to arrive");
  await page.keyboard.press("Control+s");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "the presentation to be saved");
  // The slide drawn again has the panel say what is saved, which the next change starts from.
  await page.waitForTimeout(300);
  return readFile(file, "utf8");
}

test("a shape takes a gradient, and one color again", async () => {
  const { page, file } = await rig.open();
  await page.waitForSelector(".sheet[data-slide] img");
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator("[data-menu-command=insertRectangle]").click();
  const panel = page.locator("[data-element-panel]");
  const gradient = panel.locator('[data-field="gradient"]').first();
  await gradient.check();
  const toml = await saved(page, file);
  assert.match(toml, /fill = "accent to #ffffff at 90"/);
  assert.match(toml, /^format = 4\n/);
  await panel.locator('[data-field="angle"]').first().fill("45");
  await panel.locator('[data-field="angle"]').first().press("Enter");
  assert.match(await saved(page, file), /fill = "accent to #ffffff at 45"/);
  await until(() => gradient.isChecked(), "the gradient to stay");
  // One more color in the middle, then circles from a corner, and a first color that is seen through.
  await panel.locator("[data-add-stop]").click();
  assert.match(await saved(page, file), /fill = "accent to #[0-9a-f]{6} to #ffffff at 45"/);
  await panel.locator('[data-stop="1"] [data-field="at"]').fill("30");
  await panel.locator('[data-stop="1"] [data-field="at"]').press("Enter");
  assert.match(await saved(page, file), /fill = "accent to #[0-9a-f]{6} 30% to #ffffff at 45"/);
  await panel.locator('[data-field="way"]').selectOption("circle");
  await until(() => panel.locator('[data-field="centerX"]').isVisible(), "the center of the circles");
  await panel.locator('[data-field="centerX"]').fill("0");
  await panel.locator('[data-field="centerX"]').press("Enter");
  assert.match(await saved(page, file), /fill = "accent to #[0-9a-f]{6} 30% to #ffffff around 0 50"/);
  const clear = panel.locator('[data-field="transparency"]').first();
  await clear.fill("60");
  await clear.press("Enter");
  assert.match(await saved(page, file), /fill = "accent\/40 to #[0-9a-f]{6} 30% to #ffffff around 0 50"/);
  await clear.fill("0");
  await clear.press("Enter");
  assert.match(await saved(page, file), /fill = "accent to #[0-9a-f]{6} 30% to #ffffff around 0 50"/);
  await gradient.uncheck();
  assert.match(await saved(page, file), /fill = "accent"/);
  await page.close();
});

test("a list is numbered from the panel, from the number chosen, and Enter counts on", async () => {
  const { page, file } = await rig.open();
  await page.locator("[data-slide-item]").nth(1).click();
  const id = await page.locator("[data-slide-item]").nth(1).getAttribute("data-slide-item");
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
  await until(async () => (await page.locator("rect.frame[data-element]").count()) > 1, "the elements of the slide");
  const box = await page.locator("rect.frame[data-element]").nth(1).boundingBox();
  await page.mouse.dblclick(box.x + 60, box.y + 20);
  await page.locator("textarea[data-editing]").waitFor({ state: "attached" });
  await page.keyboard.press("Control+End");
  const panel = page.locator("[data-element-panel]");
  const numbers = panel.locator("label", { has: page.getByText("Numbers", { exact: true }) }).locator("select");
  await numbers.selectOption({ label: "a) b) c)" });
  assert.match(await saved(page, file), /numbers = "a\)"/);
  // The panel shows the paragraph of the caret, the second.
  assert.equal(await numbers.inputValue(), "a)");
  await panel.getByLabel("First number").fill("3");
  await panel.getByLabel("First number").press("Enter");
  assert.match(await saved(page, file), /numbers = "a\)"\nstart = 3\n/);
  await page.mouse.dblclick(box.x + 60, box.y + 20);
  await page.keyboard.press("Control+End");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Next");
  const toml = await saved(page, file);
  assert.equal(toml.match(/numbers = "a\)"/g).length, 2, "the next point is numbered too");
  assert.equal(toml.match(/start = 3/g).length, 1, "and counts on");
  await until(async () => (await panel.getByLabel("First number").inputValue()) === "", "the panel of the new point");
  await page.close();
});

test("a cell has a numbered list, and its row a height", async () => {
  const { page, file } = await rig.open();
  await page.waitForSelector(".sheet[data-slide] img");
  const frames = page.locator("rect.frame[data-element]");
  await until(async () => (await frames.count()) > 0, "the elements of the slide");
  const count = await frames.count();
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator("[data-menu-command=insertSlideTable]").click();
  await until(async () => (await frames.count()) > count, "the table");
  const box = await frames.last().boundingBox();
  await page.mouse.dblclick(box.x + 12, box.y + 12);
  await page.locator('[data-cell="0,0"]').waitFor();
  await page.keyboard.type("deep");
  await saved(page, file);
  const panel = page.locator("[data-element-panel]");
  await panel.locator("[data-cell-list=Numbers]").click();
  assert.match(await saved(page, file), /1\\?\. deep/);
  await page.locator("textarea[data-editing]").focus();
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await page.keyboard.type("wide");
  assert.match(await saved(page, file), /1\\?\. deep.+2\\?\. wide/);
  const height = panel.locator("[data-cell-height]");
  await height.fill("60");
  await height.press("Enter");
  const toml = await saved(page, file);
  assert.match(toml, /heights = \[[^\]]*0\.6[^\]]*\]/);
  assert.match(toml, /^format = 4\n/);
  await page.close();
});
