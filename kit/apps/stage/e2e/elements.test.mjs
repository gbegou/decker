// decker Stage from end to end: what is done to an element of a slide, whatever its kind
// (the menu of the right button), and to a table's cells and a picture's edges; the sections
// in the strip of slides. The third slide of the sample presentation has a title, a picture,
// a table, an ellipse, an arrow, Typst markup and a group.

import assert from "node:assert/strict";
import { mkdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Where screenshots go, when asked for (`DECKER_SHOTS=/some/folder`). */
const shots = process.env.DECKER_SHOTS;

/** A picture of the window, when asked for. */
async function shoot(page, name) {
  if (!shots) return;
  await mkdir(shots, { recursive: true });
  await page.screenshot({ path: join(shots, `${name}.png`) });
}

/** The ids of the slides, in the order of the strip. */
const slides = (page) => page.locator("[data-slide-item]").evaluateAll((items) => items.map((item) => item.dataset.slideItem));

/** The top-level elements of the slide shown, back to front. */
const elements = (page) => page.locator("rect.frame[data-element]").evaluateAll((all) => all.map((one) => one.dataset.element));

/** The elements chosen on the canvas. */
const chosen = (page) => page.locator("rect.frame.chosen").evaluateAll((all) => all.map((one) => one.dataset.element));

/** Shows the third slide, and gives its elements. */
async function showThird(page) {
  const id = (await slides(page))[2];
  await page.locator(`[data-slide-item="${id}"]`).click();
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
  await until(async () => (await elements(page)).length === 7, "the elements of the slide");
  return elements(page);
}

/** Where an element is on the screen. */
const boxOf = (page, element) => page.locator(`rect.frame[data-element="${element}"]`).boundingBox();

/** Saves, and gives the text of the presentation once it is written. */
async function saved(page, file) {
  await page.keyboard.press("Control+s");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "the presentation to be saved");
  return readFile(file, "utf8");
}

test("the right button opens the menu of what is under it, or of the slide", async () => {
  const { page } = await rig.open();
  const all = await showThird(page);
  const box = await boxOf(page, all[3]);
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { button: "right" });
  await page.locator('[role=menu] [data-line="duplicate"]').waitFor();
  assert.deepEqual(await chosen(page), [all[3]], "the element under the mouse is chosen");
  await shoot(page, "element-menu");
  await page.locator('[data-line="duplicate"]').click();
  await until(async () => (await elements(page)).length === 8, "the copy");

  // The menu key opens it for what is selected; Escape closes it.
  await page.keyboard.press("Shift+F10");
  await page.locator('[data-line="deleteSelection"]').waitFor();
  await page.keyboard.press("Escape");
  await until(async () => (await page.locator("[role=menu]").count()) === 0, "the menu closed");
  await page.keyboard.press("Shift+F10");
  await page.locator('[data-line="deleteSelection"]').click();
  await until(async () => (await elements(page)).length === 7, "the copy deleted");

  // On the empty slide: its own menu, and nothing chosen.
  const sheet = await page.locator(".sheet").boundingBox();
  await page.mouse.click(sheet.x + 4, sheet.y + sheet.height - 4, { button: "right" });
  await page.locator('[data-line="insertTextBox"]').waitFor();
  assert.deepEqual(await chosen(page), []);
  await page.close();
});

test("cells of a table are colored, widened, merged and split", async () => {
  const { page, file } = await rig.open();
  const all = await showThird(page);
  const box = await boxOf(page, all[2]);
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await page.locator('[data-cell=""]').waitFor();
  await page.mouse.dblclick(box.x + 12, box.y + 12);
  await page.locator('[data-cell="0,0"]').waitFor();

  await page.locator("[data-cell-filled]").click();
  await page.locator("[data-cell-color] input").fill("#ffd966");
  await page.locator("[data-cell-width]").fill("60");
  await page.locator("[data-cell-width]").press("Enter");
  await page.locator('[data-cell-join="mergeRight"]').click();
  const split = page.locator('[data-cell-join="splitCell"]:enabled');
  await split.waitFor();
  assert.equal(await page.locator('[data-cell="0,0"]').count(), 1, "the caret stays in the cell");
  await shoot(page, "table-cell");
  const toml = await saved(page, file);
  assert.match(toml, /ffd966/i);
  assert.match(toml, /0\.6\b/);
  assert.match(toml, /merges/);
  await split.click();
  await page.locator('[data-cell-join="splitCell"]:disabled').waitFor();

  // The menu of the right button in a cell has the rows and columns.
  const rows = await page.locator("[data-element-panel] .table span").first().innerText();
  await page.mouse.click(box.x + 12, box.y + 12, { button: "right" });
  await page.locator('[data-line="rowBelow"]').click();
  await until(async () => (await page.locator("[data-element-panel] .table span").first().innerText()) !== rows, "a row more");
  await page.close();
});

test("a picture is cut to an ellipse and cropped where it stands", async () => {
  const { page, file } = await rig.open();
  const all = await showThird(page);
  const before = await boxOf(page, all[1]);
  await page.mouse.click(before.x + before.width / 2, before.y + before.height / 3);
  await page.locator("[data-cut-shape]").selectOption("Ellipse");
  const left = page.locator('[data-cut="left"]');
  await left.fill("25");
  await left.press("Enter");
  await until(async () => (await boxOf(page, all[1])).width < before.width * 0.9, "the picture cropped");
  const cropped = await boxOf(page, all[1]);
  assert.ok(Math.abs(cropped.x + cropped.width - before.x - before.width) < 1, "its right edge stays");
  await shoot(page, "picture-cut");
  const toml = await saved(page, file);
  assert.match(toml, /ellipse/i);
  assert.match(toml, /crop/);
  await page.locator("[data-cut-none]").click();
  await until(async () => (await boxOf(page, all[1])).width > before.width * 1.1, "the whole picture, a part of which the sample cuts off");
  // One step undoes the crop whole: what is cut and the box.
  await page.keyboard.press("Control+z");
  await until(async () => (await boxOf(page, all[1])).width < before.width * 0.9, "the crop back");
  await page.close();
});

test("sections have their name in the strip, are folded and chosen whole", async () => {
  const { page } = await rig.open();
  // The second slide starts "Tides", the third "Waves"; the first is in no section.
  assert.deepEqual(await page.locator("[data-section]").evaluateAll((all) => all.map((one) => one.dataset.section)), ["Tides", "Waves"]);
  const title = page.locator('[data-slide-item] >> nth=0');
  await title.click();
  await page.locator('[data-section="Tides"] [data-section-fold]').click();
  await until(async () => (await slides(page)).length === 2, "the section folded");
  await shoot(page, "sections");
  await page.locator('[data-section="Tides"] [data-section-fold]').click();
  await until(async () => (await slides(page)).length === 3, "the section open");

  // A double click on the name renames it.
  await page.locator('[data-section="Tides"] [data-section-choose]').dblclick();
  await page.locator("[data-section-name]").fill("Tides and the moon");
  await page.locator("[data-section-name]").press("Enter");
  await page.locator('[data-section="Tides and the moon"]').waitFor();

  // A slide added in the section: both are chosen by its name.
  const ids = await slides(page);
  await page.locator(`[data-slide-item="${ids[1]}"]`).click();
  await page.keyboard.press("Control+Shift+n");
  await until(async () => (await slides(page)).length === 4, "a slide more");
  await page.locator('[data-section="Tides and the moon"] [data-section-choose]').click();
  await until(async () => (await page.locator("li.chosen").count()) === 2, "both slides of the section chosen");
  await page.close();
});

/** Runs a command from a menu of the menu bar. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** A point of the slide (960 points wide) on the screen. */
async function onScreen(page, x, y) {
  const sheet = await page.locator(".sheet").boundingBox();
  return { x: sheet.x + (x * sheet.width) / 960, y: sheet.y + (y * sheet.width) / 960 };
}

test("a line is drawn by hand, and a curve point by point, whose points are then edited", async () => {
  const { page, file } = await rig.open();
  await showThird(page);
  await menu(page, "Insert", "insertFreehand");
  await page.locator('[data-path-tool="freehand"]').waitFor();
  const from = await onScreen(page, 80, 440);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  for (let step = 1; step <= 30; step += 1) {
    const to = await onScreen(page, 80 + step * 10, 440 + 30 * Math.sin(step / 4));
    await page.mouse.move(to.x, to.y);
  }
  await page.mouse.up();
  await until(async () => (await elements(page)).length === 8, "the line on the slide");
  assert.equal(await page.locator("[data-path-tool]").count(), 0, "the tool is put down");

  await menu(page, "Insert", "insertPath");
  await page.locator('[data-path-tool="points"]').waitFor();
  const places = [[600, 440], [700, 400], [800, 440]];
  for (const place of places) {
    const { x, y } = await onScreen(page, ...place);
    await page.mouse.click(x, y);
  }
  await until(async () => (await page.locator("[data-path-node]").count()) === 3, "three points put");
  await shoot(page, "path-points");
  await page.keyboard.press("Enter");
  await until(async () => (await elements(page)).length === 9, "the curve on the slide");
  await until(async () => (await chosen(page)).length === 1, "the curve selected");
  const [curve] = await chosen(page);

  // Its middle point made a curve, dragged up, and a point added with a double click.
  await menu(page, "Arrange", "editPoints");
  await page.locator('[data-path-tool="edit"]').waitFor();
  const middle = await onScreen(page, 700, 400);
  await page.mouse.dblclick(middle.x, middle.y);
  await until(async () => (await page.locator("[data-path-handle]").count()) === 2, "the handles of the point");
  const above = await onScreen(page, 700, 340);
  const before = await boxOf(page, curve);
  await page.mouse.move(middle.x, middle.y);
  await page.mouse.down();
  await page.mouse.move(above.x, above.y, { steps: 5 });
  await page.mouse.up();
  await until(async () => (await boxOf(page, curve)).height > before.height * 2, "the box around the new curve");
  await shoot(page, "path-edit");

  // Tab goes to the next point, Delete takes it away; one undo brings it back.
  await page.keyboard.press("Tab");
  await page.keyboard.press("Delete");
  await until(async () => (await page.locator("[data-path-node]").count()) === 2, "a point less");
  await page.keyboard.press("Control+z");
  await until(async () => (await page.locator("[data-path-node]").count()) === 3, "the point back");
  await page.keyboard.press("Escape");
  await until(async () => (await page.locator("[data-path-tool]").count()) === 0, "the tool put down");
  const toml = await saved(page, file);
  assert.equal(toml.match(/shape = "Path"/g)?.length, 2);
  await page.close();
});

test("Escape closes a menu opened with the mouse, and what is selected on the slide stays", async () => {
  const { page } = await rig.open();
  await page.locator("rect.frame[data-element]").first().click({ force: true });
  await page.locator("[data-element-panel]").waitFor();
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator("[data-menu-command=insertPlot]").waitFor();
  // As when the keyboard is still in the slide: some systems do not give it to a button clicked.
  await page.locator("[data-pane=text] [tabindex]").first().focus();
  await page.keyboard.press("Escape");
  await until(async () => (await page.locator("[data-menu-command=insertPlot]").count()) === 0, "the menu to close");
  assert.equal(await page.locator("[data-element-panel]").count(), 1);
  await page.close();
});

test("Ctrl+Y redoes what was undone, and repeats when there is nothing to redo", async () => {
  const { page } = await rig.open();
  await showThird(page);
  const count = async (wanted, what) => until(async () => (await elements(page)).length === wanted, what);
  await page.locator("[data-canvas]").focus();
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator('[data-menu-command="insertRectangle"]').click();
  await count(8, "the rectangle");
  await page.keyboard.press("Delete");
  await count(7, "the rectangle to go");
  await page.keyboard.press("Control+z");
  await count(8, "the rectangle back");
  await page.keyboard.press("Control+y");
  await count(7, "the deletion done again");
  await page.keyboard.press("Control+y");
  await count(8, "another rectangle");
  await page.close();
});
