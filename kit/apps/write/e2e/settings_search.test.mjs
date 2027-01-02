// The command search finds every setting of the panel Document and layout by the name the panel gives it: each label
// that the panel shows is read and searched, in English and in French, so that a new setting cannot be missed.

import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { lateCalls } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";
import { menu } from "./steps.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig.stop());

/** A document where every group of the panel has something to show: two sides, a tag, an edition. */
const TEXT = '+++\ntitle = "Tides"\n\n[layout.page]\ntwo_sided = true\n\n[editions.key]\nwith = ["teacher"]\n+++\n\n# One\n\n::: {only="teacher"}\nA secret.\n:::\n';

/** The labels the panel shows now: of its fields, and of its groups. Those of one edition or one tag are not settings. */
const labels = (panel) =>
  panel.evaluate((panel) => {
    const named = [...panel.querySelectorAll("legend, label > span:first-child, label.check > span")];
    const own = named.filter((one) => one.tagName === "LEGEND" || !one.closest("[data-field=editions], [data-field=tags]"));
    return own.map((one) => one.innerText.trim());
  });

for (const [language, view] of [["en", "View"], ["fr", "Affichage"]]) {
  test(`every label of the panel is found by the command search (${language})`, async () => {
    await writeFile(join(rig.settingsFolder, "settings.toml"), `language = "${language}"\n`);
    const { page } = await rig.open(TEXT);
    await menu(page, view, "toggleDocument");
    const panel = page.locator(".pane.whole");
    await panel.locator("[data-group]").first().waitFor();
    const folded = panel.locator(".fold[aria-expanded=false]");
    for (let left = await folded.count(); left > 0; left--) {
      await folded.first().click();
      await until(async () => (await folded.count()) === left - 1, "a group to open");
    }
    const all = new Set(await labels(panel));
    // What only a kind has: its name, its plural.
    await panel.locator("[data-field=captions-kind]").selectOption("figure");
    await panel.locator('[data-field="captions.kinds.figure.plural_name"]').waitFor();
    for (const label of await labels(panel)) all.add(label);
    assert.ok(all.size > 75, `only ${all.size} labels were read: ${[...all].join(", ")}`);

    await page.keyboard.press("Control+Shift+P");
    const list = page.locator(".palette");
    const missed = [];
    for (const label of all) {
      await list.locator("input").fill(label);
      const names = await list.locator("li > span").evaluateAll((spans) => spans.map((span) => span.firstChild.textContent));
      if (!names.includes(label)) missed.push(label);
    }
    assert.deepEqual(missed, [], "labels that the search does not find");
    await page.close();
  });
}

test("a setting found opens its group and has the keyboard, that of a kind included", async () => {
  await writeFile(join(rig.settingsFolder, "settings.toml"), "");
  const { page } = await rig.open(TEXT);
  for (const [typed, field] of [
    ["section number format", "headings.numbering"],
    ["title page", "page.title_page"],
    ["first letter", "references.capitals"],
    ["short plural", "captions.kinds.figure.short_plural_name"],
    ["chapter headings", "headings.chapters"],
  ]) {
    await page.keyboard.press("Control+Shift+P");
    await page.locator(".palette input").fill(typed);
    await page.keyboard.press("Enter");
    const here = () => page.evaluate(() => document.activeElement?.getAttribute("data-field"));
    await until(async () => (await here()) === field, `${typed} to have the keyboard`);
  }
  // A command is still before the settings whose name has the word.
  await page.keyboard.press("Control+Shift+P");
  await page.locator(".palette input").fill("pdf");
  assert.match(await page.locator(".palette li").first().innerText(), /Export as PDF/);
  await page.close();
});

test("a field that shows late has the keyboard once it is there, and what was typed meanwhile", async () => {
  await writeFile(join(rig.settingsFolder, "settings.toml"), "");
  // The fields of a kind are drawn from the examples, which the session gives later than the layout on a slow machine.
  const { page } = await rig.open(TEXT, undefined, { prepare: (page) => lateCalls(page, "KindSamples", 1500) });
  for (const [typed, field] of [
    ["short plural", "captions.kinds.figure.short_plural_name"],
    ["options for", "captions-kind"],
  ]) {
    await page.keyboard.press("Control+Shift+P");
    await page.locator(".palette input").fill(typed);
    await page.keyboard.press("Enter");
    if (typed === "short plural") await page.keyboard.type("Figs");
    const here = () => page.evaluate(() => document.activeElement?.getAttribute("data-field"));
    await until(async () => (await here()) === field, `${typed} to have the keyboard`);
    if (typed === "short plural") await until(async () => (await page.locator(`[data-field="${field}"]`).inputValue()) === "Figs", "the letters in it");
    // The panel is made again, and asks for its examples again.
    await page.locator("[data-pane=whole] [data-close-panel]").click();
  }
  await page.close();
});
