// decker Stage from end to end: what can be read whole and reached. In the smallest window, with the words
// of the interface as long as German ones, nothing in the panels, the boxes and the bars is cut.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { weakOf } from "../../looks/contrast.mjs";
import { badOf, lengthened, wordsOf } from "../../looks/measure.mjs";
import { cell } from "../../ui/e2e/chart.mjs";
import { load } from "../../words/load.mjs";
import { start, until } from "./harness.mjs";

const [{ en }] = await load("en.ts");
const words = wordsOf(en);

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** What is cut, covered or too small to hit in the window as it is, and with longer words; and what is hard to read. */
async function wrong(page) {
  const seen = async () => (await badOf(page)).filter((one) => /^(cut|out of its button|field too narrow|small|on top of another|no name)/.test(one));
  return [...(await seen()), ...(await lengthened(page, words, seen)), ...(await weakOf(page))];
}

/** Opens the sample in the smallest window. */
async function small() {
  const opened = await rig.open();
  await opened.page.setViewportSize({ width: 1024, height: 640 });
  return opened;
}

/** Runs a command from a menu of the menu bar. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** Scrolls the panel of the properties to its end, by the height of what shows of it, and says what is wrong on the way. */
async function wrongInPanel(page) {
  const body = page.locator("[data-pane=inspector] .pane-body");
  const found = new Set();
  for (let top = 0; ; ) {
    for (const one of await wrong(page)) found.add(one);
    const next = await body.evaluate((box, top) => {
      const scrolled = [box, ...box.querySelectorAll("*")].concat(box.closest("[data-pane]")).find((one) => one.scrollHeight > one.clientHeight + 1 && getComputedStyle(one).overflowY === "auto");
      if (!scrolled) return top;
      scrolled.scrollTop = top + scrolled.clientHeight - 40;
      return scrolled.scrollTop;
    }, top);
    if (next <= top) return [...found];
    top = next;
  }
}

test("nothing is cut in the panels of the slide, of each kind of element and of a theme", async () => {
  const { page } = await small();
  assert.deepEqual(await wrongInPanel(page), [], "the panel of the slide");
  for (const [command, what] of [["insertTextBox", "a text"], ["insertRectangle", "a shape"], ["insertSlideTable", "a table"], ["insertFormulaBox", "a formula"]]) {
    await menu(page, "Insert", command);
    await page.locator("[data-element-panel]").waitFor();
    await page.locator("[data-build-next]").waitFor();
    assert.deepEqual(await wrongInPanel(page), [], `the panel of ${what}`);
    await page.locator("[data-build-next]").click();
    await page.locator("[data-clicks]").waitFor();
    await page.keyboard.press("Escape");
  }
  await page.locator("[data-view-click='0']").click();
  assert.deepEqual(await wrong(page), [], "the bar of clicks");
  await page.locator("[data-view-click='all']").click();
  await menu(page, "Slide", "editLayouts");
  await page.locator("[data-design-item^='Theme:']").first().click();
  assert.deepEqual(await wrongInPanel(page), [], "the panel of a theme");
  await page.close();
});

test("a chart shows its names and its numbers whole", async () => {
  const { page } = await small();
  await menu(page, "Insert", "insertChart");
  await cell(page, 0, -1).fill("Subcritical slope");
  await cell(page, 0, 0).fill("-1234.5678");
  await page.keyboard.press("Tab");
  await until(async () => (await page.locator('textarea[data-field="source"]').inputValue()).includes("-1234.5678"), "the number in the source");
  const cut = () => page.locator("[data-chart-cell]").evaluateAll((all) => all.filter((one) => one.scrollWidth > one.clientWidth + 1).map((one) => one.value));
  await until(async () => (await cut()).length === 0, "each cell to be as wide as what it holds");
  await page.close();
});

test("the box of another presentation's slides holds long words, and keeps the Tab key", async () => {
  const { page, folder } = await small();
  page.once("dialog", (dialog) => dialog.accept(folder));
  await menu(page, "Slide", "slidesFrom");
  await page.locator("[data-pick] img").nth(2).waitFor();
  await page.locator("[data-pick='1']").click();
  assert.deepEqual(await wrong(page), []);
  // A whole turn: back at the slides, without the window behind.
  const reached = [];
  for (let step = 0; step < 8; step += 1) {
    await page.keyboard.press("Tab");
    reached.push(await page.evaluate(() => (document.activeElement.closest("[data-slide-picker]") ? (document.activeElement.dataset.pick ?? "") : "outside")));
  }
  assert.ok(!reached.includes("outside") && reached.includes("1"), reached.join(", "));
  await page.keyboard.press("Escape");
  await page.close();
});

test("a locked element has a padlock in place of its handles, and cannot be dragged", async () => {
  const { page } = await small();
  await menu(page, "Insert", "insertRectangle");
  await page.locator("[data-handle=se]").waitFor();
  await menu(page, "Arrange", "lockElements");
  await page.locator("[data-padlock]").waitFor();
  assert.equal(await page.locator("[data-handle]").count(), 0);
  const place = () => page.locator("rect.frame.chosen").boundingBox();
  const { x, y, width, height } = await place();
  await page.mouse.move(x + width, y + height);
  await page.mouse.down();
  await page.mouse.move(x + width + 40, y + height + 30, { steps: 4 });
  await page.mouse.up();
  assert.deepEqual(await place(), { x, y, width, height });
  await menu(page, "Arrange", "lockElements");
  await page.locator("[data-handle=se]").waitFor();
  await page.close();
});
