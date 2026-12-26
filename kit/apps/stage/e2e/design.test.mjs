// decker Stage from end to end: layouts and themes edited on the canvas, as slides are.
//
// The sample presentation has a theme, "Ocean" (with a footer and a bar along the top)
// and two layouts; its first slide uses "Title slide".

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The top-level elements shown on the canvas, back to front. */
const elements = (page) => page.locator("rect.frame[data-element]").evaluateAll((all) => all.map((one) => one.dataset.element));

/** Picks a command in a menu of the menu bar, named by its id. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

test("the theme's elements are moved on the canvas and its font set in its panel, then the slides come back", async () => {
  const { page, file } = await rig.open();
  await menu(page, "Slide", "editLayouts");
  // The layout of the slide shown comes first; the strip lists the layouts and themes.
  await page.locator('[data-design-item="Layout:Title slide"][aria-current="true"]').waitFor();
  assert.equal(await page.locator("[data-slide-item]").count(), 0);

  await page.locator('[data-design-item="Theme:Ocean"]').click();
  await page.waitForSelector('.sheet[data-design="Ocean"] img');
  await until(async () => (await elements(page)).length === 2, "the footer and the bar of the theme");
  // The footer is chosen by a click, and nudged ten points to the left.
  const footer = (await elements(page))[0];
  const box = await page.locator(`rect.frame[data-element="${footer}"]`).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await page.locator(`[data-element-panel="${footer}"]`).waitFor();
  await page.keyboard.press("Shift+ArrowLeft");
  const left = page.locator('[data-field="rect.x"]');
  await until(async () => Number(await left.inputValue()) === 590, "the footer to move");

  // With nothing chosen, the panel is the theme's: its font is set there.
  await page.keyboard.press("Escape");
  // The first: the placeholders of the theme have a font each, after its own.
  const font = page.locator('[data-design-panel="Ocean"] [data-field="style.font"]').first();
  // The fonts decker comes with are offered; those only for formulas are not.
  const offered = `datalist#${await font.getAttribute("list")} option`;
  await until(async () => (await page.locator(`${offered}[value="Fira Sans"]`).count()) === 1, "the fonts to be offered");
  assert.equal(await page.locator(`${offered}[value="Fira Math"]`).count(), 0);
  await font.fill("Fira Sans");
  await font.press("Enter");
  const saved = page.locator("[data-status=saved]");
  await until(async () => (await saved.innerText()) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await saved.innerText()) === "Saved", "the presentation to be saved");
  const toml = await readFile(file, "utf8");
  assert.match(toml, /\[themes\.style\]\nfont = "Fira Sans"/);
  assert.match(toml, /\[\[themes\.elements\]\]\ntype = "text"\nrect = \[590\.0, 500\.0, 330\.0, 30\.0\]/);

  // Again, and the slides are back, the first one shown.
  await menu(page, "Slide", "editLayouts");
  await until(async () => (await page.locator("[data-slide-item]").count()) === 3, "the slides in the strip");
  await page.waitForSelector(".sheet[data-slide] img");
  await page.close();
});

test("the layout edited is in view in a talk with many of them", async () => {
  const many = Array.from({ length: 14 }, (_, rank) => `[[layouts]]\nname = "Extra ${rank}"\ntheme = "Ocean"\n\n`).join("");
  const { page } = await rig.open(1, undefined, (toml) => toml.replace("[[layouts]]", `${many}[[layouts]]`));
  await menu(page, "Slide", "editLayouts");
  const item = page.locator('[data-design-item="Layout:Title slide"][aria-current="true"]');
  await item.waitFor();
  const inView = () => item.evaluate((one) => {
    const [own, list] = [one.getBoundingClientRect(), one.closest("ol").getBoundingClientRect()];
    return own.top >= list.top - 1 && own.bottom <= list.bottom + 1;
  });
  await until(inView, "the list to show the layout edited");
  await page.close();
});

test("the layouts are left with their button, or with Escape", async () => {
  const { page } = await rig.open();
  const back = async () => {
    await until(async () => (await page.locator("[data-slide-item]").count()) === 3, "the slides in the strip");
    await page.waitForSelector(".sheet[data-slide] img");
  };
  await menu(page, "Slide", "editLayouts");
  await page.locator("[data-design-leave]").click();
  await back();
  await until(() => page.evaluate(() => document.activeElement.closest("[data-pane=text]") !== null), "the slide to have the keyboard");
  // The first Escape chooses nothing, the second leaves.
  await menu(page, "Slide", "editLayouts");
  await page.locator('[data-design-item="Theme:Ocean"]').click();
  await until(async () => (await elements(page)).length === 2, "the elements of the theme");
  const box = await page.locator("rect.frame[data-element]").first().boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await page.locator("[data-element-panel]").waitFor();
  await page.keyboard.press("Escape");
  await page.locator("[data-element-panel]").waitFor({ state: "detached" });
  assert.equal(await page.locator("[data-design-leave]").count(), 1);
  await page.keyboard.press("Escape");
  await back();
  await page.close();
});

test("a layout is chosen by its picture: in the list, in the panel of a slide, for a new slide", async () => {
  const { page } = await rig.open();
  // In the panel: the keys go through the pictures, Escape closes and changes nothing.
  const field = page.locator("[data-slide-panel] [data-field=layout]");
  assert.equal(await field.innerText(), "Title slide");
  await field.press("Enter");
  const choices = page.locator("[data-layout-choices]");
  await until(async () => (await choices.locator("[data-layout-picture]").count()) === 2, "the pictures of the two layouts, and none of their theme");
  const named = () => page.evaluate(() => document.activeElement?.getAttribute("data-layout-choice"));
  assert.equal(await named(), "Title slide");
  await page.keyboard.press("Home");
  const second = await named();
  assert.equal(second, "Title and content");
  await page.keyboard.press("ArrowRight");
  assert.equal(await named(), "Title slide");
  // The first letter of a name goes to it.
  await page.keyboard.press("n");
  assert.equal(await named(), "", "no layout, called None");
  await page.keyboard.press("Escape");
  await choices.waitFor({ state: "detached" });
  assert.equal(await field.evaluate((one) => one === document.activeElement), true, "the keyboard is back on the field");
  assert.equal(await field.innerText(), "Title slide");
  await field.press("Enter");
  await choices.locator(`[data-layout-choice="${second}"]`).click();
  await until(async () => (await field.innerText()) === second, "the slide to take the layout");

  // In the menu of a slide.
  await page.locator("[data-slide-menu-button]").first().click();
  const menuOf = page.locator("[data-slide-menu]");
  await until(async () => (await menuOf.locator("[data-layout-picture]").count()) === 2, "the pictures in the menu");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Enter");
  await until(async () => (await page.locator("[data-slide-item]").count()) === 4, "the new slide");

  // Where layouts are edited: a change of the layout is in its picture.
  await menu(page, "Slide", "editLayouts");
  const picture = page.locator('[data-design-item="Layout:Title slide"] img');
  await picture.waitFor();
  const before = await picture.getAttribute("src");
  await page.locator('[data-design-item="Layout:Title slide"]').click();
  await page.waitForSelector('.sheet[data-design="Title slide"] img');
  await menu(page, "Insert", "insertRectangle");
  await until(async () => (await picture.getAttribute("src")) !== before, "the picture to follow the layout");
  await page.close();
});

test("the texts of a slide follow its layout, except one moved by hand, which can be put back", async () => {
  const places = ["title", "body1"].map((name) => `\n[[layouts.placeholders]]\nname = "${name}"\n`).join("");
  const { page } = await rig.open(1, undefined, (toml) => toml.replace('name = "Title and content"\ntheme = "Ocean"\n', `$&${places}`));
  // Two new slides of one layout; the title of the second is moved.
  const add = async (count) => {
    await menu(page, "Slide", "newSlide");
    await until(async () => (await page.locator("[data-slide-item]").count()) === count, "the new slide");
  };
  const field = page.locator("[data-slide-panel] [data-field=layout]");
  await field.press("Enter");
  await page.locator('[data-layout-choice="Title and content"]').click();
  await until(async () => (await field.innerText()) === "Title and content", "the layout to be taken");
  await add(4);
  await add(5);
  const title = page.locator("rect.frame[data-element]").first();
  const y = async () => Number(await title.getAttribute("y"));
  await until(async () => (await elements(page)).length === 2, "the places of the new slide");
  const start = await y();
  const reset = page.locator("[data-layout-reset]");
  assert.equal(await reset.count(), 0, "every text is at its place");
  const box = await title.boundingBox();
  await page.keyboard.press("Escape");
  await page.mouse.click(box.x + 2, box.y + 1);
  await page.locator("[data-element-panel]").waitFor();
  const top = page.locator('[data-element-panel] [data-field="rect.y"]');
  await top.fill("200");
  await top.press("Enter");
  await until(async () => (await y()) === 200, "the title to move");

  // The layout puts its title lower: that of the first new slide follows, the other stays.
  await menu(page, "Slide", "editLayouts");
  const place = page.locator('[data-design-panel="Title and content"] [data-placeholder="title"]');
  await place.locator("summary").click();
  await place.locator('[data-field="rect.y"]').fill("90");
  await place.locator('[data-field="rect.y"]').press("Enter");
  await until(async () => (await page.locator('[data-placeholder-outline="title"]').getAttribute("y")) === "90", "the place to move");
  const show = async (rank) => {
    const leave = page.locator("[data-design-leave]");
    if (await leave.count()) await leave.click();
    await page.locator("[data-slide-item]").nth(rank).click();
  };
  // The slide after the first is the last added: it is the one whose title was moved.
  await show(2);
  await until(async () => (await y()) === 200, "the title moved by hand to stay");
  await show(1);
  await until(async () => (await y()) === 90, "the title to follow its layout");
  // One undo takes back the layout and the slide; it shows the layout, where the change was made.
  await page.keyboard.press("Control+z");
  await page.locator("[data-design-leave]").waitFor();
  await show(1);
  await until(async () => (await y()) === start, "the title to come back");
  await page.keyboard.press("Control+Shift+z");
  await until(async () => (await y()) === 90, "the title to follow again");
  await show(2);
  await page.keyboard.press("Escape");
  await reset.click();
  await until(async () => (await y()) === 90, "the title to be put at its place");
  await reset.waitFor({ state: "detached" });
  await page.close();
});
