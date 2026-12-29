// The notations of a presentation in decker Stage: the same manager as Write's, in a window of its own
// or beside the slide, what it inserts, a new name that goes in the formulas, and the list of symbols.
//
// A browser page stands for a window of the app (the Tauri side is in the smoke test).

import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { firstSheet } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The text of a file of the folder, or nothing when it is not there. */
const read = (folder, name) => readFile(join(folder, name), "utf8").catch(() => "");

/** Picks a command in a menu of the menu bar, named by its id. */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** Opens the manager in its window. */
async function manager(page) {
  const [popup] = await Promise.all([page.waitForEvent("popup"), menu(page, "View", "toggleNotations")]);
  popup.on("pageerror", (error) => {
    throw error;
  });
  const panel = popup.getByRole("region", { name: "Notations" });
  await panel.waitFor();
  return { popup, panel };
}

/** Saves until the file says something. */
async function says(page, file, pattern) {
  await until(async () => {
    await page.keyboard.press("Control+s");
    return pattern.test(await readFile(file, "utf8"));
  }, `${pattern} in the file`);
}

test("a notation made in the manager goes on the slide, and its new name in the formula", async () => {
  const { page, file, folder } = await rig.open();
  const { panel } = await manager(page);
  await panel.getByRole("button", { name: "New notation" }).click();
  const form = panel.getByRole("form", { name: "New notation" });
  await form.getByLabel("Name", { exact: true }).fill("swell");
  await form.getByLabel("Typst symbol").fill("bold(s)");
  await form.getByLabel("Meaning", { exact: true }).fill("Swell height");
  await form.getByRole("button", { name: "Save" }).click();
  const entry = panel.getByRole("article", { name: "swell", exact: true });
  await entry.waitFor();
  assert.match(await read(folder, "notations.toml"), /\[notations\.swell\]/);

  // Nothing is typed in: the notation comes in a formula of its own.
  await entry.getByRole("button", { name: "Insert" }).click();
  await until(async () => (await entry.innerText()).includes("1 use"), "the use to be counted in the window");
  await says(page, file, /type = "formula"\nrect = .*\nsource = "swell"/);
  assert.equal(await page.locator("aside.right button.error").count(), 0);

  await entry.getByRole("button", { name: "Rename" }).click();
  await panel.getByLabel("New name").fill("surge");
  await panel.getByRole("form", { name: "Rename" }).getByRole("button", { name: "Rename" }).click();
  await panel.getByRole("article", { name: "surge", exact: true }).waitFor();
  await says(page, file, /source = "surge"/);
  // One step of undo has the file and the formula.
  await page.bringToFront();
  await page.keyboard.press("Control+z");
  await says(page, file, /source = "swell"/);
  await until(async () => (await read(folder, "notations.toml")).includes("[notations.swell]"), "the old name in the file");
  await page.close();
});

test("a name that only the library has is added from there", async () => {
  const library = join(rig.settingsFolder, "my-notations.toml");
  await writeFile(library, "[notations.celerity]\nsymbol = 'c'\ndescription = 'Wave speed'\nunits = 'm/s'\n");
  await writeFile(join(rig.settingsFolder, "settings.toml"), `notations_library = ${JSON.stringify(library)}\n`);
  const { page, file, folder } = await rig.open(1, undefined, (text) => text.replace("F = G (m_1 m_2) / r^2", "celerity = 3"));
  await page.getByText("No notation is named celerity").first().waitFor();
  const { panel } = await manager(page);
  await panel.getByRole("button", { name: "Add missing from library (1)" }).click();
  await until(async () => (await read(folder, "notations.toml")).includes("[notations.celerity]"), "the notation in the file");
  await until(async () => (await page.getByText("No notation is named celerity").count()) === 0, "no problem");

  // The list of symbols has what the formulas use, and what it means.
  await page.bringToFront();
  const slide = await firstSheet(page.locator("main"));
  await menu(page, "Slide", "newSymbolsSlide");
  await until(async () => (await firstSheet(page.locator("main"))) !== slide, "the new slide");
  await says(page, file, /^format = 6$/m);
  await says(page, file, /type = "symbols"/);
  await page.close();
});

test("the manager is put beside the slide and back in its window, and closes with the presentation", async () => {
  const { page } = await rig.open();
  const { popup } = await manager(page);
  const closed = popup.waitForEvent("close");
  await popup.getByRole("button", { name: "Dock" }).click();
  await closed;
  const docked = page.getByRole("region", { name: "Notations" });
  await docked.waitFor();
  await docked.getByRole("article", { name: "velocity" }).waitFor();
  const [second] = await Promise.all([page.waitForEvent("popup"), docked.getByRole("button", { name: "Undock" }).click()]);
  await second.getByRole("region", { name: "Notations" }).waitFor();
  await docked.waitFor({ state: "detached" });
  const gone = second.waitForEvent("close");
  await menu(page, "File", "closeFile");
  await gone;
  await page.close();
});
