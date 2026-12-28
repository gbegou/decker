// Tab in the panels, the forms and the bars of decker Write: the fields first, in the order they are
// filled in, and what removes something after them.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { between, tabbed } from "../../ui/e2e/tab_order.mjs";
import { start, until } from "./harness.mjs";
import { menu, savedMatching } from "./steps.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

const AUTHORS = `+++
title = "Waves in tanks"
bibliography = ["refs.bib"]

[[authors]]
name = "Ana Lopes"

[[authors]]
name = "Ben Roe"
email = "ben@b.org"
+++

# Method

Waves of a tank.
`;

const BIB = '@article{airy1841,\n  author = {Airy, George},\n  title = {Tides},\n  year = {1841},\n  keywords = {tides, waves},\n}\n';

const names = (all, kind = "field") => all.filter((one) => one.kind === kind).map((one) => one.name);

test("Tab goes from an author's name to the address and the institutions, then to what removes the author", async () => {
  const { page, file } = await rig.open(AUTHORS.replace('bibliography = ["refs.bib"]\n', ""));
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  await panel.locator("[data-author-name]").first().waitFor();
  assert.deepEqual(between(await tabbed(page, panel)), []);

  await panel.locator("[data-author-name]").first().focus();
  await page.keyboard.press("Tab");
  await page.keyboard.type("ana@b.org");
  await page.keyboard.press("Tab");
  await page.keyboard.type("Port Invented");
  await page.keyboard.press("Tab");
  await savedMatching(page, file, /name = "Ana Lopes"[\s\S]*email = "ana@b\.org"/);

  // Removing an author who has a name says so, and can be undone.
  await panel.getByRole("button", { name: "Remove author" }).first().click();
  await page.locator("[data-told]").filter({ hasText: "Author removed: Ana Lopes." }).waitFor();
  await until(async () => (await panel.locator("[data-author-name]").count()) === 1, "one author");
  await menu(page, "Edit", "undo");
  await until(async () => (await panel.locator("[data-author-name]").count()) === 2, "both authors");
  assert.equal(await panel.getByLabel("Author email").first().inputValue(), "ana@b.org");
  await page.close();
});

test("Tab in the find bar goes from the words to what replaces them, also when the title has them", async () => {
  const { page, file } = await rig.open(AUTHORS.replace('bibliography = ["refs.bib"]\n', ""));
  await page.keyboard.press("Control+f");
  const bar = page.getByRole("search");
  await page.keyboard.type("in tanks");
  await bar.locator("[data-find=title-block]").waitFor();
  await page.keyboard.press("Tab");
  await page.keyboard.type("in long tanks");
  assert.equal(await bar.getByRole("textbox", { name: "Replace with" }).inputValue(), "in long tanks");
  await bar.getByRole("button", { name: "Replace in title block" }).click();
  await savedMatching(page, file, /title = "Waves in long tanks"/);
  assert.deepEqual(names(await tabbed(page, bar)).slice(0, 2), ["Find", "Replace with"]);
  await page.close();
});

/** The blocks with a panel: what each is, its text, the key from the heading above to it. */
const BLOCKS = [
  ["figure", "![A tank.](tank.svg)", "ArrowDown"],
  ["table", "| a | b |\n|---|---|\n| 1 | 2 |\n\nTable: Numbers.", "ArrowDown"],
  ["equation", "$$ a = b $$", "ArrowRight"],
];

test("no button that removes something sits between the fields of the panels of a block", async () => {
  const wrong = [];
  for (const [kind, block, key] of BLOCKS) {
    const { page } = await rig.open(`# Method\n\n${block}\n`);
    await page.getByRole("button", { name: "Method", exact: true }).click();
    await page.keyboard.press("End");
    await page.keyboard.press(key);
    await page.keyboard.press("F4");
    const panel = page.locator("[data-pane=inspector]");
    await panel.locator("input, textarea, select").first().waitFor();
    const all = await tabbed(page, panel);
    assert.ok(names(all).length > 0, `the ${kind} has fields`);
    wrong.push(...between(all).map((what) => `${kind}: ${what}`));
    await page.close();
  }
  assert.deepEqual(wrong, []);
});

test("no button that removes something sits between the fields of an entry or of a notation", async () => {
  const { page } = await rig.open(AUTHORS, { "refs.bib": BIB }, {});
  await menu(page, "View", "toggleBibliography");
  const entries = page.getByRole("region", { name: "Bibliography" });
  await entries.getByRole("button", { name: "New entry" }).click();
  const entry = entries.getByRole("form", { name: "New entry" });
  const word = entry.getByRole("textbox", { name: "Add keyword" });
  await word.fill("tides");
  await word.press("Enter");
  await entry.getByRole("button", { name: "Remove keyword tides" }).waitFor();
  const all = await tabbed(page, entry);
  assert.deepEqual(between(all), []);
  assert.deepEqual(names(all, "removes"), [], "a keyword is taken away with Backspace");

  await menu(page, "View", "toggleNotations");
  const notations = page.getByRole("region", { name: "Notations" });
  await notations.getByRole("button", { name: "New notation" }).click();
  assert.deepEqual(between(await tabbed(page, notations.getByRole("form", { name: "New notation" }))), []);
  await page.close();
});

test("no button that removes something sits between the fields of the PDF box", async () => {
  const { page } = await rig.open(AUTHORS, { "refs.bib": BIB });
  await page.keyboard.press("Control+Shift+E");
  const box = page.locator("[data-pdf-dialog]");
  await box.locator(".body:not([inert])").waitFor();
  const all = await tabbed(page, box);
  assert.ok(names(all).length > 1, "it has fields");
  assert.deepEqual(between(all), []);
  await page.close();
});
