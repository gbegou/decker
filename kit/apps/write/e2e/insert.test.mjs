// What is put in a document in decker Write: formulas, citations, tables, pictures, notes.

import assert from "node:assert/strict";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { TEXT, atEndOfMethod, caretAtRest, menu, save } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

test("a formula is put in the line, written in its panel, and found again by a double click", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await page.keyboard.type(" Here ");
  await page.keyboard.press("Control+m");
  // The panel has the keyboard, with the placeholder selected: typing replaces it.
  const field = page.getByLabel("Typst math");
  await until(() => field.evaluate((element) => element === document.activeElement), "the formula field");
  await page.keyboard.type("E = m c^2");
  await page.keyboard.press("Enter");
  // Enter gives the keyboard back to the page, after the formula.
  await page.keyboard.press("ArrowRight");
  await page.keyboard.type(" holds.");
  await save(page);
  assert.match(await readFile(file, "utf8"), /Here \$E = m c\^2\$ holds\./);

  // A double click on the formula selects it, and its panel shows it again.
  // Seven steps back over " holds." put the caret just after the formula.
  for (let i = 0; i < 7; i++) await page.keyboard.press("ArrowLeft");
  const after = await caretAtRest(page);
  await until(async () => (await field.count()) === 0, "the panel to be empty: nothing is selected");
  await page.mouse.dblclick(after.x - 6, after.y + after.height / 2);
  await until(async () => (await field.count()) === 1 && (await field.inputValue()) === "E = m c^2", "the panel");
  await page.close();
});

test("an equation is added on its own line, with its number and a label", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("Control+Shift+m");
  const field = page.getByLabel("Typst math");
  await until(() => field.evaluate((element) => element === document.activeElement).catch(() => false), "the field");
  await page.keyboard.type("a^2 + b^2 = c^2");
  await page.getByLabel("Label", { exact: true }).fill("eq:pythagoras");
  await page.keyboard.press("Tab");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /## Method\n\n\$\$\s*a\^2 \+ b\^2 = c\^2\s*\$\$ ?\{#eq:pythagoras\}/);

  // Its words for a screen reader are shown, and others can take their place.
  const words = page.getByLabel("Alt text", { exact: true });
  const made = "a squared plus b squared equals c squared";
  await until(async () => (await words.getAttribute("placeholder")) === made, "the words of the formula");
  await words.fill("the theorem of Pythagoras");
  await page.keyboard.press("Tab");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\{#eq:pythagoras alt="the theorem of Pythagoras"\}/);
  await page.close();
});

test("what is typed at once after an equation is added is the equation", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("Control+Shift+m");
  await page.keyboard.type("a = b");
  await until(async () => (await page.getByLabel("Typst math").inputValue().catch(() => "")) === "a = b", "the formula");
  await page.keyboard.press("Escape");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\$\$\s*a = b\s*\$\$\n\nThe second paragraph/);
  await page.close();
});

test("an at sign offers the labels and the entries, and the chosen one is put in the line", async () => {
  const { page, file, folder } = await rig.open(
    `+++\nbibliography = ["works.bib"]\n+++\n\n# Method\n\nSee .\n\n$$ x $$ {#eq:wave}\n`,
    { "works.bib": "@book{knuth1984, title = {The TeXbook}, author = {Donald E. Knuth}, year = 1984}\n" },
  );
  assert.ok(folder);
  await page.getByRole("button", { name: "Method" }).click();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await page.keyboard.press("ArrowLeft");

  // The label of the equation, found by its first letters and taken with Enter.
  await page.keyboard.type("@eq");
  const offers = page.getByRole("listbox", { name: "Citations and cross-references" }).getByRole("option");
  await until(async () => (await offers.count()) === 1, "the label to be offered");
  assert.match(await offers.first().innerText(), /eq:wave/);
  await page.keyboard.press("Enter");
  await until(async () => (await offers.count()) === 0, "the offers to close");

  // An entry of the bibliography, taken with a click.
  await page.keyboard.type(" and @kn");
  await until(async () => (await offers.count()) === 1, "the entry to be offered");
  assert.match(await offers.first().innerText(), /knuth1984[\s\S]*Knuth, 1984/);
  await offers.first().click();

  // Escape leaves what was typed as it is.
  await page.keyboard.type(" @eq");
  await until(async () => (await offers.count()) === 1);
  await page.keyboard.press("Escape");
  await page.keyboard.type("x");
  await save(page);
  // In the file, a citation followed by more text is written in brackets, and an at
  // sign that is only a character is escaped.
  assert.match(await readFile(file, "utf8"), /See @eq:wave and \[@knuth1984\] \\@eqx\./);
  await page.close();
});

test("a table is added, filled with the keyboard, and given a column", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  // Outside a table, its menu has nothing to do on rows and columns.
  await page.getByRole("menuitem", { name: "Table", exact: true }).click();
  assert.equal(await page.getByRole("menuitem", { name: "Insert row below" }).isDisabled(), true);
  await page.getByRole("menuitem", { name: "Insert table" }).click();

  // The caret is in the first cell; Tab goes from cell to cell.
  for (const words of ["Name", "Value", "Unit", "depth", "2"]) {
    await page.keyboard.type(words);
    await page.keyboard.press("Tab");
  }
  await page.keyboard.type("m");
  await caretAtRest(page);
  await menu(page, "Table", "columnRight");
  await menu(page, "Table", "removeRow");
  await save(page);
  const text = await readFile(file, "utf8");
  // Three columns were filled and a fourth added; the second row (depth) is gone.
  assert.match(text, /\| *Name *\| *Value *\| *Unit *\| *\|/);
  assert.doesNotMatch(text, /depth/);
  await page.close();
});

test("a picture from elsewhere becomes a figure of the document", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  // A picture somewhere else on the disk.
  const elsewhere = await mkdtemp(join(tmpdir(), "decker-picture-"));
  const picture = join(elsewhere, "tank.svg");
  await writeFile(picture, '<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40"/></svg>');
  await atEndOfMethod(page);
  // In a browser the path is asked with a prompt: the test answers it.
  page.once("dialog", (dialog) => dialog.accept(picture));
  await menu(page, "Insert", "insertFigure");

  // The panel of the figure shows; what the picture shows is written there.
  const panel = page.getByRole("region", { name: "Properties" });
  await panel.getByText("figures/tank.svg").waitFor();
  await panel.getByLabel("Width (% of text)").fill("50");
  await panel.getByLabel("Label", { exact: true }).fill("fig:tank");
  await panel.getByLabel("Label", { exact: true }).press("Tab");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /!\[\]\(figures\/tank\.svg\)\{#fig:tank width="50%"\}/);
  // The picture was copied into the folder of the document.
  assert.match(await readFile(join(folder, "figures", "tank.svg"), "utf8"), /<svg/);
  await page.close();
});

test("a note, a lemma and a block of code are added and written in the file", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  // The caret goes into the note as soon as it is there.
  await menu(page, "Insert", "insertNote");
  await page.keyboard.type("Seen twice.");
  await save(page);
  assert.match(await readFile(file, "utf8"), /The second paragraph\.\^\[Seen twice\.\]/);

  // Back in the paragraph, which becomes a lemma, named in its panel.
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowDown");
  await page.locator(".bar select").selectOption({ label: "Lemma" });
  await menu(page, "View", "toggleInspector");
  const panel = page.getByRole("region", { name: "Properties" });
  await panel.getByLabel("Name", { exact: true }).fill("Ana");
  await panel.getByLabel("Name", { exact: true }).press("Tab");

  await menu(page, "Insert", "insertCode");
  await panel.getByLabel("Code", { exact: true }).fill("print(1)\n  # twice");
  await panel.getByLabel("Language", { exact: true }).fill("python");
  await panel.getByLabel("Caption", { exact: true }).fill("The sea, twice");
  await panel.getByLabel("Label", { exact: true }).fill("lst:sea");
  await panel.getByLabel("Label", { exact: true }).press("Tab");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /lemma/);
  assert.match(text, /Ana/);
  assert.match(text, /```python\nprint\(1\)\n  # twice\n```\n\n: The sea, twice\s*\{#lst:sea\}/);
  await page.close();
});

test("the arrow down leaves a table that ends the document, and what is typed is after it", async () => {
  const { page, file } = await rig.open("# Data\n\n| a | b |\n|---|---|\n| c | d |\n");
  await page.getByRole("button", { name: "Data" }).click();
  // Into the table, through its two rows and out of it.
  for (let press = 0; press < 3; press += 1) {
    await page.keyboard.press("ArrowDown");
    await caretAtRest(page);
  }
  await page.keyboard.type("After.");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\| *c *\| *d *\|\n\nAfter\.\n$/);
  await page.close();
});

test("the list after an at sign says how to have papers to cite when the bibliography is empty", async () => {
  const { page } = await rig.open("# Method\n\nWords.\n");
  await page.locator(".sheet img").first().waitFor();
  await page.keyboard.press("Control+End");
  await page.keyboard.type(" @");
  await page.getByText("Entries from .bib file or Insert ▸ Bibliography library").waitFor();
  await page.keyboard.type("roe");
  await page.getByText("No match for “roe”").waitFor();
  await page.getByText("No papers to cite yet").waitFor();
  await page.close();
});

test("the parts of a letter are in the style list of a letter, and Enter starts a line of the address", async () => {
  const letter = `+++\ntitle = "The tank"\n\n[layout]\nbase = "Letter"\nbase_version = 1\n+++\n\nMarc\n\nHello.\n`;
  const { page, file } = await rig.open(letter);
  const sheet = page.locator("[data-page]").first();
  const box = await sheet.boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await page.keyboard.press("Control+Home");
  await caretAtRest(page);
  const list = page.locator(".bar select");
  // The list takes the keyboard once the window knows where the caret is.
  await until(async () => list.isEnabled(), "the list of a paragraph");
  await list.focus();
  await until(async () => (await list.locator("option", { hasText: "Recipient" }).count()) === 1, "the parts of a letter");
  await list.selectOption({ label: "Recipient" });
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await page.keyboard.type("3 Harbour Road");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /::: \{custom-style="recipient"\}\nMarc\n\n3 Harbour Road\n:::\n\nHello\./);
  await page.close();
});
