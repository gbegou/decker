// decker Write from end to end: a thesis long enough to be typeset a chapter at a time. A letter
// changes its own chapter alone; a section and a numbered formula added at the start change the
// numbers in a later chapter; the PDF is written from those pages.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { savedMatching } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The chapters: 25 pages in all, a little more than it takes to be typeset by parts. */
const CHAPTERS = 12;

/** A chapter ends far from the foot of its last page: what is added in one makes no page more. */
function thesis() {
  let text = "+++\ntitle = \"Waves in a tank\"\n[layout.headings]\nchapters = true\n+++\n\n";
  for (let chapter = 1; chapter <= CHAPTERS; chapter++) {
    text += `# Tank ${chapter} {#sec:c${chapter}}\n\nOpening words.\n\n`;
    for (let paragraph = 1; paragraph <= 9; paragraph++) {
      text += `Waves of kind ${chapter}.${paragraph} travel at a speed $c = sqrt(g h)$ that depends on the depth alone. `
        + "This holds while the wavelength is long before the depth, as in a shallow tank. ".repeat(9)
        + "\n\n";
    }
    text += `As in @eq:e${chapter} of @sec:c${chapter}:\n\n$$ c^2 = g / k $$ {#eq:e${chapter}}\n\n`;
  }
  return text;
}

/** How many pages there are, and whether nothing is left over their pictures. */
const sheets = (page) =>
  page.evaluate(() => {
    const pictures = [...document.querySelectorAll(".sheet")].map((one) => one.querySelectorAll(".drawing img").length);
    return { pages: pictures.length, still: Math.max(...pictures) === 1 };
  });

/** The pictures of a chapter's last page, reached through the outline, once they no longer change. */
async function lastPageOf(page, chapter) {
  // The last page of a chapter is the one before the next begins.
  await page.getByRole("button", { name: `Tank ${chapter + 1}`, exact: true }).click();
  let last = null;
  return until(async () => {
    const now = await page.evaluate(async () => {
      const all = [...document.querySelectorAll(".sheet")];
      const at = all.findIndex((one) => one.querySelector(".caret"));
      const pictures = [...(all[at - 1]?.querySelectorAll(".drawing img") ?? [])];
      if (pictures.length !== 1) return null;
      return { at: at - 1, drawing: await (await fetch(pictures[0].src)).text() };
    });
    const still = now && last && now.at === last.at && now.drawing === last.drawing;
    last = now;
    // Looked at again after a moment longer than the pages take to be typeset.
    if (!still) await new Promise((resolve) => setTimeout(resolve, 1500));
    return still ? now : null;
  }, `the last page of chapter ${chapter}`, 60000);
}

test("in a thesis typeset by chapters, a later chapter follows the numbers, and the PDF has it all", async () => {
  const { page, file, folder } = await rig.open(thesis());
  await until(async () => (await sheets(page)).pages > 20 && (await sheets(page)).still, "all the pages", 60000);
  const { pages } = await sheets(page);
  const before = await lastPageOf(page, 6);

  // A letter, in the first paragraph of the second chapter.
  await page.getByRole("button", { name: "Tank 2", exact: true }).click();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await page.keyboard.type("x");
  await savedMatching(page, file, /Opening words\.x/);
  assert.deepEqual(await lastPageOf(page, 6), before, "a letter changes nothing in a later chapter");

  // A section and a numbered formula after it.
  await page.getByRole("button", { name: "Tank 2", exact: true }).click();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Control+Alt+2");
  await page.keyboard.type("A new section");
  await page.keyboard.press("Control+Shift+m");
  const field = page.getByLabel("Typst math");
  await until(() => field.evaluate((element) => element === document.activeElement).catch(() => false), "the field");
  await page.keyboard.type("a = b");
  await page.keyboard.press("Tab");
  await savedMatching(page, file, /## A new section\n\n\$\$\s*a = b\s*\$\$/);
  const moved = await lastPageOf(page, 6);
  assert.equal((await sheets(page)).pages, pages, "no page more, which would change the numbers at their foot");
  assert.equal(moved.at, before.at);
  assert.notEqual(moved.drawing, before.drawing, "its formula and the reference to it have the next number");

  const target = join(folder, "thesis.pdf");
  page.once("dialog", (dialog) => dialog.accept(target));
  await page.keyboard.press("Control+Shift+E");
  await page.locator("[data-pdf-dialog]").getByRole("button", { name: "Export…" }).click();
  // The file is there, empty, before it is written: its last line says it is whole.
  const whole = (bytes) => (bytes.subarray(-32).includes("%%EOF") ? bytes : null);
  const pdf = await until(() => readFile(target).then(whole, () => null), "the PDF file", 60000);
  assert.equal(pdf.subarray(0, 5).toString(), "%PDF-");
  // Every page, and the outline a whole document has.
  const words = pdf.toString("latin1");
  assert.match(words, new RegExp(`/Type\\s*/Pages[^>]*/Count ${pages}\\b`));
  assert.match(words, /\/Outlines/);
  await page.close();
});
