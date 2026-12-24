// decker Write from end to end: numbers that wait. A section added has none until F9, the status
// bar says so, and a click on what it says brings them up to date too.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { atEndOfMethod, menu, savedMatching } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

test("numbers wait until F9 or a click in the status bar, in a document that says so", async () => {
  const { page, file } = await rig.open("# Method\n\nWords.\n\n# End {#sec:end}\n\nSee @sec:end.\n");
  const sign = page.locator("[data-status=old-numbers]");
  const added = async (title) => {
    await atEndOfMethod(page);
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("End");
    await page.keyboard.press("Enter");
    await page.keyboard.press("Control+Alt+1");
    await page.keyboard.type(title);
  };
  // As ever: the numbers follow, and there is nothing to say.
  await page.keyboard.press("F9");
  await menu(page, "Edit", "numbersOnDemand");
  await savedMatching(page, file, /^numbers_on_demand = true$/m);
  assert.equal(await sign.count(), 0);

  await added("Middle");
  await sign.waitFor();
  assert.equal(await sign.innerText(), "Numbers out of date");
  await page.keyboard.press("F9");
  await sign.waitFor({ state: "detached" });

  await added("Again");
  await sign.click();
  await sign.waitFor({ state: "detached" });

  await added("Last");
  await sign.waitFor();
  // The numbers follow again: they are right at once.
  await menu(page, "Edit", "numbersOnDemand");
  await sign.waitFor({ state: "detached" });
  const text = await savedMatching(page, file, /# Last/);
  await until(() => !text.includes("numbers_on_demand"), "the choice to be gone");
  await page.close();
});
