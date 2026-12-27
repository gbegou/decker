// decker Stage from end to end: what is painted with the colors of the theme follows them.
//
// The sample presentation has a theme, "Ocean", with an accent and no palette; its first slide uses
// "Title slide".

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Picks a command in a menu of the menu bar, named by its id. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** The color a swatch of the theme shows, by its role. */
const swatch = (page, role) => page.locator(`[data-role="${role}"]`).first().evaluate((one) => getComputedStyle(one).backgroundColor);

/** Saves the change just made, and gives the text of the file. */
async function saved(page, file) {
  await until(async () => (await page.locator("[data-status=saved]").innerText()) !== "Saved", "the change to arrive");
  await page.keyboard.press("Control+s");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "the presentation to be saved");
  return readFile(file, "utf8");
}

test("a new shape has the accent of the theme, and another color of it is one click away", async () => {
  const { page, file } = await rig.open();
  await page.waitForSelector(".sheet[data-slide] img");
  await menu(page, "Insert", "insertRectangle");
  const accent = page.locator('[data-element-panel] [data-role="accent"][aria-pressed="true"]').first();
  await accent.waitFor();
  assert.equal(await swatch(page, "accent"), "rgb(11, 110, 153)");
  assert.equal(await page.locator('[data-role="color1"]').count(), 0, "the theme has no palette: none is offered");
  assert.match(await saved(page, file), /fill = "accent"/);

  // The theme gets another accent and a color more.
  await menu(page, "Slide", "editLayouts");
  await page.locator('[data-design-item="Theme:Ocean"]').click();
  const panel = page.locator('[data-design-panel="Ocean"]');
  // Two fields at once, before the first is answered: the second must not undo the first.
  const accentField = panel.locator(".color", { has: page.locator('[data-field="style.accent"]') }).locator("input[type=color]");
  await accentField.evaluate((field) => {
    const change = (input, value) => {
      input.value = value;
      // As the browser does: first that something was typed, then that the field was left.
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.dispatchEvent(new Event("change", { bubbles: true }));
    };
    change(field, "#aa3355");
    change(field.closest("[data-design-panel]").querySelector('[data-field="style.size"]'), "23");
  });
  await panel.locator("[data-add-color]").click();
  await panel.locator('[data-field="style.palette"] input[type=color]').fill("#33aa55");
  await until(async () => (await panel.locator('[data-field="style.palette"] input[type=color]').inputValue()) === "#33aa55", "the color of the palette");
  assert.equal(await panel.locator('[data-field="style.palette"] [data-role]').count(), 0, "a color of the theme is not another of it");
  // A background starts as white paper, not as a gray that covers every slide.
  const ground = panel.locator('[data-field="background"]');
  await ground.uncheck();
  const well = panel.getByRole("group", { name: "Custom background" });
  await until(async () => (await well.count()) === 0, "no background");
  await ground.check();
  await well.waitFor();
  assert.equal(await well.locator("input").inputValue(), "#ffffff");
  await page.locator("[data-design-leave]").click();
  await until(async () => (await page.locator("[data-slide-item]").count()) === 3, "the slides in the strip");
  await page.waitForSelector(".sheet[data-slide] img");

  // The shape followed: it still has the accent, whose color is another.
  const shape = page.locator("rect.frame[data-element]").last();
  const box = await shape.boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await accent.waitFor();
  await until(async () => (await swatch(page, "accent")) === "rgb(170, 51, 85)", "the new accent");
  await page.locator('[data-element-panel] [data-role="color1"]').first().click();
  await page.locator('[data-element-panel] [data-role="color1"][aria-pressed="true"]').first().waitFor();
  const toml = await saved(page, file);
  assert.match(toml, /accent = "#aa3355"/);
  assert.match(toml, /^format = 3\n/);
  assert.match(toml, /size = 23/);
  assert.match(toml, /palette = \["#33aa55"\]/);
  assert.match(toml, /fill = "color1"/);
  await page.close();
});

test("a figure on a dark slide has a white plate, which one click removes", async () => {
  const { page, file } = await rig.open();
  await page.waitForSelector(".sheet[data-slide] img");
  // The third slide of the sample, whose second element is a picture.
  await page.locator("[data-slide-item]").nth(2).click();
  const frames = page.locator("rect.frame[data-element]");
  await until(async () => (await frames.count()) === 7, "the elements of the slide");
  const box = await frames.nth(1).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 3);
  const plate = page.locator("[data-element-panel] [data-plate]");
  await plate.waitFor();
  assert.equal(await plate.isChecked(), false, "the slide is light");
  await plate.check();
  assert.match(await saved(page, file), /plate = true/);
  await plate.uncheck();
  assert.doesNotMatch(await saved(page, file), /plate/, "as usual again");
  await page.close();
});
