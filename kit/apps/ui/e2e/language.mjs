// The interface in French, the same tests for decker Write and decker Stage.
//
// `app`: the `rig` once it is started, and `open`, which opens something in a new page made ready by a function.

import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { test } from "node:test";

/** The translations as the window gets them, without the one of a text: a contributor has not come to it yet. */
const without = (translation) => (page) =>
  page.route(/\/fr-[\w-]+\.js$/, async (route) => {
    const answer = await route.fetch();
    const body = await answer.text();
    assert.ok(body.includes(`"${translation}"`) || body.includes(`\\"${translation}\\"`), `the file has “${translation}”`);
    await route.fulfill({ response: answer, body: body.replaceAll(`msgstr "${translation}"`, 'msgstr ""').replaceAll(`msgstr \\"${translation}\\"`, 'msgstr \\"\\"') });
  });

/** A line of the menus; the name of a command is followed by its shortcut. */
const menu = (page, name) => page.getByRole("menuitem", { name: new RegExp(`^${name}(?:\\s*Ctrl.*)?$`) });

export function languageTests(app) {
  const settings = () => join(app.rig().settingsFolder, "settings.toml");
  const inFrench = () => writeFile(settings(), 'language = "fr"\n');

  test("the language is chosen in the settings, changes at once, and is kept for the other programs", async () => {
    const page = await app.open();
    await page.keyboard.press("Control+Comma");
    await page.getByLabel(/^Interface language/).selectOption("fr");
    await page.getByRole("dialog", { name: "Paramètres" }).getByRole("button", { name: "Appliquer" }).click();
    await menu(page, "Fichier").waitFor();
    assert.equal(await page.evaluate(() => document.documentElement.lang), "fr");
    await page.waitForTimeout(200);
    assert.match(await readFile(settings(), "utf8"), /language = "fr"/);
    await page.close();
  });

  test("a new window takes the language another program was given, with its menus and their commands", async () => {
    await inFrench();
    const page = await app.open();
    await menu(page, "Fichier").click();
    await menu(page, "Exporter en PDF…").waitFor();
    for (const name of ["Édition", "Insertion", "Affichage", "Aide"]) assert.equal(await menu(page, name).count(), 1, name);
    await page.close();
  });

  test("a text with no translation yet is in English among the French", async () => {
    await inFrench();
    const page = await app.open(without("Exporter en PDF…"));
    await menu(page, "Fichier").click();
    await menu(page, "Export as PDF…").waitFor();
    assert.equal(await menu(page, "Enregistrer").count(), 1);
    await page.close();
  });
}
