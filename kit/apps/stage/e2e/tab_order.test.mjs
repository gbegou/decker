// Tab in the panels and the bars of decker Stage: the fields first, in the order they are filled in,
// and what removes something after them.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { between, tabbed } from "../../ui/e2e/tab_order.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

test("no button that removes something sits between the fields of the panels of the elements and the slides", async () => {
  const { page } = await rig.open(1);
  await page.locator("[data-slide-item]").nth(2).click();
  const wrong = [];
  // Those of this slide, which has more of them than the slide shown before.
  const count = await until(async () => {
    const all = await page.locator("[data-layer]").count();
    return all > 4 && all;
  }, "the elements of several kinds of the slide");
  for (let rank = 0; rank < count; rank += 1) {
    const layer = page.locator("[data-layer]").nth(rank);
    const what = (await layer.innerText()).trim();
    await layer.getByRole("button").first().click();
    const panel = page.locator("[data-element-panel]");
    await until(async () => (await layer.getAttribute("class"))?.includes("chosen"), `${what} to be chosen`);
    await panel.locator("input, textarea, select").first().waitFor();
    wrong.push(...between(await tabbed(page, panel)).map((found) => `${what}: ${found}`));
  }
  await page.locator("[data-slide-item]").nth(1).click();
  const slide = page.locator("[data-slide-panel]");
  await slide.waitFor();
  wrong.push(...between(await tabbed(page, slide)).map((found) => `slide: ${found}`));
  assert.deepEqual(wrong, []);
  await page.close();
});

test("Tab in the find bar goes from the words to what replaces them", async () => {
  const { page } = await rig.open(1);
  await page.locator("svg.overlay").first().waitFor();
  await page.keyboard.press("Control+f");
  const bar = page.getByRole("search");
  await bar.waitFor();
  const all = await tabbed(page, bar);
  assert.deepEqual(all.filter((one) => one.kind === "field").map((one) => one.name), ["Find", "Replace with"]);
  assert.equal(all[1].name, "Replace with", "nothing between them");
  await page.close();
});

test("no button that removes something sits between the fields of a layout, of a theme or of the PDF box", async () => {
  const { page } = await rig.open(1);
  const wrong = [];
  await page.getByRole("menuitem", { name: "Slide", exact: true }).click();
  await page.locator("[data-menu-command=editLayouts]").click();
  for (const [kind, name] of [["Layout", "Title slide"], ["Theme", "Ocean"]]) {
    await page.locator(`[data-design-item="${kind}:${name}"]`).click();
    const panel = page.locator(`[data-design-panel="${name}"]`);
    await panel.locator("input, textarea, select").first().waitFor();
    const all = await tabbed(page, panel);
    assert.ok(all.some((one) => one.kind === "field"), `the ${kind} has fields`);
    wrong.push(...between(all).map((found) => `${kind}: ${found}`));
  }
  await page.keyboard.press("Control+Shift+E");
  const box = page.locator("[data-pdf-dialog]");
  await box.locator(".body:not([inert])").waitFor();
  wrong.push(...between(await tabbed(page, box)).map((found) => `PDF: ${found}`));
  assert.deepEqual(wrong, []);
  await page.close();
});
