// decker Write from end to end: a long document. Its first pages are shown before the others
// are laid out; a key is shown at once, as a strip over the picture of its page, which is
// settled when the typing stops; only the pages near the screen are drawn.
//
// The times are held to a budget several times what they are on an idle machine: this test
// finds a cost that grows with the document, not a slow computer. To measure: speed.mjs.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { spyOnDrawing, typeAndTime } from "./keys.mjs";
import { save } from "./steps.mjs";
import { readFile } from "node:fs/promises";

/** The most a letter may take from the key to the screen, in milliseconds (half of them). */
const BUDGET = 700;

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Some 30 pages: sections of three paragraphs with a formula, a numbered one, references. */
function long() {
  let text = "+++\ntitle = \"Waves in a tank\"\n+++\n\n";
  for (let section = 1; section <= 70; section++) {
    text += `# Section ${section} {#sec:s${section}}\n\n`;
    for (let paragraph = 1; paragraph <= 3; paragraph++) {
      text += `Waves of kind ${section}.${paragraph} travel at a speed $c = sqrt(g h_${section})$ that depends on the depth alone. `
        + "This holds while the wavelength is long before the depth, as in a shallow tank. ".repeat(4)
        + `See @sec:s${section} and @eq:e${section}.\n\n`;
    }
    text += `$$ c_${section}^2 = g / k tanh(k h) $$ {#eq:e${section}}\n\n`;
  }
  return text;
}

/** What is drawn: how many pages there are, those with a picture, and the most pictures on one. */
const drawn = (page) =>
  page.evaluate(() => {
    const sheets = [...document.querySelectorAll(".sheet")];
    const pictures = sheets.map((sheet) => sheet.querySelectorAll(".drawing img").length);
    return { pages: sheets.length, drawn: pictures.flatMap((count, at) => (count > 0 ? [at] : [])), most: Math.max(...pictures) };
  });

/** Waits until every page is there and nothing is left over the pictures. */
const settled = (page) => until(async () => {
  const { pages, most } = await drawn(page);
  return pages > 20 && most === 1;
}, "the pages laid out", 60000);

test("a key in a long document is shown at once, and settles", async () => {
  const { page, file } = await rig.open(long(), {}, { prepare: spyOnDrawing });
  // The first pages come alone, and can be typed in.
  await page.locator(".sheet .drawing img").first().waitFor();
  await settled(page);
  const { pages, drawn: near } = await drawn(page);
  assert.ok(near.length < 6 && near[0] === 0, `${near.length} of ${pages} pages are drawn`);

  // To the middle: its pages are drawn when they are looked at.
  await page.evaluate(() => {
    const area = document.querySelector(".area");
    area.scrollTop = area.scrollHeight / 2;
  });
  await until(async () => (await drawn(page)).drawn[0] > 5, "the pages in the middle");
  await page.mouse.click(620, 430);
  await page.waitForTimeout(500);
  const times = (await typeAndTime(page, "deepwater")).sort((a, b) => a - b);
  const middle = times[Math.floor(times.length / 2)];
  console.log(`# a letter shown after ${middle.toFixed(0)} ms, at worst ${times.at(-1).toFixed(0)} ms, in ${pages} pages`);
  assert.ok(middle < BUDGET, `a letter took ${times.map(Math.round)} ms to show`);
  // What was typed is a strip over the page, then the page itself.
  assert.ok((await drawn(page)).most > 1, "strips");
  await settled(page);
  await save(page);
  assert.match(await readFile(file, "utf8"), /deepwater/);
  await page.close();
});

test("a section clicked while a long document opens is shown, and stays in view when the pages come", async () => {
  const { page } = await rig.open(long());
  await page.locator(".sheet .drawing img").first().waitFor();
  /** Where the caret is, whether it is in the window, and how many pages there are. */
  const caret = () => page.evaluate(() => {
    const [box, area] = [".caret", ".area"].map((name) => document.querySelector(name)?.getBoundingClientRect());
    return { seen: !!box && !!area && box.top >= area.top && box.bottom <= area.bottom, top: box?.top ?? 0, pages: document.querySelectorAll(".sheet").length };
  });
  await until(async () => (await caret()).seen, "the caret at the start");
  const start = await caret();
  await page.locator("[data-pane=outline]").getByRole("button", { name: "Section 60", exact: true }).click();
  await until(async () => (await caret()).seen && (await caret()).top !== start.top, "the caret at the section");
  const { top, pages } = await caret();
  await settled(page);
  await until(async () => (await caret()).seen, "the caret in view, on the whole");
  // The section did not move on the screen when its page became one of many. (A fast machine may have had them all.)
  console.log(`# shown among ${pages} pages, ${top.toFixed(0)} px down; then ${(await caret()).top.toFixed(0)}`);
  if (pages < 10) assert.ok(Math.abs((await caret()).top - top) < 3, "where it was");
  const at = await page.evaluate(() => Number(document.querySelector(".caret")?.closest("[data-page]")?.getAttribute("data-page")));
  assert.ok(at > 15, `the section is on page ${at}`);
  await page.close();
});
