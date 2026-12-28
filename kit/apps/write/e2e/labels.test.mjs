// decker Write from end to end: the label of an equation, and what refers to it.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { atEndOfMethod, save, savedMatching } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const TEXT = "# Method\n\nWords.\n\n![A long tank.](t.png){#fig:basin}\n\nSee.\n";

/** Adds a formula after the heading "Method"; its panel has the keyboard. */
async function addFormula(page, source) {
  await atEndOfMethod(page);
  await page.keyboard.press("Control+Shift+m");
  const field = page.getByLabel("Typst math");
  await until(() => field.evaluate((element) => element === document.activeElement).catch(() => false), "the formula's field");
  await page.keyboard.type(source);
}

/** The words of the field that has the keyboard. */
const focused = (page) => page.evaluate(() => document.activeElement?.closest("label")?.querySelector("span")?.textContent ?? "");

test("a label is suggested in gray, typed after the formula, and changed with its cross-references", async () => {
  const { page, file } = await rig.open(TEXT);
  const label = page.getByLabel("Label", { exact: true });
  await addFormula(page, "E = m c^2");
  await until(async () => (await label.getAttribute("placeholder")) === "eq:E", "the suggestion");
  // Nothing is written for a suggestion.
  await page.keyboard.press("Tab");
  assert.equal(await focused(page), "Label");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\$\$ E = m c\^2 \$\$\n/);

  await label.fill("eq:energy");
  await page.keyboard.press("Enter");
  await savedMatching(page, file, /\{#eq:energy\}/);
  const equation = await page.locator(".selected").first().boundingBox();
  // The keyboard is back in the page. The equation is found by its number.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Home");
  await page.keyboard.type("By @1");
  const offers = page.getByRole("listbox", { name: "Citations and cross-references" }).getByRole("option");
  await until(async () => (await offers.count()) > 0, "the offers");
  const shown = await offers.allInnerTexts();
  assert.ok(shown.some((text) => /eq:energy\s+Equation 1: E = m c\^2/.test(text)), shown.join("|"));
  await offers.filter({ hasText: "eq:energy" }).click();
  await page.keyboard.type(". ");
  // And the figure by a word of its caption.
  await page.keyboard.type("In @long");
  await until(async () => (await offers.count()) === 1, "the figure");
  assert.match(await offers.first().innerText(), /fig:basin\s+Figure 1: A long tank\./);
  await page.keyboard.press("Enter");
  await page.keyboard.type(". ");
  await savedMatching(page, file, /By @eq:energy\.\sIn @fig:basin\.\sWords\./);

  // The label changes, and the cross-reference with it, in one step.
  await page.mouse.click(equation.x + equation.width / 2, equation.y + equation.height / 2);
  await label.waitFor();
  await label.fill("eq:rest");
  await label.press("Enter");
  await savedMatching(page, file, /\{#eq:rest\}[\s\S]*By @eq:rest\./);
  await page.keyboard.press("Control+z");
  await savedMatching(page, file, /\{#eq:energy\}[\s\S]*By @eq:energy\./);
  await page.close();
});

test("a label that cannot be used is refused with the reason, and the field shows the one there is", async () => {
  const { page, file } = await rig.open(TEXT);
  const label = page.getByLabel("Label", { exact: true });
  await addFormula(page, "a = b");
  await label.fill("eq:one");
  await label.press("Tab");
  await savedMatching(page, file, /\{#eq:one\}/);
  const said = page.getByRole("alert");
  for (const [typed, reason] of [
    ["eq a", 'Could not change the label: "eq a" has a space. Use letters, digits and : . _ - only.'],
    ["fig:basin", 'Could not change the label: another figure is labeled "fig:basin". Choose another label.'],
    ["fig:basin", 'Could not change the label: another figure is labeled "fig:basin". Choose another label.'],
  ]) {
    await label.fill(typed);
    await label.press("Tab");
    await until(async () => (await said.allInnerTexts()).some((text) => text.includes(reason)), reason);
    await until(async () => (await label.inputValue()) === "eq:one", "the label there is");
  }
  await page.close();
});

test("a figure is found by its kind and words of its caption, and a paper by words of its title", async () => {
  const bib = "@article{orb21, title = {Foam in long tanks}, author = {Orbach, Lena}, year = 2021}\n@article{poe20, title = {Rain}, author = {Poe, Bo}, year = 2020}\n";
  const text = '+++\nbibliography = ["refs.bib"]\n+++\n\n# Method\n\n![The tray seen from above, with its foam.](tray.svg)\n\nWords.\n';
  const { page, file } = await rig.open(text, { "refs.bib": bib });
  await page.getByRole("button", { name: "Method", exact: true }).click();
  await page.keyboard.press("Control+End");
  const offers = page.getByRole("listbox", { name: "Citations and cross-references" }).getByRole("option");
  await page.keyboard.type(" In @fig:foam");
  await until(async () => (await offers.count()) === 1, "the figure");
  assert.match(await offers.first().innerText(), /fig:tray-seen\s+Figure 1: The tray seen/);
  await page.keyboard.press("Enter");
  await page.keyboard.type(" by @orbach foam");
  await until(async () => (await offers.count()) === 1, "the paper");
  await page.keyboard.press("Enter");
  await savedMatching(page, file, /In @fig:tray-seen by \[@orb21\]/);
  // What is not there is said, without a word of papers for a figure; a space leaves the text.
  await page.keyboard.type(" and @fig:zz");
  await page.getByText("No match for “fig:zz”. Type a word of its caption").waitFor();
  await page.keyboard.type(" left");
  await page.getByText("No match for").waitFor({ state: "detached" });
  await page.close();
});
