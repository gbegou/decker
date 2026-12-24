// Builds as they play in decker Talk: an element glides, a list and a table come part by
// part, a Typst drawing is told its step, notes keep their numbers. The presenter's window
// and the audience's are real ones, on `decker serve`; an instant of a click is looked at
// by stopping the page's animations at it, so nothing depends on the speed of the machine.

import assert from "node:assert/strict";
import { mkdir } from "node:fs/promises";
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

/**
 * Two slides. On the first, a box behind the title moves, rotates and grows at click 1 over
 * two seconds and changes color at click 2; a list of three points comes from click 1, a
 * table of two rows under its header from click 2, a Typst drawing adds a bar a click.
 */
const PRESENTATION = `
title = "Builds"
width = 960.0
height = 540.0

[[slides]]

[[slides.elements]]
type = "shape"
name = "Box"
shape = "Rectangle"
rect = [60.0, 120.0, 160.0, 80.0]
fill = "#1f77b4"

[[slides.elements.paragraphs]]
text = "Float"

[[slides.elements.steps]]
at = 1
rect = [500.0, 150.0, 320.0, 160.0]
rotation = 30.0
duration = 2.0

[[slides.elements.steps]]
at = 2
fill = "#d62728"
duration = 1.0

[[slides.elements]]
type = "text"
rect = [60.0, 30.0, 800.0, 60.0]

[[slides.elements.paragraphs]]
text = "Waves^[Airy, 1845.]"
size = 36.0

[[slides.elements]]
type = "text"
name = "List"
rect = [60.0, 240.0, 380.0, 140.0]
reveal = { by = "paragraphs", from = 1 }

[[slides.elements.paragraphs]]
text = "Deep water"
bullet = 0

[[slides.elements.paragraphs]]
text = "Shallow water^[Kelvin.]"
bullet = 0

[[slides.elements.paragraphs]]
text = "Breaking"
bullet = 0

[[slides.elements]]
type = "table"
rect = [500.0, 380.0, 200.0, 110.0]
header_rows = 1
rows = [["Run", "Depth"], ["1", "0.4"], ["2", "0.8"]]
stroke = { color = "#000000", width = 1.0 }
reveal = { by = "rows", from = 2 }

[[slides.elements.columns]]

[[slides.elements.columns]]

[[slides.elements]]
type = "typst"
rect = [740.0, 380.0, 160.0, 110.0]
source = "#stack(dir: ltr, spacing: 8pt, ..range(step).map(i => rect(width: 24pt, height: (i + 1) * 30pt, fill: blue)))"
reveal = { by = "steps", steps = 3, from = 1 }

[[slides]]

[[slides.elements]]
type = "text"
rect = [60.0, 30.0, 800.0, 60.0]

[[slides.elements.paragraphs]]
text = "The end"
`;

/** Opens the presentation, with the audience's window beside, and waits until it is drawn in layers. */
async function present(options = {}) {
  const { page } = await rig.open(1, async () => PRESENTATION);
  const [audience] = await Promise.all([page.waitForEvent("popup"), page.locator("[data-command=openAudience]").click()]);
  audience.on("pageerror", (error) => {
    throw error;
  });
  if (options.still) await audience.emulateMedia({ reducedMotion: "reduce" });
  await audience.waitForSelector("[data-screen=audience] [data-layers]");
  return { page, audience };
}

/** Presses a key in the presenter's window and waits until the audience is at a click. */
async function press(page, audience, key, click) {
  await page.bringToFront();
  await page.keyboard.press(key);
  await until(async () => (await audience.locator("[data-layers]").getAttribute("data-layers")) === `${click}`, `click ${click}`);
}

/** Stops every animation of a page at an instant, in seconds after the click. */
const stopAt = (page, seconds) =>
  page.evaluate((at) => {
    for (const animation of document.getAnimations()) {
      animation.pause();
      animation.currentTime = at * 1000;
    }
  }, seconds);

/** How many animations a page plays. */
const playing = (page) => page.evaluate(() => document.getAnimations().length);

/** Where the middle of the shown picture of an element is on the slide, in points. */
const middleOf = (page, rank) =>
  page.evaluate((at) => {
    const slide = document.querySelector("[data-slide]").getBoundingClientRect();
    const images = [...document.querySelectorAll("[data-layer-element]")[at].children];
    const box = images.find((image) => getComputedStyle(image).opacity > 0).getBoundingClientRect();
    const scale = slide.width / 960;
    return { x: (box.x + box.width / 2 - slide.x) / scale, y: (box.y + box.height / 2 - slide.y) / scale };
  }, rank);

/** Checks a place, to a tenth of a point. */
function isAt(place, x, y) {
  assert.ok(Math.abs(place.x - x) < 0.1 && Math.abs(place.y - y) < 0.1, `${JSON.stringify(place)} is not at ${x}, ${y}`);
}

/** A picture of the audience's window, when asked for. */
async function shoot(page, name) {
  if (!shots) return;
  await mkdir(shots, { recursive: true });
  await page.screenshot({ path: join(shots, `${name}.png`) });
}

// The layers of the slide: 0 the background, 1 the box, 2 the title, 3 the list, 4 the
// table, 5 the drawing, 6 the notes.

test("an element glides for the audience, and is where it goes at the end", async () => {
  const { page, audience } = await present();
  isAt(await middleOf(audience, 1), 140, 160);
  await shoot(audience, "build-0");
  await press(page, audience, "ArrowRight", 1);
  await stopAt(audience, 0.5);
  const early = await middleOf(audience, 1);
  assert.ok(early.x > 140 && early.x < 400, `slow at first: ${JSON.stringify(early)}`);
  await shoot(audience, "build-1a");
  await stopAt(audience, 1);
  isAt(await middleOf(audience, 1), 400, 195);
  await shoot(audience, "build-1b");
  await audience.evaluate(() => document.getAnimations().forEach((animation) => animation.finish()));
  isAt(await middleOf(audience, 1), 660, 230);
  await shoot(audience, "build-1c");
  await press(page, audience, "ArrowRight", 2);
  await stopAt(audience, 0.5);
  await shoot(audience, "build-2a");
  await audience.evaluate(() => document.getAnimations().forEach((animation) => animation.finish()));
  await shoot(audience, "build-2b");
  await press(page, audience, "ArrowRight", 3);
  await audience.evaluate(() => document.getAnimations().forEach((animation) => animation.finish()));
  await shoot(audience, "build-3");
});

test("going back shows the click before at once, without playing it again", async () => {
  const { page, audience } = await present();
  await press(page, audience, "ArrowRight", 1);
  assert.ok((await playing(audience)) > 0, "the click plays");
  await press(page, audience, "ArrowLeft", 0);
  assert.equal(await playing(audience), 0);
  isAt(await middleOf(audience, 1), 140, 160);
  await press(page, audience, "ArrowRight", 1);
  // A click while the one before plays ends it: the box is where it goes.
  await press(page, audience, "ArrowRight", 2);
  isAt(await middleOf(audience, 1), 660, 230);
  await press(page, audience, "ArrowLeft", 1);
  assert.equal(await playing(audience), 0);
  isAt(await middleOf(audience, 1), 660, 230);
  // The presenter's window shows each click at once.
  assert.equal(await playing(page), 0);
});

test("a frozen audience plays nothing, and nothing moves for who asked for less motion", async () => {
  const { page, audience } = await present({ still: true });
  await press(page, audience, "ArrowRight", 1);
  assert.equal(await playing(audience), 0);
  isAt(await middleOf(audience, 1), 660, 230);
  await page.keyboard.press("f");
  await page.locator("[data-frozen-shown]").waitFor();
  await page.keyboard.press("ArrowRight");
  await until(async () => (await page.locator("[data-screen=current] [data-layers]").getAttribute("data-layers")) === "2", "the presenter to go on");
  assert.equal(await audience.locator("[data-layers]").getAttribute("data-layers"), "1");
});

test("ink stays above what moves", async () => {
  const { page, audience } = await present();
  const above = await audience.evaluate(() => {
    const [screen, over] = [document.querySelector("[data-screen]"), document.querySelector("[data-slide-box]")];
    return Boolean(screen.compareDocumentPosition(over) & Node.DOCUMENT_POSITION_FOLLOWING);
  });
  assert.ok(above);
  await page.keyboard.press("b");
  await until(async () => (await audience.locator("[data-layers]").count()) === 0, "the black screen");
});

test("parts come one a click, and notes keep their numbers", async () => {
  const { page, audience } = await present();
  // How many pictures each layer has: the box is redrawn when it grows and when its color
  // changes, the list, the table and the drawing for each part, the notes when one comes.
  const pictures = await audience.evaluate(() => [...document.querySelectorAll("[data-layer-element]")].map((layer) => layer.children.length));
  assert.deepEqual(pictures, [1, 3, 1, 4, 3, 4, 2]);
  for (const click of [1, 2, 3]) await press(page, audience, "ArrowRight", click);
  await page.keyboard.press("ArrowRight");
  await until(async () => (await audience.locator("[data-layers]").count()) === 0, "the next slide");
});
