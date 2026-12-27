// The elements nobody sees, outside the slides: one line in Problems, that selects them slide by slide.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

/** An element outside the slide. */
const AWAY = '\n[[slides.elements]]\ntype = "shape"\nrect = [2000.0, 10.0, 50.0, 50.0]\n';

test("elements outside the slides are one line of Problems, which selects them slide by slide", async () => {
  // Two on a new slide, one on another, after those of the sample.
  const { page } = await rig.open(1, undefined, (text) => `${text}\n[[slides]]\n${AWAY}${AWAY}\n[[slides]]\n${AWAY}`);
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator("[data-menu-command=toggleProblems]").click();
  const line = page.locator(".problems").getByRole("button").filter({ hasText: "outside the slide" });
  await line.waitFor();
  assert.equal(await line.count(), 1);
  assert.match(await line.innerText(), /3 elements outside the slide are not seen\./);

  const items = page.locator("[data-slide-item]");
  const count = await items.count();
  const shown = () => page.locator("[data-slide-item].shown, [data-slide-item][aria-current=true]").first().getAttribute("data-slide-item");
  const chosen = () => page.locator("[data-layer].chosen").count();
  for (const [rank, elements] of [[count - 2, 2], [count - 1, 1], [count - 2, 2]]) {
    await line.click();
    await until(async () => (await shown()) === (await items.nth(rank).getAttribute("data-slide-item")) && (await chosen()) === elements, `slide ${rank + 1} with ${elements} selected`);
  }
  await page.close();
});
