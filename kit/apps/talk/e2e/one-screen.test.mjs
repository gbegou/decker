// decker Talk with one screen (a laptop whose projector shows the same picture): the window is
// what the audience sees, and the presenter's view comes on V.
//
// In a browser `?screens=1` says there is one screen (see BrowserWindows in src/windows.ts).

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Runs in the page before anything else: remembers whether the presenter's view was ever drawn. */
function watchForPresenter() {
  window.presenterSeen = false;
  const isPresenter = (node) => node instanceof Element && (node.matches("[data-screen=current]") || node.querySelector("[data-screen=current]") !== null);
  new MutationObserver((changes) => {
    if (changes.some((change) => [...change.addedNodes].some(isPresenter))) window.presenterSeen = true;
  }).observe(document, { childList: true, subtree: true });
}

test("with one screen the audience never sees the presenter's view, not even while the talk opens", async () => {
  const page = await rig.openAlone((page) => page.addInitScript(watchForPresenter));
  assert.equal(await page.evaluate(() => window.presenterSeen), false);
  // The same watch does see it once it is asked for: the test can fail.
  await page.keyboard.press("v");
  await page.waitForSelector("[data-screen=current] img");
  assert.equal(await page.evaluate(() => window.presenterSeen), true);
});

test("with one screen the keys move the slide shown, and V goes to the presenter's view and back", async () => {
  const page = await rig.openAlone(async () => {});
  const moment = (name) => page.locator(`[data-screen=${name}]`).getAttribute("data-moment");
  const first = await moment("alone");
  await page.keyboard.press("ArrowRight");
  await page.waitForFunction((before) => document.querySelector("[data-screen=alone]")?.dataset.moment !== before, first);
  const second = await moment("alone");
  await page.keyboard.press("v");
  await page.waitForSelector("[data-screen=current] img");
  assert.equal(await moment("current"), second, "the view opens where the talk is");
  await page.keyboard.press("v");
  await page.waitForSelector("[data-screen=alone] img");
  assert.equal(await moment("alone"), second);
});

test("with one screen O shows every slide, a click goes to one, and Escape closes the grid before it ends the talk", async () => {
  const page = await rig.openAlone(async () => {});
  const grid = page.locator("[data-overview]");
  await page.keyboard.press("o");
  await grid.waitFor();
  await page.keyboard.press("Escape");
  await grid.waitFor({ state: "detached" });
  assert.equal(await page.locator("[data-screen=alone]").count(), 1, "the talk goes on");
  const before = await page.locator("[data-screen=alone]").getAttribute("data-moment");
  await page.keyboard.press("o");
  await grid.locator("[data-overview-slide]").last().click();
  await grid.waitFor({ state: "detached" });
  await page.waitForFunction((moment) => document.querySelector("[data-screen=alone]")?.dataset.moment !== moment, before);
  await page.keyboard.press("Escape");
  await page.locator("[data-screen=alone]").waitFor({ state: "detached" });
});
