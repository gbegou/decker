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

/** Saves, and gives the text of the file. */
async function saved(page, file) {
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
  await panel.locator(".color", { has: page.locator('[data-field="style.accent"]') }).locator("input[type=color]").fill("#aa3355");
  // The whole theme is sent at each change: the next one waits for the answer to this one.
  await page.locator('[data-design-item="Theme:Ocean"] [style*="170, 51, 85"], [data-design-item="Theme:Ocean"] [style*="aa3355"]').first().waitFor();
  await panel.locator("[data-add-color]").click();
  await panel.locator('[data-field="style.palette"] input[type=color]').fill("#33aa55");
  await until(async () => (await panel.locator('[data-field="style.palette"] input[type=color]').inputValue()) === "#33aa55", "the color of the palette");
  assert.equal(await panel.locator('[data-field="style.palette"] [data-role]').count(), 0, "a color of the theme is not another of it");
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
  assert.match(toml, /palette = \["#33aa55"\]/);
  assert.match(toml, /fill = "color1"/);
  await page.close();
});
