// decker Stage from end to end: what can be read. In both themes, on a large screen, nothing the
// window shows around the slides has less contrast than WCAG AA asks for.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { weakOf } from "../../looks/contrast.mjs";
import { start } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

for (const colorScheme of ["light", "dark"]) {
  test(`every word and every button can be read in the ${colorScheme} theme`, async () => {
    const { page } = await rig.open();
    await page.emulateMedia({ colorScheme });
    await page.setViewportSize({ width: 1920, height: 1080 });
    // The list of the elements, with its locks and its eyes.
    const lock = page.locator("[data-pane=inspector] label:has(svg)").first();
    await lock.scrollIntoViewIfNeeded();
    assert.deepEqual(await weakOf(page), []);
    await page.close();
  });
}
