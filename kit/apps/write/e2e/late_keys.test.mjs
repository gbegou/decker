// Home, End and the arrows up and down in decker Write, pressed before the pages show the letters
// typed just before: they go where they would have gone on pages with those letters.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { BY_LINES, atOnce, keepsBack, typesAndPresses } from "../../ui/e2e/page.mjs";
import { start } from "./harness.mjs";
import { atEndOfMethod, caretAtRest, save, savedMatching } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Opens a document at the end of its second title, whose window can keep back what it asks. */
async function atMethod(text) {
  const opened = await rig.open(text, {}, { prepare: keepsBack });
  await atEndOfMethod(opened.page);
  await caretAtRest(opened.page);
  return opened;
}

test("a key that goes by lines waits for the letters typed before it, and nothing overtakes it", async () => {
  const text = "# Introduction\n\nThe first paragraph.\n\n## Method\n\nThe second paragraph.\n\nThe third one.\n";
  for (const all of BY_LINES) {
    const [slow, fast] = [await atMethod(text), await atMethod(text)];
    for (const { page } of [slow, fast]) await typesAndPresses(page, ["ArrowDown", "End"], () => caretAtRest(page));
    await caretAtRest(fast.page);
    await typesAndPresses(slow.page, all, () => caretAtRest(slow.page));
    await atOnce(fast.page, () => typesAndPresses(fast.page, all));
    for (const { page } of [slow, fast]) await save(page);
    assert.equal(await readFile(fast.file, "utf8"), await readFile(slow.file, "utf8"), JSON.stringify(all));
    for (const { page } of [slow, fast]) await page.close();
  }
});

test("the caption of a table is left and come back to at once", async () => {
  const { page, file } = await atMethod("# Method\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n: Load\n\nAfter.\n");
  // Down in the caption, which is above the table.
  await typesAndPresses(page, ["ArrowDown", "End"], () => caretAtRest(page));
  await caretAtRest(page);
  await atOnce(page, () => typesAndPresses(page, ["s", "ArrowDown", "ArrowUp", "End", " tried."]));
  await savedMatching(page, file, /^: Loads tried\./m);
  await page.close();
});
