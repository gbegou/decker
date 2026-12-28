// A drawing of a document in decker Write: made, drawn on the canvas, shown on the page.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { TEXT, atEndOfMethod, atEndOfSecondParagraph, menu, save } from "./steps.mjs";
import { cell, shown } from "../../ui/e2e/chart.mjs";
import { firstSheet } from "../../ui/e2e/page.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The elements of the drawing being edited, back to front. */
const drawn = (page) => page.locator("[data-testid=drawing] rect.frame[data-element]").evaluateAll((all) => all.map((one) => one.dataset.element));

/** The text of the SVG picture of the first page of the document. */
const firstPage = firstSheet;

/**
 * The middle of an element of the drawing, in the page, once it has stopped moving. A
 * drawing that has just opened is first laid out at a guessed size, and the area that
 * holds it reports its real size a moment later: a place taken before that is no longer
 * the element's when the mouse comes there. So the box is read again at each frame until
 * three reads in a row agree.
 */
async function middleOfDrawn(page, element) {
  const frame = page.locator(`[data-testid=drawing] rect.frame[data-element="${element}"]`);
  return frame.evaluate(
    (one) =>
      new Promise((resolve) => {
        const read = () => {
          const { x, y, width, height } = one.getBoundingClientRect();
          return `${x},${y},${width},${height}`;
        };
        let last = "";
        let same = 0;
        const look = () => {
          const now = read();
          same = now === last ? same + 1 : 0;
          last = now;
          if (same < 3) return requestAnimationFrame(look);
          const [x, y, width, height] = now.split(",").map(Number);
          resolve({ x: x + width / 2, y: y + height / 2 });
        };
        look();
      }),
  );
}

test("a drawing is inserted, drawn on the canvas, shown on the page, saved, and edited again with undo", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  const drawingFile = join(folder, "figures", "drawing-1.drawing", "presentation.toml");
  const before = await firstPage(page);
  await atEndOfMethod(page);
  await menu(page, "Insert", "insertDrawing");
  const drawing = page.locator("[data-testid=drawing]");
  await drawing.locator(".sheet img").waitFor();

  // A rectangle, then a text box typed in on the canvas, as in decker Stage.
  await drawing.locator("[data-command=insertRectangle]").click();
  await until(async () => (await drawn(page)).length === 1, "the rectangle");
  // Its fill is the accent color, and the field shows the blue that is on the page.
  await page.locator("[data-role=accent][aria-pressed=true]").first().waitFor();
  assert.notEqual(await page.locator("[data-element-panel] input[type=color]").first().inputValue(), "#000000");
  await drawing.locator("[data-command=insertTextBox]").click();
  await page.locator("[data-editing]").waitFor();
  await page.keyboard.type("Pump");
  await page.keyboard.press("Escape");
  await until(async () => (await drawn(page)).length === 2, "the text box");

  // Done: the drawing is saved and the page shows it.
  await drawing.locator("[data-command=closeDrawing]").click();
  await drawing.waitFor({ state: "detached" });
  await until(async () => (await firstPage(page)) !== before && (await firstPage(page)).includes("<image"), "the drawing on the page");
  await until(async () => /text = "Pump"/.test(await readFile(drawingFile, "utf8")), "the drawing to be saved");
  const toml = await readFile(drawingFile, "utf8");
  assert.match(toml, /type = "shape"/);
  assert.match(toml, /text = "Pump"/);
  await save(page);
  assert.match(await readFile(file, "utf8"), /!\[\]\(figures\/drawing-1\.drawing\)/);

  // Opened again from the figure still selected: the rectangle is moved, the move
  // undone and done again with the drawing's own undo.
  await menu(page, "Insert", "editDrawing");
  await drawing.locator(".sheet img").waitFor();
  await until(async () => (await drawn(page)).length === 2, "the elements of the drawing");
  const rectangle = (await drawn(page))[0];
  const middle = await middleOfDrawn(page, rectangle);
  await page.mouse.click(middle.x, middle.y);
  const left = page.locator('[data-field="rect.x"]');
  assert.equal(await page.getByText("Builds", { exact: true }).count(), 0, "a drawing of a document is never presented");
  await left.waitFor();
  const start = Number(await left.inputValue());
  await page.mouse.move(middle.x, middle.y);
  await page.mouse.down();
  await page.mouse.move(middle.x - 60, middle.y + 20, { steps: 8 });
  await page.mouse.up();
  await until(async () => Number(await left.inputValue()) < start - 10, "the rectangle to move left");
  const moved = Number(await left.inputValue());
  await page.keyboard.press("Control+z");
  await until(async () => Number(await left.inputValue()) === start, "the move to be undone");
  await page.keyboard.press("Control+Shift+z");
  await until(async () => Number(await left.inputValue()) === moved, "the move to be done again");
  await drawing.locator("[data-command=closeDrawing]").click();
  await drawing.waitFor({ state: "detached" });
  // The field shows the place rounded; the file has it exact.
  const lefts = async () => [...(await readFile(drawingFile, "utf8")).matchAll(/rect = \[([\d.-]+)/g)].map((found) => Number(found[1]));
  await until(async () => (await lefts()).some((place) => Math.abs(place - moved) < 0.06), "the drawing to be saved");
  await page.close();
});

test("a chart is put in a drawing, and its numbers typed in the panel; those of a chart in Typst of the document too", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await menu(page, "Insert", "insertDrawing");
  const drawing = page.locator("[data-testid=drawing]");
  await drawing.locator(".sheet img").waitFor();
  await drawing.locator("[data-command=insertChart]").click();
  await cell(page, 0, 0).fill("9");
  await page.keyboard.press("Enter");
  const source = page.locator('textarea[data-field="source"]');
  await until(async () => /\("A", 9, 2\)/.test(await source.inputValue()), "the number in the source");
  // Undo in a cell is the drawing's own.
  await page.keyboard.press("Control+z");
  await until(async () => (await cell(page, 0, 0).inputValue()) === "4", "the number to be undone");
  await page.keyboard.press("Control+Shift+z");
  await until(async () => (await cell(page, 0, 0).inputValue()) === "9", "the number to be done again");
  // A block of a document has no theme and no box: the same chart there needs plain colors and a size.
  const chart = (await source.inputValue())
    .replace("theme.accent, theme.quiet", 'rgb("#1f4e8c"), rgb("#767676")')
    .replace("#let ends", "#let frame = (width: 440pt, height: 250pt)\n#let ends");
  await drawing.locator("[data-command=closeDrawing]").click();
  await drawing.waitFor({ state: "detached" });
  const drawn = join(folder, "figures", "drawing-1.drawing", "presentation.toml");
  await until(async () => /\("A", 9, 2\)/.test(await readFile(drawn, "utf8")), "the drawing to be saved");

  await atEndOfSecondParagraph(page);
  await menu(page, "Insert", "insertRaw");
  await page.getByLabel("Typst markup").fill(chart);
  await page.getByLabel("Typst markup").blur();
  await cell(page, 0, 0).waitFor();
  assert.deepEqual((await shown(page))[1], ["A", "9", "2"]);
  await cell(page, 1, 1).fill("11");
  await page.keyboard.press("Enter");
  await page.locator("[data-chart-add-row]").click();
  await until(async () => (await shown(page)).length === 5, "the new row");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\("B", 6, 11\)/);
  assert.equal(await page.locator("[data-raw-problem]").count(), 0);
  await page.close();
});
