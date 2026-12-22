// decker Stage: what a person can do when something goes wrong (ui/e2e/diagnosis.mjs).

import { rm, writeFile } from "node:fs/promises";
import { after, before } from "node:test";
import { diagnosisTests } from "../../ui/e2e/diagnosis.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The folder of the last presentation opened. */
let folder;

/** Types a text in a new text box. */
async function type(page, text) {
  await page.locator("[data-command=insertTextBox]").click();
  await page.locator("[data-editing]").waitFor();
  await page.keyboard.type(text);
}

diagnosisTests({
  rig: () => rig,
  until,
  async open(prepare) {
    const opened = await rig.open(1, prepare);
    folder = opened.folder;
    return opened.page;
  },
  type,
  idleKey: "F9",
  async fail(page) {
    // A file in the place of the presentation's folder: nothing can be written there.
    await type(page, "x");
    await page.locator("[data-status=saved].modified").waitFor();
    await rm(folder, { recursive: true, force: true });
    await writeFile(folder, "");
    await page.keyboard.press("Control+s");
    return "Save";
  },
});
