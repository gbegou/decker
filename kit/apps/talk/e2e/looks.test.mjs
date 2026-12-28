// decker Talk from end to end: what can be read. In the smallest window, with the words of the interface
// as long as German ones, nothing is cut in the presenter's view and its boxes, and nothing around the
// slides has less contrast than WCAG AA asks for.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { weakOf } from "../../looks/contrast.mjs";
import { badOf, lengthened, wordsOf } from "../../looks/measure.mjs";
import { load } from "../../words/load.mjs";
import { start } from "./harness.mjs";

const [{ en }] = await load("en.ts");
const words = wordsOf(en);

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** What is cut or hard to read in the window as it is, and with longer words. */
async function wrong(page) {
  const seen = async () => (await badOf(page)).filter((one) => /^(cut|out of its button|field too narrow|small|on top of another|no name)/.test(one));
  return [...(await seen()), ...(await lengthened(page, words, seen)), ...(await weakOf(page))];
}

for (const colorScheme of ["light", "dark"]) {
  test(`the start screen can be read whole in the ${colorScheme} theme`, async () => {
    const page = await rig.startScreen();
    await page.emulateMedia({ colorScheme });
    await page.setViewportSize({ width: 1024, height: 640 });
    await page.getByRole("heading", { name: "decker Talk" }).waitFor();
    assert.deepEqual(await wrong(page), []);
    await page.close();
  });
}

test("the presenter's view, its overview, its keys and the times of a rehearsal can be read whole", async () => {
  const { page } = await rig.open();
  await page.setViewportSize({ width: 1024, height: 640 });
  assert.deepEqual(await wrong(page), [], "the presenter's view");
  await page.keyboard.press("p");
  await page.locator("[data-ink-tools] [data-color]").first().waitFor();
  assert.deepEqual(await wrong(page), [], "the pen");
  await page.keyboard.press("Escape");
  await page.keyboard.press("F1");
  await page.locator("[data-talk-help]").waitFor();
  assert.deepEqual(await wrong(page), [], "the keys");
  await page.keyboard.press("Escape");
  await page.keyboard.press("o");
  await page.locator("[data-overview-slide='1'] img").waitFor();
  assert.deepEqual(await wrong(page), [], "the overview");
  // The number stands under the slide, whose foot it would hide.
  const slide = await page.locator("[data-overview-slide='1'] img").boundingBox();
  const number = await page.locator("[data-overview-slide='1'] .number").boundingBox();
  assert.ok(number.y >= slide.y + slide.height, "the number is under the slide");
  await page.keyboard.press("Escape");
  await page.locator("[data-command=talkRehearse]").click();
  await page.keyboard.press("ArrowRight");
  await page.locator("[data-command=talkRehearse]").click();
  const times = page.locator("[data-rehearsal]");
  await times.waitFor();
  assert.deepEqual(await wrong(page), [], "the times of a rehearsal");
  // The main button is the last, at the right, as in every box over the window.
  const [box, button] = [await times.locator(".dialog").boundingBox(), await times.locator(".main").boundingBox()];
  assert.ok(box.x + box.width - (button.x + button.width) < 40, "the button is at the right");
  assert.ok(await times.locator(".main").evaluate((one) => one === document.activeElement), "it has the keyboard");
  await page.close();
});
