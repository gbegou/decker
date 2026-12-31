// decker Stage in another language than English.

import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { languageTests } from "../../ui/e2e/language.mjs";
import { start } from "./harness.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

languageTests({ rig: () => rig, open: async (prepare) => (await rig.open(1, prepare)).page });

test("the layouts of a new presentation have their names in French, and keep their own in the file", async () => {
  await writeFile(join(rig.settingsFolder, "settings.toml"), 'language = "fr"\n');
  const { page } = await rig.open();
  const layout = page.locator("#slide-layout");
  await layout.filter({ hasText: "Diapositive de titre" }).click();
  await page.locator('[data-layout-choice="Title and content"]').filter({ hasText: "Titre et contenu" }).click();
  await layout.filter({ hasText: "Titre et contenu" }).waitFor();
  assert.equal(await page.getByText("Title and content").count(), 0);
  await page.close();
});
