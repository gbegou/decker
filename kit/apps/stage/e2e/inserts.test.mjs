// decker Stage from end to end: the Insert menu (ready-made shapes, Typst elements,
// slides made for a purpose, the fields of the footer) and the Arrange menu (flip,
// lock, hide, the list of the slide's elements, the grid), and the page of keys.
//
// Every test opens a fresh copy of the sample presentation (crates/decker-typeset/
// tests/samples/talk); its slides use the layouts "Title slide" and "Title and content".

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { firstSheet } from "../../ui/e2e/page.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The ids of the slides, in the order of the sorter. */
const slides = (page) => page.locator("[data-slide-item]").evaluateAll((items) => items.map((item) => item.dataset.slideItem));

/** The top-level elements of the slide shown, back to front. */
const elements = (page) => page.locator("rect.frame[data-element]").evaluateAll((all) => all.map((one) => one.dataset.element));

/** Picks a command in a menu of the menu bar, named by its id. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** Saves with the keyboard and gives the text of presentation.toml once written. */
async function saved(page, file) {
  const status = page.locator("[data-status=saved]");
  await until(async () => (await status.innerText()) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await status.innerText()) === "Saved", "the presentation to be saved");
  return readFile(file, "utf8");
}

/** Shows the second slide through the sorter, and waits for its elements. */
async function showSecond(page) {
  const id = (await slides(page))[1];
  await page.locator(`[data-slide-item="${id}"]`).click();
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
  await until(async () => (await elements(page)).length > 0, "the elements of the slide");
}

/** The picture of the slide shown, as SVG text. */
const shownSlide = (page) => firstSheet(page.locator("main"));

/** How long a plot may take on a busy machine, in milliseconds. */
const SLOW = 90_000;

test("the Insert menu puts a star, a plot and the references on the slide, each typeset", async () => {
  const { page, file } = await rig.open();
  await showSecond(page);
  const before = (await elements(page)).length;
  await menu(page, "Insert", "insertStar");
  await until(async () => (await elements(page)).length === before + 1, "the star on the slide");
  await page.locator("[data-element-panel]").waitFor();
  const starred = await shownSlide(page);
  await menu(page, "Insert", "insertPlot");
  // The first plot is slow: its package is read, and its code is tried in a second process first.
  await until(async () => (await elements(page)).length === before + 2, "the plot on the slide", SLOW);
  await until(async () => (await shownSlide(page)) !== starred, "the picture of the plot", SLOW);
  // The plot's panel shows its Typst code in a box of code.
  const code = page.locator('textarea[data-field="source"]');
  await until(async () => (await code.inputValue()).includes("cetz-plot"), "the code of the plot");
  const pictured = await shownSlide(page);
  await menu(page, "Insert", "insertReferences");
  await until(async () => (await elements(page)).length === before + 3, "the references on the slide", SLOW);
  const toml = await saved(page, file);
  assert.match(toml, /shape = "Path"/);
  assert.match(toml, /cetz-plot:0\.1\.4/);
  assert.match(toml, /type = "references"/);
  // Nothing was refused by Typst: no problem of an error (the panel of problems opens by itself on one).
  // What Typst refuses comes with the picture of the slide.
  await until(async () => (await shownSlide(page)) !== pictured, "the slide with the references", SLOW);
  // On a slow machine the code of the plot may still be tried, which is a line there until it is done.
  await until(async () => (await page.locator("aside.right button.error").count()) === 0, "no problem of an error", SLOW);
});

test("an outline slide, a section, a date on the layout, and no second slide number", async () => {
  const { page, file } = await rig.open();
  await showSecond(page);
  const count = (await slides(page)).length;
  await menu(page, "Slide", "newOutlineSlide");
  await until(async () => (await slides(page)).length === count + 1, "the outline slide");
  await menu(page, "Slide", "newSectionSlide");
  await until(async () => (await slides(page)).length === count + 2, "the section slide");
  // Its title is selected: what is typed names the section too.
  await page.keyboard.type("Results");
  // The theme of the sample prints the number at the foot already: it is said, and nothing is put over it.
  await menu(page, "Insert", "insertSlideNumber");
  await page.getByText("The theme of this layout already has this field.").first().waitFor();
  await menu(page, "Insert", "insertDateField");
  const toml = await saved(page, file);
  assert.match(toml, /type = "outline"/);
  assert.match(toml, /section = "Results"/);
  assert.match(toml, /\{\{date\}\}/);
  assert.equal(toml.match(/\{\{slide\}\}/g).length, 1, "one number");
});

test("arranging: flip, lock against a drag, hide, the grid and the page of keys", async () => {
  const { page, file } = await rig.open();
  await showSecond(page);
  await menu(page, "Insert", "insertBlockArrow");
  const panel = page.locator("[data-element-panel]");
  await panel.waitFor();
  const arrow = await panel.getAttribute("data-element-panel");
  await menu(page, "Arrange", "flipHorizontal");
  // Lock it from the list of the slide's elements, then try to drag it: it stays.
  await page.locator(`[data-layer="${arrow}"] input[data-lock]`).check();
  const x = page.locator('input[data-field="rect.x"]');
  const at = await x.inputValue();
  const frame = await page.locator(`rect.frame[data-element="${arrow}"]`).boundingBox();
  await page.mouse.move(frame.x + frame.width / 2, frame.y + frame.height / 2);
  await page.mouse.down();
  await page.mouse.move(frame.x + frame.width / 2 + 80, frame.y + frame.height / 2 + 40, { steps: 6 });
  await page.mouse.up();
  await page.waitForTimeout(300);
  assert.equal(await x.inputValue(), at);
  // Hidden, it has no frame on the canvas any more; the list still shows it.
  await page.locator(`[data-layer="${arrow}"] input[data-hide]`).check();
  await until(async () => !(await elements(page)).includes(arrow), "the arrow hidden");
  await page.locator(`[data-layer="${arrow}"]`).waitFor();
  const toml = await saved(page, file);
  assert.match(toml, /locked = true/);
  assert.match(toml, /hidden = true/);
  // The grid shows on the canvas; F1 lists the keys.
  await menu(page, "View", "toggleGrid");
  await page.locator("g.grid[data-grid]").waitFor({ state: "attached" });
  await page.keyboard.press("F1");
  await page.getByRole("dialog", { name: "Keyboard shortcuts" }).waitFor();
});

test("what is typed right after Insert ▸ Table goes in its first cells", async () => {
  const { page, file } = await rig.open();
  await showSecond(page);
  await menu(page, "Insert", "insertSlideTable");
  await page.keyboard.type("Series");
  await page.keyboard.press("Tab");
  await page.keyboard.type("Flux");
  assert.match(await saved(page, file), /"Series",\s*"Flux"/);
  // The same with the button of a text box.
  await page.keyboard.press("Escape");
  await page.locator("[data-command=insertTextBox]").click();
  await page.keyboard.type("Straight away");
  assert.match(await saved(page, file), /"Straight away"/);
  await page.close();
});

test("what is typed right after a shape is drawn goes in it", async () => {
  const { page } = await rig.open();
  await page.waitForSelector(".sheet[data-slide] img");
  await menu(page, "Insert", "insertRectangle");
  await page.keyboard.type("Peak");
  await page.getByRole("button", { name: "Shape “Peak”", exact: true }).waitFor();
  await page.close();
});

test("what is typed right after a formula is put on the slide is the formula", async () => {
  const { page, file } = await rig.open();
  await showSecond(page);
  await menu(page, "Insert", "insertFormulaBox");
  await page.keyboard.type("a = b");
  await until(async () => (await page.getByLabel("Typst math").inputValue().catch(() => "")) === "a = b", "the formula");
  await page.keyboard.press("Enter");
  assert.match(await saved(page, file), /a = b/);
  await page.close();
});
