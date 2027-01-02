// decker Write from end to end: macros. A Python macro of the person's own folder is run from
// the Macros menu and changes the document, and one undo takes the whole run back; a macro that
// fails leaves the document as it was and the panel shows the Python error and says so; a
// macro that comes with the document asks once before it runs.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu, save, TEXT } from "./steps.mjs";

/** The Python of this computer: a macro would ask which one first. */
const python = execFileSync(process.platform === "win32" ? "python" : "python3", ["-c", "import sys; print(sys.executable)"], { encoding: "utf8" }).trim();

let rig;
before(async () => {
  rig = await start();
  await writeFile(join(rig.settingsFolder, "settings.toml"), `python = ${JSON.stringify(python)}\n`);
});
after(() => rig.stop());

/** Puts a macro in a folder of macros. */
async function put(folder, file, text) {
  await mkdir(folder, { recursive: true });
  await writeFile(join(folder, file), text);
}

/** Runs the macro of this name from the Macros menu. */
async function run(page, name) {
  await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
  await page.locator(`[data-menu-entry="${name}"]`).click();
}

test("a macro changes the document and one undo takes it back", async () => {
  await put(
    join(rig.settingsFolder, "macros"),
    "add_line.py",
    '"""Add a line\n\nAppends a paragraph.\n"""\nimport decker_kit as decker\n\ndoc = decker.current()\ndoc.append_markdown("Added by the macro.")\nprint("done printing")\n',
  );
  const { page, file } = await rig.open(TEXT);
  await run(page, "Add a line");
  await page.locator("[data-outcome=Done]").waitFor();
  assert.match(await page.locator(".macros").innerText(), /done printing[\s\S]*/);
  assert.match(await page.locator("[data-outcome=Done]").innerText(), /Undo reverts all its changes/);
  await save(page);
  assert.match(await readFile(file, "utf8"), /Added by the macro\./);

  await menu(page, "Edit", "undo");
  await save(page);
  assert.doesNotMatch(await readFile(file, "utf8"), /Added by the macro\./);
});

test("no macro runs while a comparison hides the document", async () => {
  await put(join(rig.settingsFolder, "macros"), "wait_here.py", '"""Wait here"""\nprint("ran")\n');
  const { page } = await rig.open(TEXT);
  await menu(page, "View", "toggleVersions");
  const versions = page.getByRole("region", { name: "Versions" });
  await versions.getByRole("button", { name: "Save version" }).click();
  await until(async () => (await versions.getByRole("article").count()) === 1, "the version");
  await page.locator(".sheet img").first().click();
  await page.keyboard.type("More. ");
  await versions.getByRole("button", { name: "Compare" }).click();
  await page.getByRole("region", { name: "Comparison" }).waitFor();
  await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
  assert.equal(await page.locator('[data-menu-entry="Wait here"]').isDisabled(), true);
  await page.keyboard.press("Escape");
});

test("a failing macro leaves the document as it was and shows the error", async () => {
  await put(
    join(rig.settingsFolder, "macros"),
    "breaks.py",
    '"""Break halfway"""\nimport decker_kit as decker\n\ndoc = decker.current()\ndoc.append_markdown("Never kept.")\nraise ValueError("the figure is missing")\n',
  );
  const { page, file } = await rig.open(TEXT);
  await run(page, "Break halfway");
  await page.locator("[data-outcome=Failed]").waitFor();
  const panel = await page.locator(".macros").innerText();
  // Said once, above what Python printed; the macro's own code, which Python quotes, is another thing.
  assert.equal(panel.match(/^ValueError: the figure is missing/gm)?.length, 1, panel);
  assert.match(panel, /its changes were undone/);
  assert.match(panel, /line 6/);
  // Nothing is left to save.
  await page.locator("[data-status=saved]", { hasText: /^\s*Saved/ }).waitFor();
  await page.keyboard.press("Control+s");
  await new Promise((resolve) => setTimeout(resolve, 500));
  assert.doesNotMatch(await readFile(file, "utf8"), /Never kept/);
});

test("Ctrl+S while a macro asks something saves once it has ended, and the message goes", async () => {
  await put(
    join(rig.settingsFolder, "macros"),
    "ask_first.py",
    '"""Ask first"""\nimport decker_kit as decker\nfrom decker_kit import fields\n\nsaid = decker.ask("Tide", place=fields.Text("Place", "Brest"))\ndecker.current().append_markdown(f"High water at {said.place}.")\n',
  );
  const { page, file } = await rig.open(TEXT);
  for (const answer of ["Continue", "Cancel"]) {
    await run(page, "Ask first");
    const form = page.locator("[data-macro-asks]");
    await form.waitFor();
    await page.keyboard.press("Control+s");
    const waits = page.locator("[data-question=save-waits]");
    assert.match(await waits.innerText(), /will be saved when the macro Ask first ends/);
    await form.getByRole("button", { name: answer }).click();
    await waits.waitFor({ state: "detached" });
    await page.locator("[data-status=saved]", { hasText: /^\s*Saved/ }).waitFor();
    assert.match(await readFile(file, "utf8"), /High water at Brest/);
  }
  await page.close();
});

test("a macro that came with the document asks once before it runs", async () => {
  const { page, folder } = await rig.open(TEXT);
  await put(join(folder, "macros"), "theirs.py", '"""Theirs"""\nprint("hello from theirs")\n');
  await put(join(folder, "macros"), "others.py", '"""Another"""\nprint("the other one")\n');
  await run(page, "Theirs");
  await page.getByRole("dialog", { name: /came with this document/ }).waitFor();
  // The answer covers every macro of the folder: each can be read.
  const other = page.locator('[data-consent-file="others.py"]');
  await other.locator("summary").click();
  await other.getByText("the other one").waitFor();
  await page.locator("[data-answer=allow]").click();
  await page.locator("[data-outcome=Done]").waitFor();
  assert.match(await page.locator(".macros").innerText(), /hello from theirs/);
  // It changed nothing: there is nothing for Undo.
  assert.match(await page.locator("[data-outcome=Done]").innerText(), /with no changes/);

  // The second run does not ask again.
  await run(page, "Theirs");
  await until(async () => (await page.locator("[data-outcome=Done]").count()) > 0, "the macro to end");
  assert.equal(await page.getByRole("dialog", { name: /came with this document/ }).count(), 0);
});

test("a macro is made from the menu, listed and run; a name that is taken is said in the box, which stays", async () => {
  const { page } = await rig.open(TEXT);
  await menu(page, "Macros", "newMacro");
  const box = page.getByRole("dialog", { name: "New macro" });
  await box.getByLabel("Macro name").fill("Count the tides");
  await box.getByRole("button", { name: "Create" }).click();
  await box.waitFor({ state: "detached" });
  const listed = page.locator('[data-macro="count_the_tides.py"]');
  await listed.waitFor();
  assert.match(await readFile(join(rig.settingsFolder, "macros", "count_the_tides.py"), "utf8"), /import decker_kit as decker/);
  await listed.getByRole("button", { name: "Run" }).click();
  await page.locator("[data-outcome=Done]").waitFor();

  await menu(page, "Macros", "newMacro");
  await box.getByLabel("Macro name").fill("Count the tides");
  await box.getByRole("button", { name: "Create" }).click();
  await box.getByText(/already exists/).waitFor();
  assert.equal(await box.getByLabel("Macro name").inputValue(), "Count the tides", "the name is there to change");
  await page.keyboard.press("Escape");
  await box.waitFor({ state: "detached" });
});

test("a macro that does not end is stopped from the menu, and what it did is undone", async () => {
  await put(
    join(rig.settingsFolder, "macros"),
    "endless.py",
    '"""Never ends"""\nimport time\nimport decker_kit as decker\n\ndoc = decker.current()\ndoc.append_markdown("Half done.")\ndoc.flush()\nprint("started", flush=True)\nwhile True:\n    time.sleep(0.1)\n',
  );
  const { page, file } = await rig.open(TEXT);
  await run(page, "Never ends");
  await until(async () => /started/.test(await page.locator(".macros").innerText()), "the macro to have begun");
  await menu(page, "Macros", "stopMacro");
  await page.locator("[data-outcome=Stopped]").waitFor();
  await until(async () => (await page.locator("[data-macro-running]").count()) === 0, "the bar to go");
  // The document can be edited again, without what the macro had added.
  await page.keyboard.press("Control+End");
  await page.keyboard.type(" After.");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /After\./);
  assert.doesNotMatch(text, /Half done/);
});

test("a macro of an extension asks in the panel, can be copied, and an extension can be turned off", async () => {
  const { page, file } = await rig.open('1.  How deep?\n\n    ::: {.answer lines="3" points="2"}\n    :::\n');
  await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
  await page.locator('[data-submenu="Exams"]').click();
  await page.locator('[data-menu-entry="Marking grid"]').click();
  const form = page.locator("[data-macro-asks]");
  await form.getByLabel("For").selectOption({ label: "questions" });
  await form.getByRole("button", { name: "Continue" }).click();
  await page.locator("[data-outcome=Done]").waitFor();
  assert.match(await page.locator(".macros").innerText(), /1 question, 2 points/);
  await save(page);
  assert.match(await readFile(file, "utf8"), /\| Total \| 2 \|/);

  await page.locator('[data-extension="exams"] summary').click();
  const packed = page.locator('[data-extension="exams"] [data-macro="marking_grid.py"]');
  await packed.locator("[data-macro-copy]").click();
  await until(async () => (await page.locator('[data-macro="marking_grid.py"]').count()) === 2, "the copy to be listed");
  const copy = await readFile(join(rig.settingsFolder, "macros", "marking_grid.py"), "utf8");
  assert.match(copy, /# Copied from exams\/marking_grid\.py, version 1/);

  // Cancel ends the macro, and nothing changes.
  await packed.getByRole("button", { name: "Run" }).click();
  await form.getByRole("button", { name: "Cancel" }).click();
  await page.locator("[data-outcome=Aborted]").waitFor();

  await page.locator('[data-extension="exams"] input[type=checkbox]').uncheck();
  await until(async () => (await packed.count()) === 0, "its macros to go");
  await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
  assert.equal(await page.locator('[data-submenu="Exams"]').count(), 0);
  await page.keyboard.press("Escape");
  await page.locator('[data-extension="exams"] input[type=checkbox]').check();
  await packed.waitFor({ state: "attached" });
  // The palette runs it too.
  await page.keyboard.press("Control+Shift+p");
  await page.keyboard.type("points totals");
  await page.keyboard.press("Enter");
  await page.locator("[data-outcome=Done]").waitFor();
});

test("the macros of an extension ask once, and again when one of its files changed", async () => {
  const extension = join(rig.settingsFolder, "extensions", "tides");
  await put(extension, "extension.toml", 'id = "tides"\nname = "Tides"\nversion = "1.0.0"\n\n[[macros]]\nfile = "high.py"\n');
  await put(extension, "high.py", '"""High tide"""\nimport heights\n\nprint("high", heights.TOP)\n');
  await put(extension, "heights.py", "TOP = 7\n");
  const { page } = await rig.open(TEXT);
  const launch = async () => {
    await page.getByRole("menuitem", { name: "Macros", exact: true }).click();
    await page.locator('[data-submenu="Tides"]').click();
    await page.locator('[data-menu-entry="High tide"]').click();
  };
  const question = page.getByRole("dialog", { name: "Run a macro from the extension Tides?" });
  const said = (words) => page.locator(".macros").getByText(words).waitFor();
  const allowed = async () => {
    await question.waitFor();
    await question.locator("[data-answer=allow]").click();
    await question.waitFor({ state: "detached" });
  };
  await launch();
  await allowed();
  await said("high 7");
  await page.locator("[data-outcome=Done]").waitFor();

  // Agreed: it runs at once.
  await launch();
  await until(async () => (await page.locator("[data-outcome=Done]").count()) > 0, "the macro to end");
  assert.equal(await question.count(), 0);

  // Another file than the macro's own changed. The new file has another length on purpose:
  // Python keeps a compiled copy of `heights.py` and trusts it while the file's size and its
  // time, counted in whole seconds, are the same. A change of one digit within the second
  // would run the old copy.
  await put(extension, "heights.py", "TOP = 12\n");
  await launch();
  await allowed();
  await said("high 12");
});

test("what a macro printed keeps its height in a small window", async () => {
  await put(
    join(rig.settingsFolder, "macros"),
    "counts.py",
    '"""Count and ask"""\nimport decker_kit as decker\nfrom decker_kit import fields\n\nfor number in range(30):\n    print("line", number)\ndecker.ask("How far", fields.Number("Meters", 3))\n',
  );
  const { page } = await rig.open(TEXT);
  await page.setViewportSize({ width: 1100, height: 520 });
  await page.locator(".sheet img").first().click();
  await page.keyboard.type("More. ");
  await run(page, "Count and ask");
  await page.getByRole("button", { name: "Continue" }).waitFor();
  await page.getByRole("button", { name: "Continue" }).click();
  await page.locator("[data-outcome=Done]").waitFor();
  const { height } = await page.locator(".macros .printed").boundingBox();
  assert.ok(height > 200, `${height} pixels`);
  await page.close();
});
