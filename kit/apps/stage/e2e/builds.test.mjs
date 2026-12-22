// decker Stage from end to end: the builds of an element (added from its panel, changed
// in its fields), the timeline of the slide, and the preview that plays a click as
// decker Talk does. Every test opens a fresh copy of the sample presentation.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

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
  assert.match(await page.locator(`[data-timeline] [data-click="${last}"]`).innerText(), /disappears/);
  // The details of the move: it takes two seconds.
  const lines = page.locator("[data-step] button.line");
  const move = lines.filter({ hasText: "moves" });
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
