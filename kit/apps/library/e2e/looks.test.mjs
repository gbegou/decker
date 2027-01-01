// decker Library from end to end: what can be read and reached in the smallest window, with the words of
// the interface as long as German ones too.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { weakOf } from "../../looks/contrast.mjs";
import { badOf, lengthened, wordsOf } from "../../looks/measure.mjs";
import { load } from "../../words/load.mjs";
import { start } from "./harness.mjs";
import { LIBRARY } from "./samples.mjs";

const [{ en }] = await load("en.ts");
const words = wordsOf(en);

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const button = (page, name) => page.getByRole("button", { name, exact: true });

/** What is cut or too pale in the window as it is, and what is cut with longer words. */
async function wrong(page) {
  // A box that is still appearing is pale.
  await page.evaluate(() => Promise.all(document.getAnimations().map((one) => one.finished)));
  const cut = async () => (await badOf(page)).filter((one) => /^(cut|out of its button)/.test(one));
  return [...(await cut()), ...(await weakOf(page)), ...(await lengthened(page, words, cut))];
}

test("the smallest window holds the list, an entry, the keywords and the options, even with long words", async () => {
  const { page } = await rig.open(LIBRARY);
  await page.setViewportSize({ width: 1024, height: 640 });
  await page.locator(".entries [role=option]").filter({ hasText: "Tidal bores" }).first().click();
  await page.getByRole("article", { name: "roe2001", exact: true }).waitFor();
  assert.deepEqual(await wrong(page), [], "the list and an entry");
  const tops = await page.locator(".bar button").evaluateAll((all) => [...new Set(all.map((one) => one.offsetTop))]);
  assert.equal(tops.length, 1, "the buttons over the list are on one line");

  await button(page, "Edit keywords").click();
  await button(page, "Show entries").first().waitFor();
  assert.deepEqual(await wrong(page), [], "the keywords");

  await button(page, "Settings").click();
  const save = await page.getByRole("dialog", { name: "Settings" }).getByRole("button", { name: "Apply" }).boundingBox();
  assert.ok(save.y + save.height < 640, "Save is in sight before anything is scrolled");
  assert.deepEqual(await wrong(page), [], "the options");
  await button(page, "Cancel").click();

  await page.keyboard.press("F1");
  await page.getByRole("dialog", { name: "Keyboard shortcuts" }).waitFor();
  assert.equal(await page.evaluate(() => document.activeElement.innerText), "Close", "Enter closes what was only to be read");
  await page.close();
});
