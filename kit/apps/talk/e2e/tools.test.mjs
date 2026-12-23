// decker Talk from end to end: the tools a speaker takes during the talk (highlighter,
// eraser) as the audience sees them, the size of the notes, and what the audience sees when
// the halves of a page are changed.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { start, until } from "./harness.mjs";

const pdfs = fileURLToPath(new URL("pdf", import.meta.url));

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Opens the audience's window, and waits until it shows a slide. */
async function openAudience(page) {
  const [audience] = await Promise.all([page.waitForEvent("popup"), page.locator("[data-command=openAudience]").click()]);
  audience.on("pageerror", (error) => {
    throw error;
  });
  await audience.waitForSelector("[data-screen=audience] img");
  return audience;
}

/** Drags the mouse across the slide of the presenter, at a height (a part of the slide's). */
async function drag(page, height) {
  const box = await page.locator("[data-talk-screen=current] [data-ink-input]").boundingBox();
  const y = box.y + box.height * height;
  await page.mouse.move(box.x + box.width * 0.2, y);
  await page.mouse.down();
  for (let step = 1; step <= 10; step += 1) await page.mouse.move(box.x + box.width * (0.2 + step * 0.05), y);
  await page.mouse.up();
}

test("the highlighter marks the slide for the audience, and the eraser takes out only the line it touches", async () => {
  const { page } = await rig.openFile(join(pdfs, "deck.pdf"));
  const audience = await openAudience(page);
  const strokes = async () => Number(await audience.locator("[data-talk-screen=audience] [data-ink]").getAttribute("data-ink"));
  await page.keyboard.press("h");
  await drag(page, 0.3);
  await until(async () => (await strokes()) === 1, "the first line in the audience's window");
  await drag(page, 0.7);
  await until(async () => (await strokes()) === 2, "the second line");
  await page.keyboard.press("e");
  await drag(page, 0.7);
  await until(async () => (await strokes()) === 1, "the second line rubbed out");
  await drag(page, 0.5);
  await page.keyboard.press("e");
  // Touching nothing rubs nothing out: the first line goes only when it is touched.
  assert.equal(await strokes(), 1);
  await page.keyboard.press("e");
  await drag(page, 0.3);
  await until(async () => (await strokes()) === 0, "the first line rubbed out");
  await page.close();
});

test("the notes are read larger and smaller with the keys, and the slide stays where it is", async () => {
  const { page } = await rig.open();
  const size = () => page.locator("[data-speaker-notes]").evaluate((notes) => parseFloat(getComputedStyle(notes).fontSize));
  const start = await size();
  const moment = () => page.locator("[data-screen=current]").getAttribute("data-moment");
  const shown = await moment();
  await page.keyboard.press("Control+=");
  await until(async () => (await size()) > start, "larger notes");
  await page.keyboard.press("Control+-");
  await page.keyboard.press("Control+-");
  await until(async () => (await size()) < start, "smaller notes");
  assert.equal(await moment(), shown);
  await page.close();
});
