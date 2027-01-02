// decker Stage from end to end: a macro of the person's own folder adds a slide to the
// presentation from the Macros menu, and one undo takes it away. On a computer without Python, a notice says that macros
// need one, and a macro that is run asks. How decker's own is got is in kit/apps/write/e2e/pythons.test.mjs.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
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

test("Ctrl+S while a macro asks something saves once it has ended, and the message goes", async () => {
  const macros = join(rig.settingsFolder, "macros");
  await mkdir(macros, { recursive: true });
  await writeFile(
    join(macros, "ask_first.py"),
    '"""Ask first"""\nimport decker_kit as decker\nfrom decker_kit import fields\n\nsaid = decker.ask("Tide", place=fields.Text("Place", "Brest"))\nslide = decker.current().add_slide(layout="Title slide")\nslide.placeholder("title").text = f"High water at {said.place}"\n',
  );
  const { page, folder } = await rig.open();
  await until(async () => (await slides(page)).length === 3, "three slides");
  await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
  await page.locator('[data-menu-entry="Ask first"]').click();
  const form = page.locator("[data-macro-asks]");
  await form.waitFor();
  await page.keyboard.press("Control+s");
  const waits = page.locator("[data-question=save-waits]");
  assert.match(await waits.innerText(), /will be saved when the macro Ask first ends/);
  await form.getByRole("button", { name: "Continue" }).click();
  await waits.waitFor({ state: "detached" });
  await page.locator("[data-status=saved]", { hasText: /^\s*Saved/ }).waitFor();
  assert.match(await readFile(join(folder, "presentation.toml"), "utf8"), /High water at Brest/);
  await page.close();
});

test("without a Python, a notice says so until it is put off, and a macro that is run asks", async () => {
  const none = await start({ env: { DECKER_PYTHON: "", DECKER_OWN_PYTHON: "", DECKER_NO_OTHER_PYTHON: "1" } });
  try {
    const macros = join(none.settingsFolder, "macros");
    await mkdir(macros, { recursive: true });
    await writeFile(join(macros, "hello.py"), '"""Say hello"""\nprint("hello")\n');
    const { page } = await none.open();
    const notice = page.locator("[data-python-notice]");
    await notice.getByText("Macros need Python").waitFor();
    assert.equal(await page.locator("[data-status=python]").innerText(), "No Python");
    assert.equal(await page.getByRole("dialog").count(), 0);
    await notice.locator("[data-answer=later]").click();
    await notice.waitFor({ state: "detached" });

    const question = page.getByRole("dialog", { name: "Macros need Python" });
    const run = async () => {
      await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
      await page.locator('[data-menu-entry="Say hello"]').click();
      await question.waitFor();
    };
    await run();
    await question.getByRole("button", { name: "Cancel" }).click();
    await question.waitFor({ state: "detached" });
    await run();
    await question.locator("[data-answer=choose]").click();
    const list = page.getByRole("dialog", { name: "Python interpreter" });
    await list.locator("[data-python=path]").click();
    await list.getByLabel("Path of a Python program or its folder").fill(python);
    await page.keyboard.press("Enter");
    await page.locator("[data-outcome=Done]").waitFor();
    assert.match(await page.locator(".macros").innerText(), /hello/);
  } finally {
    await none.stop();
  }
});
