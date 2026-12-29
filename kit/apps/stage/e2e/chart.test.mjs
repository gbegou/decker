// The numbers of a chart in the panel of decker Stage: typed, pasted from a spreadsheet, undone,
// with the keyboard alone; the slide follows.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { cell, paste, shown } from "../../ui/e2e/chart.mjs";
import { firstSheet } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Inserts a chart on the second slide, and waits for its table. */
async function withChart() {
  const opened = await rig.open();
  const { page } = opened;
  const second = await page.locator("[data-slide-item]").nth(1).getAttribute("data-slide-item");
  await page.locator(`[data-slide-item="${second}"]`).click();
  await page.waitForSelector(`.sheet[data-slide="${second}"] img`);
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator("[data-menu-command=insertChart]").click();
  await cell(page, 0, 0).waitFor();
  return opened;
}

/** The Typst source of the chart, as the panel shows it. */
const source = (page) => page.locator('textarea[data-field="source"]').inputValue();

/** Which cell has the keyboard. */
const at = (page) => page.evaluate(() => document.activeElement?.dataset.chartCell);

/** Waits for the source of the chart to say something. */
const says = (page, pattern) => until(async () => pattern.test(await source(page)), `${pattern} in the source of the chart`);

test("a new chart is as large as its box and its axis ends on a mark, and its place shows before it is drawn", async () => {
  const { page } = await rig.open();
  await page.locator("[data-slide-item]").nth(1).click();
  await page.waitForSelector(".sheet[data-slide] img");
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator("[data-menu-command=insertChart]").click();
  // Before the packages of the plots are read, which takes seconds the first time.
  await page.locator(".frame.chosen, rect.frame[data-element]").first().waitFor();
  await cell(page, 0, 0).waitFor();
  const field = page.locator('textarea[data-field="source"]');
  // The code of the chart is asked: a check that fails is a problem on the slide.
  const checks = [
    "#assert.eq(ends, (low: 0, high: 8, step: 2))",
    "#assert.eq(axis((-3, 118), 6), (low: -50, high: 150, step: 50))",
    "#assert.eq(axis((0.05, 0.2), 4).step, 0.05)",
    "#assert(plot-size.first() * 1cm > 0.8 * frame.width and plot-size.last() * 1cm > 0.6 * frame.height)",
  ];
  const problems = page.locator(".problems .error, [data-problem=Error]");
  const check = async (line) => {
    const drawn = await firstSheet(page.locator("main"));
    const chart = await field.inputValue();
    await field.fill(`${chart}\n${line}\n#text(size: 5pt)[checked]`);
    await field.press("Tab");
    await until(async () => (await problems.count()) > 0 || (await firstSheet(page.locator("main"))) !== drawn, "the slide to follow");
    return (await problems.count()) === 0;
  };
  for (const line of checks) assert.ok(await check(line), line);
  assert.equal(await check("#assert(false)"), false, "a check that fails shows");
  await page.close();
});

const FIRST = [["Series 1", "Series 2"], ["A", "4", "2"], ["B", "6", "3"], ["C", "5", "7"]];

test("the numbers of a chart are typed in a table, each one step to undo, and the slide follows", async () => {
  const { page, file } = await withChart();
  assert.deepEqual(await shown(page), FIRST);
  const before = await firstSheet(page.locator("main"));

  // A row typed with Tab, and Enter goes to the next one, where the row was begun.
  await cell(page, 0, -1).click();
  await page.keyboard.press("Control+a");
  await page.keyboard.type("Sea");
  await page.keyboard.press("Tab");
  await page.keyboard.type("8.5");
  await page.keyboard.press("Tab");
  await page.keyboard.type("1,25");
  await page.keyboard.press("Enter");
  assert.equal(await at(page), "1,-1");
  await says(page, /\("Sea", 8\.5, 1\.25\)/);
  await until(async () => (await firstSheet(page.locator("main"))) !== before, "the slide to follow");

  // What is not a number is not taken, and the panel says so.
  await page.keyboard.press("ArrowRight");
  assert.equal(await at(page), "1,0");
  await page.keyboard.type("many");
  await page.keyboard.press("ArrowDown");
  assert.equal(await at(page), "2,0");
  assert.match(await page.locator("[data-chart] [role=status]").innerText(), /“many” is not a number/);
  assert.equal(await cell(page, 1, 0).inputValue(), "6");

  // Each edit is one step.
  await page.keyboard.press("Control+z");
  await says(page, /\("Sea", 8\.5, 2\)/);
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+z");
  await says(page, /\("A", 4, 2\)/);
  await page.keyboard.press("Control+Shift+z");
  await says(page, /\("Sea", 4, 2\)/);
  assert.equal(await at(page), "2,0");

  await page.keyboard.press("Control+s");
  await until(async () => /\("Sea", 4, 2\)/.test(await readFile(file, "utf8")), "the chart in the file");
  assert.deepEqual(await page.locator("aside.right button.error").allInnerTexts(), []);
  await page.close();
});

test("rows and series are added, colored and deleted, with the keyboard alone", async () => {
  const { page } = await withChart();
  await cell(page, 1, 1).focus();
  // Tab leaves the table after the last cell of the row.
  await page.keyboard.press("Tab");
  assert.equal(await page.evaluate(() => document.activeElement?.textContent.trim()), "Add row");
  await page.keyboard.press("Enter");
  await until(async () => (await at(page)) === "2,-1", "the new row to have the keyboard");
  await page.keyboard.type("New");
  await page.keyboard.press("Enter");
  await says(page, /\("B", 6, 3\),\n {2}\("New", none, none\),\n {2}\("C", 5, 7\)/);

  await page.locator("[data-chart-add-series]").focus();
  await page.keyboard.press("Enter");
  // After the series of the cell the keyboard was in: the first.
  await until(async () => (await at(page)) === "-1,1", "the name of the new series to have the keyboard");
  await page.keyboard.type("Middle");
  await page.keyboard.press("Enter");
  await says(page, /names = \("Series 1", "Middle", "Series 2",\)/);
  await says(page, /bars\(1, 3\)/);

  // Its color is one of the theme, and follows it.
  await page.locator("[data-chart-color] [data-role=text]").click();
  await says(page, /colors = \(theme\.accent, theme\.text, theme\.quiet,\)/);

  await page.locator("[data-chart-remove-series]").click();
  await says(page, /names = \("Series 1", "Series 2",\)/);
  await cell(page, 2, 0).focus();
  await page.locator("[data-chart-remove-row]").click();
  await until(async () => JSON.stringify(await shown(page)) === JSON.stringify(FIRST), "the chart as it was");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) !== "", "the session to rest");
  assert.deepEqual(await page.locator("aside.right button.error").allInnerTexts(), []);
  await page.close();
});

test("cells copied from a spreadsheet go in the table, which grows, in one step", async () => {
  const { page } = await withChart();
  await cell(page, 2, 1).focus();
  await paste(page, "10\t20\n30\tn/a\n");
  await until(async () => (await shown(page)).length === 5, "the row added");
  assert.deepEqual((await shown(page)).slice(3), [["C", "5", "10", "20"], ["", "", "30", ""]]);
  assert.match(await page.locator("[data-chart] [role=status]").innerText(), /1 cell was left out/);
  await page.keyboard.press("Control+z");
  await until(async () => JSON.stringify(await shown(page)) === JSON.stringify(FIRST), "the paste undone in one step");

  // A whole table, with its names, takes the place of what there was.
  await cell(page, 0, 0).focus();
  await paste(page, "\tLast\tThis\nNorth\t1,5\t2,5\nSouth\t3\t4\n");
  await until(async () => (await shown(page)).length === 3, "the table replaced");
  assert.deepEqual(await shown(page), [["Last", "This"], ["North", "1.5", "2.5"], ["South", "3", "4"]]);
  // One cell is a text like any other.
  await cell(page, 1, 1).focus();
  await page.keyboard.press("Control+a");
  await paste(page, "7\n");
  assert.equal((await shown(page)).length, 3);
  assert.deepEqual(await page.locator("aside.right button.error").allInnerTexts(), []);
  await page.close();
});

test("another Typst element has no table", async () => {
  const { page } = await withChart();
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator("[data-menu-command=insertPlot]").click();
  await until(async () => /plot\.add\(domain/.test(await source(page)), "the panel of the plot");
  assert.equal(await page.locator("[data-chart]").count(), 0);
  await page.close();
});
