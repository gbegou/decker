// decker Stage from end to end: the builds of an element (added from its panel, changed
// in its fields), the timeline of the slide, the preview that plays a click as decker Talk
// does, the slide viewed at a click on the canvas (a drag then says where an element goes),
// and an element that comes part by part. Every test opens a fresh copy of the sample presentation.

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

/** Shows the slide of a rank (from 0) through the sorter. */
async function showSlide(page, rank) {
  const id = (await slides(page))[rank];
  await page.locator(`[data-slide-item="${id}"]`).click();
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
}

/** Saves, and gives the text of the presentation once it is written. */
async function saved(page, file) {
  await page.keyboard.press("Control+s");
  await until(async () => (await page.locator("[data-status=saved]").innerText()) === "Saved", "the presentation to be saved");
  return readFile(file, "utf8");
}

/** The ids of the slides, in the order of the sorter. */
const slides = (page) => page.locator("[data-slide-item]").evaluateAll((items) => items.map((item) => item.dataset.slideItem));

test("a build added from the panel shows in the timeline, plays in the preview and is saved", async () => {
  const { page, file } = await rig.open();
  const id = (await slides(page))[1];
  await page.locator(`[data-slide-item="${id}"]`).click();
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
  // The first element of the list of the slide's elements: select it there.
  const first = page.locator("[data-layer] button").first();
  await first.click();
  await page.locator("[data-element-panel]").waitFor();
  // The slide has builds already: the new ones come after them.
  const rows = () => page.locator("[data-timeline] [data-click]").count();
  const had = await rows();
  await page.locator("[data-build=move]").click();
  await until(async () => (await rows()) === had + 1, "a click for the move");
  await page.locator("[data-build=disappear]").click();
  await until(async () => (await rows()) === had + 2, "a click for the disappearing");
  const last = had + 2;
  assert.match(await page.locator(`[data-timeline] [data-click="${last}"]`).innerText(), /Disappear/);
  // The details of the move: it takes two seconds.
  const lines = page.locator("[data-step] button.line");
  const move = lines.filter({ hasText: "Move" });
  await move.click();
  const seconds = page.locator('[data-step-details] input[data-field="duration"]');
  await seconds.fill("2");
  await seconds.press("Enter");
  await until(async () => (await move.innerText()).includes("2 s"), "the new length");
  // The preview plays the last click, then the arrow goes back one click and Escape closes it.
  await page.locator(`[data-play="${last}"]`).click();
  await page.locator("[data-preview] [data-screen] img").first().waitFor();
  const shown = () => page.locator("[data-preview] p").innerText();
  await until(async () => (await shown()).startsWith(`Click ${last} of ${last}`), "the last click");
  await page.keyboard.press("ArrowLeft");
  await until(async () => (await shown()).startsWith(`Click ${last - 1} of ${last}`), "the click before");
  await page.keyboard.press("Escape");
  await until(async () => (await page.locator("[data-preview]").count()) === 0, "the preview to close");
  // Saved: the steps are in the file.
  const status = page.locator("[data-status=saved]");
  await page.keyboard.press("Control+s");
  await until(async () => (await status.innerText()) === "Saved", "the presentation to be saved");
  const toml = await readFile(file, "utf8");
  assert.match(toml, /duration = 2/);
  assert.match(toml, /opacity = 0/);
  await page.close();
});

test("at a click viewed on the canvas, a drag says where an element goes then", async () => {
  const { page, file } = await rig.open();
  await showSlide(page, 1);
  // The slide has builds: its thumbnail says so, and the bar of clicks shows.
  assert.equal(await page.locator("[data-slide-item] [data-builds-mark]").count(), 1);
  await page.locator("[data-view-click='2']").click();
  await page.waitForSelector(".sheet [data-layers='2']");
  // The title of the slide is taken by its middle and brought down.
  const sheet = await page.locator(".sheet").boundingBox();
  const at = (x, y) => [sheet.x + (x * sheet.width) / 960, sheet.y + (y * sheet.width) / 960];
  await page.mouse.move(...at(480, 67));
  await page.mouse.down();
  await page.mouse.move(...at(500, 170), { steps: 5 });
  await shoot(page, "stage-drag-at-click");
  await page.mouse.up();
  const row = page.locator("[data-timeline] [data-click='2']");
  await until(async () => /Move/.test(await row.innerText()), "the move in the timeline");
  // Once drawn, the frame of the title is where it was brought.
  const knob = page.locator(".sheet [data-handle=rotate]");
  await until(async () => Number(await knob.getAttribute("cy")) > 60, "the frame of the title moved");
  await shoot(page, "stage-at-click");
  const toml = await saved(page, file);
  // One build more, at click 2, which goes there; the place of the title itself stays.
  assert.equal(toml.match(/at = 2\nrect = \[/g)?.length, 1, toml);
  // As the slide comes in, the title is where it was: the frame drawn is at the top again.
  await page.locator("[data-view-click='0']").click();
  await page.waitForSelector(".sheet [data-layers='0']");
  await until(async () => Number(await knob.getAttribute("cy")) < 30, "the title where it starts");
  // A click after the last can be viewed, to make something move then.
  await page.locator("[data-new-click]").click();
  await page.waitForSelector(".sheet [data-layers='3']");
  // One step of undo, and everything shows again with the whole slide.
  await page.keyboard.press("Control+z");
  await until(async () => !/Move/.test(await row.innerText()), "the move undone");
  await page.locator("[data-view-click=all]").click();
  await until(async () => (await page.locator(".sheet [data-layers]").count()) === 0, "the whole slide");
  await page.close();
});

test("a table comes one row a click, chosen in its panel", async () => {
  const { page, file } = await rig.open();
  await showSlide(page, 2);
  await page.locator("[data-layer] button", { hasText: "Table" }).first().click();
  await page.locator("[data-reveal-by]").selectOption("Rows");
  await page.locator("[data-timeline] [data-click='1']").waitFor();
  assert.match(await page.locator("[data-timeline] [data-click='1']").innerText(), /row 1/);
  const from = page.locator("[data-reveal-from]");
  await from.fill("0");
  await from.press("Tab");
  await until(async () => /row 2/.test(await page.locator("[data-timeline] [data-click='1']").innerText()), "the first row there from the start");
  await page.locator("[data-view-click='0']").click();
  await page.waitForSelector(".sheet [data-layers='0']");
  await shoot(page, "stage-reveal");
  assert.match(await saved(page, file), /\[slides\.elements\.reveal\]\nby = "rows"\nfrom = 0/);
  await page.close();
});

test("the paragraphs of a text come at the clicks typed", async () => {
  const { page, file } = await rig.open();
  await showSlide(page, 1);
  await page.locator("[data-layer] button", { hasText: "The speed of a wave" }).first().click();
  await page.locator("[data-reveal-by]").selectOption("Paragraphs");
  const clicks = page.locator("[data-reveal-clicks]");
  await clicks.waitFor();
  await clicks.fill("0, 2");
  await clicks.press("Tab");
  await until(async () => /paragraph 2/.test(await page.locator("[data-timeline] [data-click='2']").innerText()), "the second paragraph at click 2");
  assert.match(await saved(page, file), /by = "paragraphs"\nfrom = 0/);
  await page.close();
});
