// What the pages show of a table being written in decker Write, and of what is under the mouse:
// the cells, the place of a caption, a number taken whole, a citation that is given up.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { TEXT, atEndOfMethod, caretAtRest, menu, save } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The boxes of the cells shown, row by row. */
const cellsOf = async (page) => {
  await page.locator("[data-cell]").first().waitFor();
  return page.locator("[data-cell]").evaluateAll((cells) => cells.map((cell) => ({ ...cell.getBoundingClientRect().toJSON(), words: cell.textContent.trim() })));
};

/** A click in the middle of a cell, or of anything with a box. */
const clickIn = (page, box) => page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);

test("a new table shows its cells, the header row is told apart, and a click goes in a cell", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await menu(page, "Insert", "insertTable");
  await until(async () => (await page.locator("[data-cell]").count()) === 9, "the nine cells");
  const cells = await cellsOf(page);
  assert.ok(cells.every((cell) => cell.width > 40 && cell.height > 14), "each has room to write in");
  for (const row of [0, 3, 6]) {
    const [first, second, third] = cells.slice(row, row + 3);
    assert.ok(Math.abs(first.right - second.left) < 1.5 && Math.abs(second.right - third.left) < 1.5, "side by side");
    assert.ok(Math.abs(first.top - second.top) < 1, "on one line");
  }
  // The caret is in the first cell; the other header cells say what they are.
  assert.deepEqual(cells.map((cell) => cell.words), ["", "Header", "Header", "", "", "", "", "", ""]);
  const caret = await caretAtRest(page);
  assert.ok(caret.x >= cells[0].left && caret.x <= cells[0].right && caret.y >= cells[0].top && caret.y < cells[0].bottom, "the caret is in it");

  // Tab fills them in order, and a click in one goes on there.
  for (const words of ["Load", "Deflection", "Model"]) {
    await page.keyboard.type(words);
    await page.keyboard.press("Tab");
  }
  await page.keyboard.type("0.5");
  await caretAtRest(page);
  await clickIn(page, (await cellsOf(page))[8]);
  await page.keyboard.type("last");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /\| *Load *\| *Deflection *\| *Model *\|/);
  assert.match(text, /\| *0\.5 *\|/);
  assert.match(text, /\| *\| *\| *last *\|/);

  // Away from it, a table with words in it is as it prints.
  await page.keyboard.press("Control+Home");
  await until(async () => (await page.locator("[data-cell]").count()) === 0, "no edges");
  await page.close();
});

test("the caption of a table has a place to click on, and the arrows go there too", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await menu(page, "Insert", "insertTable");
  await page.keyboard.type("Load");
  const place = page.locator("[data-caption-place]");
  await place.waitFor();
  const [box, cells] = [await place.boundingBox(), await cellsOf(page)];
  assert.ok(box.y + box.height <= cells[0].top + 2, "above the table");
  await clickIn(page, box);
  // The caret is there: the words say so, and there is nothing more to click on.
  await until(async () => (await place.count()) === 0, "the place to be taken");
  await page.getByText("Caption", { exact: true }).waitFor();
  // Its panel stays, with what is not of one cell: the label.
  const panel = page.getByRole("region", { name: "Properties" });
  if ((await panel.count()) === 0) await menu(page, "View", "properties");
  await panel.getByLabel("Header rows").waitFor();
  assert.equal(await panel.getByLabel("Column alignment").count(), 0);
  assert.equal(await panel.getByLabel("Label", { exact: true }).count(), 1);
  if ((await page.locator("textarea.field:focus").count()) === 0) await page.keyboard.press("Escape");
  await page.keyboard.type("Loads");
  // Down in the table and up again.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("End");
  await page.keyboard.type(" tried.");
  await save(page);
  assert.match(await readFile(file, "utf8"), /^: Loads tried\./m);
  await page.close();
});

test("a double click takes a number whole, and a triple click the paragraph", async () => {
  const { page, file } = await rig.open("# Title\n\nx 0.8 y\n\nx 0,75 y\n\nx 1e-3 y\n\nx 12 % y\n");
  await page.keyboard.press("Control+Home");
  let left = null;
  for (let line = 0; line < 4; line++) {
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Home");
    // Two letters on: the first digit.
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("ArrowRight");
    const at = await caretAtRest(page);
    left ??= at.x;
    await page.mouse.dblclick(at.x + 3, at.y + at.height / 2);
    await page.locator(".selected").first().waitFor();
    await page.keyboard.type("N");
  }
  await save(page);
  assert.equal(await readFile(file, "utf8"), "# Title\n\nx N y\n\nx N y\n\nx N y\n\nx N y\n");
  const at = await caretAtRest(page);
  await page.mouse.click(at.x - 2, at.y + at.height / 2, { clickCount: 3 });
  await page.locator(".selected").first().waitFor();
  await page.keyboard.type("All of it.");
  await save(page);
  assert.equal(await readFile(file, "utf8"), "# Title\n\nx N y\n\nx N y\n\nx N y\n\nAll of it.\n");
  await page.close();
});

test("a citation asked for in the menu and given up leaves nothing in the text", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.type(" one");
  await menu(page, "Insert", "insertCitation");
  await caretAtRest(page);
  await page.keyboard.press("Escape");
  await page.keyboard.type(" two");
  // Typed by the person, the sign stays.
  await page.keyboard.type(" @");
  await page.keyboard.press("Escape");
  await page.keyboard.type(" three");
  await save(page);
  assert.match(await readFile(file, "utf8"), /^## Method one two \\?@ three$/m);
  await page.close();
});

test("the place of the caption is not over the heading right above the table", async () => {
  const { page } = await rig.open("# The rate grows linearly with the thickness\n\n|  |  |  |\n|---|---|---|\n|  |  |  |\n");
  const cells = await cellsOf(page);
  await clickIn(page, cells[0]);
  const place = page.locator("[data-caption-place]");
  await place.waitFor();
  const [caption, first, last] = [await place.boundingBox(), cells[0], cells[2]];
  const under = caption.y >= first.top - 1 && (caption.x >= last.right || caption.y >= cells.at(-1).bottom);
  assert.ok(under, `beside the table or under it: ${JSON.stringify([caption, first, last])}`);
  await place.click();
  await page.keyboard.type("Rates");
  await page.getByText("Not saved").waitFor();
  await page.close();
});
