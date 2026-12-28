// decker Write from end to end: what the find bar does to the text, and what is typed after it.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { SEEN, slowly } from "../../ui/e2e/fields.mjs";
import { start, until } from "./harness.mjs";
import { savedMatching } from "./steps.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

const TEXT = "# Method\n\nFoam of seven thicknesses, all cut from one block.\n\nThe end.\n";

/** Finds the words, goes to them and puts others there with the keys alone. */
async function replaced(page, wait) {
  await page.keyboard.press("Control+f");
  await page.keyboard.type("of seven thicknesses");
  await page.locator("[data-find=count]").filter({ hasText: "1 result" }).waitFor();
  await page.keyboard.press("Tab");
  await page.keyboard.type("of four thicknesses");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(wait);
  await page.keyboard.press("Enter");
  await page.locator("[data-find=count]").filter({ hasText: "No results" }).waitFor();
  await page.waitForTimeout(wait);
}

for (const late of [false, true]) {
  test(`what is typed after a replacement goes after it, and takes nothing away${late ? ", with late answers" : ""}`, async () => {
    const { page, file } = await rig.open(TEXT);
    if (late) await slowly(page);
    await replaced(page, late ? SEEN : 300);
    await page.keyboard.press("Escape");
    await page.keyboard.type("QQQ");
    await savedMatching(page, file, /Foam of four thicknessesQQQ, all cut from one block\./);
    await page.close();
  });
}

test("what is typed after all are replaced takes nothing away", async () => {
  const { page, file } = await rig.open(TEXT);
  await page.keyboard.press("Control+f");
  await page.keyboard.type("of seven thicknesses");
  await page.locator("[data-find=count]").filter({ hasText: "1 result" }).waitFor();
  await page.keyboard.press("Enter");
  await page.locator("[data-find=count]").filter({ hasText: "1 of 1" }).waitFor();
  await page.waitForTimeout(300);
  await page.keyboard.press("Tab");
  await page.keyboard.type("of four thicknesses");
  await page.getByRole("button", { name: "Replace all", exact: true }).click();
  await page.locator("[data-find=count]").filter({ hasText: "No results" }).waitFor();
  await page.keyboard.press("Escape");
  await page.keyboard.type("QQQ");
  await savedMatching(page, file, /Foam (QQQ)?of four thicknesses(QQQ)?, all cut from one block\./);
  await page.close();
});
