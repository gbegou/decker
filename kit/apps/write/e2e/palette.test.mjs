// The command palette of decker Write, opened on a slow machine: the keys pressed right after its
// shortcut are for it, and the command chosen acts on what is selected by then.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { slowly } from "../../ui/e2e/fields.mjs";
import { start, until } from "./harness.mjs";
import { TEXT, atEndOfSecondParagraph, caretAtRest } from "./steps.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

for (const first of [[], ["Tab"]]) {
  test(`${[...first, "Enter"].join(" and ")} pressed right after the palette's shortcut and a name are not lost`, async () => {
    const { page } = await rig.open(TEXT, {}, { prepare: slowly });
    await atEndOfSecondParagraph(page);
    await caretAtRest(page);
    // The command needs words selected: the window does not know of them yet as the palette is asked for.
    for (const key of ["Shift+Home", "Control+Shift+P", ...first]) await page.keyboard.press(key);
    await page.keyboard.type("comment");
    await page.keyboard.press("Enter");
    await page.keyboard.type("Say why.");
    const written = () => page.evaluate(() => [document.activeElement?.tagName, document.activeElement?.value]);
    await until(async () => (await written())[1] === "Say why.", "the words in the field of the comment").catch(() => {});
    assert.deepEqual(await written(), ["TEXTAREA", "Say why."]);
    assert.equal(await page.getByRole("dialog").count(), 0, "the palette is closed");
    await page.close();
  });
}
