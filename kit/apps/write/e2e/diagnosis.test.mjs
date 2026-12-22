// decker Write: what a person can do when something goes wrong (ui/e2e/diagnosis.mjs).

import { rm, writeFile } from "node:fs/promises";
import { after, before } from "node:test";
import { diagnosisTests } from "../../ui/e2e/diagnosis.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The folder of the last document opened. */
let folder;

diagnosisTests({
  rig: () => rig,
  until,
  async open(prepare) {
    const opened = await rig.open("One word.\n", {}, { prepare });
    folder = opened.folder;
    await opened.page.locator(".caret").waitFor();
    return opened.page;
  },
  type: (page, text) => page.keyboard.type(text),
  idleKey: "F9",
  async fail(page) {
    // A file in the place of the document's folder: nothing can be written there.
    await page.keyboard.type("x");
    await page.locator("[data-status=saved].modified").waitFor();
    await rm(folder, { recursive: true, force: true });
    await writeFile(folder, "");
    await page.keyboard.press("Control+s");
    return "Save";
  },
});
