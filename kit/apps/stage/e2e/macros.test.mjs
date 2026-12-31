// decker Stage from end to end: a macro of the person's own folder adds a slide to the
// presentation from the Macros menu, and one undo takes it away.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

/** The Python of this computer: a macro would ask which one first. */
const python = execFileSync(process.platform === "win32" ? "python" : "python3", ["-c", "import sys; print(sys.executable)"], { encoding: "utf8" }).trim();

let rig;
before(async () => {
  rig = await start();
  await writeFile(join(rig.settingsFolder, "settings.toml"), `python = ${JSON.stringify(python)}\n`);
});
after(() => rig.stop());

/** The ids of the slides, in the order of the sorter. */
const slides = (page) => page.locator("[data-slide-item]").evaluateAll((items) => items.map((item) => item.dataset.slideItem));

test("a macro adds a slide and one undo removes it", async () => {
  const macros = join(rig.settingsFolder, "macros");
  await mkdir(macros, { recursive: true });
  await writeFile(
    join(macros, "more.py"),
    '"""Add a slide"""\nimport decker_kit as decker\n\npres = decker.current()\nslide = pres.add_slide(layout="Title slide")\nslide.placeholder("title").text = "From a macro"\n',
  );
  const { page } = await rig.open();
  await until(async () => (await slides(page)).length === 3, "three slides");

  await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
  await page.locator('[data-menu-entry="Add a slide"]').click();
  await page.locator("[data-outcome=Done]").waitFor();
  await until(async () => (await slides(page)).length === 4, "the new slide");

  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await page.locator("[data-menu-command=undo]").click();
  await until(async () => (await slides(page)).length === 3, "the slide to be taken back");
});
