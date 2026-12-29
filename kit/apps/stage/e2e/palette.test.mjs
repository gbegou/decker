// The command palette of decker Stage, opened on a slow machine: the keys pressed right after its
// shortcut are for it, and the command chosen acts on what is selected by then.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { slowly } from "../../ui/e2e/fields.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

for (const first of [[], ["Tab"]]) {
  test(`${[...first, "Enter"].join(" and ")} pressed right after the palette's shortcut and a name are not lost`, async () => {
    const { page } = await rig.open(1, slowly);
    await page.locator("svg.overlay").first().waitFor();
    const slides = page.locator("[data-slide-item]");
    const before = await slides.count();
    // The window has not heard yet of what is selected as the presentation opens.
    for (const key of ["Control+Shift+P", ...first]) await page.keyboard.press(key);
    await page.keyboard.type("duplicate slide");
    await page.keyboard.press("Enter");
    await until(async () => (await slides.count()) === before + 1, "the copy of the slide");
    assert.equal(await page.getByRole("dialog").count(), 0, "the palette is closed");
    await page.close();
  });
}
