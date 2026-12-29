// decker Write from end to end: the notation manager. A notation is added in the panel,
// inserted in a formula at the caret, and shows in `notations.toml`, in `document.md` and on
// the page; its name is changed and the formula in `document.md` follows; one undo takes
// the rename back; the macros of a pasted LaTeX preamble are imported through the review.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { firstSheet } from "../../ui/e2e/page.mjs";
import { atEndOfSecondParagraph, menu, save, TEXT } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The text of a file of the folder, or nothing when it is not there. */
const read = (folder, name) => readFile(join(folder, name), "utf8").catch(() => "");

/** How many glyphs the first page draws: a formula adds some. */
const glyphs = async (page) => ((await firstSheet(page)).match(/<use /g) ?? []).length;

test("a notation is added, used in a formula, renamed everywhere, and the rename is undone", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  const panel = page.getByRole("region", { name: "Notations" });
  const before = await glyphs(page);
  await menu(page, "View", "toggleNotations");

  // Add the notation in the form: it is in the panel and in a file made for it.
  await panel.getByRole("button", { name: "New notation" }).click();
  const form = panel.getByRole("form", { name: "New notation" });
  await form.getByLabel("Name", { exact: true }).fill("velocity");
  await form.getByLabel("Typst symbol").fill("bold(u)");
  await form.getByLabel("LaTeX symbol").fill("\\mathbf{u}");
  await form.getByLabel("Meaning", { exact: true }).fill("Flow velocity");
  await form.getByRole("button", { name: "Save" }).click();
  const entry = panel.getByRole("article", { name: "velocity" });
  await entry.waitFor();
  await until(async () => (await read(folder, "notations.toml")).includes("[notations.velocity]"), "the notation in the file");
  assert.match(await entry.innerText(), /Unused/);

  // Use it in a formula at the caret: the page draws it, the files say so.
  await atEndOfSecondParagraph(page);
  await entry.getByRole("button", { name: "Insert" }).click();
  await until(async () => (await entry.innerText()).includes("1 use"), "the use to be counted");
  await until(async () => (await glyphs(page)) > before, "the formula on the page");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\$velocity\$/);

  // Rename it: the file and the formula follow.
  await entry.getByRole("button", { name: "Rename" }).click();
  const renaming = panel.getByRole("form", { name: "Rename" });
  await renaming.getByLabel("New name").fill("speed");
  await renaming.getByRole("button", { name: "Rename" }).click();
  await panel.getByRole("article", { name: "speed" }).waitFor();
  await until(async () => (await read(folder, "notations.toml")).includes("[notations.speed]"), "the new name in the file");
  await save(page);
  const renamed = await readFile(file, "utf8");
  assert.match(renamed, /\$speed\$/);
  assert.doesNotMatch(renamed, /velocity/);

  // One undo brings the old name back in the file and in the text.
  await page.keyboard.press("Control+z");
  await until(async () => (await read(folder, "notations.toml")).includes("[notations.velocity]"), "the old name in the file");
  await panel.getByRole("article", { name: "velocity" }).waitFor();
  await save(page);
  assert.match(await readFile(file, "utf8"), /\$velocity\$/);
  await page.close();
});

test("a notation with a prefix, made and inserted in the panel, is printed", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  const panel = page.getByRole("region", { name: "Notations" });
  const before = await glyphs(page);
  await menu(page, "View", "toggleNotations");
  await panel.getByRole("button", { name: "New notation" }).click();
  const form = panel.getByRole("form", { name: "New notation" });
  await form.getByLabel("Name", { exact: true }).fill("layer.thickness");
  await form.getByLabel("Typst symbol").fill("delta");
  await form.getByLabel("LaTeX symbol").fill("\\delta");
  await form.getByRole("button", { name: "Save" }).click();
  const entry = panel.getByRole("article", { name: "layer.thickness" });
  await entry.waitFor();
  await until(async () => (await read(folder, "notations.toml")).includes("[notations.layer.thickness]"), "the notation in the file");

  await atEndOfSecondParagraph(page);
  await entry.getByRole("button", { name: "Insert" }).click();
  await until(async () => (await entry.innerText()).includes("1 use"), "the use to be counted");
  // One sign more, the symbol. A name that Typst refuses is printed letter by letter instead.
  await until(async () => (await glyphs(page)) > before, "the formula on the page");
  assert.equal(await glyphs(page), before + 1);
  await save(page);
  assert.match(await readFile(file, "utf8"), /\$layer\.thickness\$/);
  await page.close();
});

test("the macros of a LaTeX preamble are reviewed and the chosen ones are added", async () => {
  const kept = "# my notations\nversion = 1\nlanguages = [\"en\"]\n\n[notations.pressure]\nsymbol = 'p'\n";
  const { page, folder } = await rig.open(`# Method\n\nText.\n`, { "notations.toml": kept });
  const panel = page.getByRole("region", { name: "Notations" });
  await menu(page, "View", "toggleNotations");
  await panel.getByRole("article", { name: "pressure" }).waitFor();

  await panel.getByRole("button", { name: "Import from LaTeX…" }).click();
  const preamble = "\\newcommand{\\norm}[1]{\\lVert #1 \\rVert}\n\\newcommand{\\pressure}{p}\n\\newcommand{\\R}{\\mathbb{R}}\n";
  await panel.getByLabel("LaTeX preamble", { exact: false }).fill(preamble);
  await panel.getByRole("button", { name: "Read preamble" }).click();

  // The new macro is taken, the same one is shown as such, the one-letter name cannot be.
  const norm = panel.getByRole("checkbox", { name: "norm", exact: true });
  await norm.waitFor();
  assert.ok(await norm.isChecked());
  assert.match(await panel.getByRole("listitem").filter({ hasText: "pressure" }).innerText(), /Already present/);
  assert.ok(await panel.getByRole("checkbox", { name: "R", exact: true }).isDisabled());
  await panel.getByRole("button", { name: "Import 1 selected" }).click();

  await panel.getByRole("article", { name: "norm" }).waitFor();
  await until(async () => (await read(folder, "notations.toml")).includes("[notations.norm]"), "the macro in the file");
  const text = await read(folder, "notations.toml");
  assert.ok(text.startsWith(kept), "what the file held is the same, byte for byte");
  assert.match(text, /arguments = 1/);
  assert.match(text, /\|\|#1\|\|/);
  await page.close();
});

test("a language is added to the notations, made the default, and not removed while a text needs it", async () => {
  const notations = "# mine\nversion = 1\nlanguages = [\"en\"]\n\n[acronyms.dns]\nshort = 'DNS'\nlong = 'direct numerical simulation'\n";
  const { page, folder } = await rig.open(TEXT, { "notations.toml": notations });
  const languages = async () => (await read(folder, "notations.toml")).match(/^languages = .*$/m)?.[0];
  const panel = page.getByRole("region", { name: "Notations" });
  await menu(page, "View", "toggleNotations");
  await panel.getByRole("button", { name: "Languages" }).click();
  const list = panel.getByRole("group", { name: "Languages" });
  const code = list.getByLabel("Language code");
  const add = list.getByRole("button", { name: "Add language" });
  const remove = (language) => list.getByRole("button", { name: `Remove ${language}` });
  assert.equal(await remove("en").isEnabled(), false, "the only language stays");

  // What is no language code, or is there already, cannot be added.
  for (const wrong of ["", "french words", "en"]) {
    await code.fill(wrong);
    assert.equal(await add.isEnabled(), false, wrong);
  }
  await code.fill("fr");
  await add.click();
  await until(async () => (await languages()) === 'languages = ["en", "fr"]', "the language in the file");
  await until(async () => (await code.inputValue()) === "", "the field to be empty for another");

  // The short form is in English alone: the panel says why English cannot go.
  await remove("en").click();
  await panel.getByRole("alert").filter({ hasText: /dns.*the short form is missing/ }).waitFor();
  assert.equal(await languages(), 'languages = ["en", "fr"]');

  await list.getByRole("button", { name: "Make fr default" }).click();
  await until(async () => (await languages()) === 'languages = ["fr", "en"]', "the other order");
  await remove("fr").click();
  await until(async () => (await languages()) === 'languages = ["en"]', "the language to go");
  assert.match(await read(folder, "notations.toml"), /^# mine\n[^]*direct numerical simulation/);
  await page.close();
});

test("a symbol written for each language typesets differently in a French document", async () => {
  const notations = "languages = ['en', 'fr']\n\n[notations.speed]\nsymbol = { en = 'u', fr = 'alpha + beta + gamma' }\n";
  const text = "+++\nlanguage = \"fr\"\n+++\n\n# Method\n\nLe terme $speed$ ici.\n";
  const french = await rig.open(text, { "notations.toml": notations });
  const english = await rig.open(text.replace("fr", "en"), { "notations.toml": notations });
  await until(async () => (await glyphs(french.page)) > (await glyphs(english.page)), "more glyphs for the French symbol");
  // The manager shows what each document prints, and the form both.
  for (const [page, printed] of [[french.page, "alpha + beta + gamma"], [english.page, "u"]]) {
    await menu(page, "View", "toggleNotations");
    const panel = page.getByRole("region", { name: "Notations" });
    await panel.getByRole("article", { name: "speed" }).getByRole("img", { name: printed, exact: true }).waitFor();
    await panel.getByRole("article", { name: "speed" }).getByRole("button", { name: "Edit" }).click();
    await until(async () => (await panel.getByRole("group", { name: "Preview" }).getByRole("img").count()) === 2, "both symbols in the form");
  }
  await french.page.close();
  await english.page.close();
});

test("an entry of the library is added to the document with what it needs", async () => {
  const library =
    "languages = ['en']\n\n[styles.vect]\ntemplate = 'bold(#1)'\n\n[notations.flux]\nsymbol = { typst = 'phi', latex = '\\phi' }\ndescription = 'Flux'\n\n" +
    "[notations.field]\nsymbol = { typst = '@{flux} + vect(E)', latex = '\\phi' }\nstyle = 'vect'\ndescription = 'Field'\n";
  const { page, folder } = await rig.open(`# Method\n\nText.\n`, { "library.toml": library });
  const panel = page.getByRole("region", { name: "Notations" });
  await menu(page, "View", "toggleNotations");
  await panel.getByRole("button", { name: "Library", exact: true }).click();
  page.once("dialog", (dialog) => dialog.accept(join(folder, "library.toml")));
  await panel.getByRole("button", { name: "Choose library…" }).click();
  await panel.getByRole("article", { name: "field" }).waitFor();
  await panel.getByRole("article", { name: "field" }).getByRole("button", { name: "Add to document" }).click();
  await until(async () => (await read(folder, "notations.toml")).includes("[notations.flux]"), "the dependency copied");
  const text = await read(folder, "notations.toml");
  assert.match(text, /\[notations\.field\]/);
  assert.match(text, /\[styles\.vect\]/);
  await page.close();
});

test("the form follows the notation chosen, and a rename reaches the uses with an index", async () => {
  const notations = "languages = ['en']\n\n[notations.period]\nsymbol = 'T'\n\n[notations.depth]\nsymbol = 'h'\n";
  const text = "# Method\n\nThe $period_0$ and $2period$.\n\n$$\nperiod_0^2 = depth\n$$\n";
  const { page, file, folder } = await rig.open(text, { "notations.toml": notations });
  const panel = page.getByRole("region", { name: "Notations" });
  await menu(page, "View", "toggleNotations");
  const name = panel.getByRole("form").getByLabel("Name", { exact: true });
  const entry = (one) => panel.getByRole("article", { name: one });
  await until(async () => (await entry("period").innerText()).includes("3 uses"), "every use to be counted");
  await entry("depth").getByRole("button", { name: "Edit" }).click();
  await until(async () => (await name.inputValue()) === "depth", "the first entry");
  await entry("period").getByRole("button", { name: "Edit" }).click();
  await until(async () => (await name.inputValue()) === "period", "the other entry");
  await name.fill("duration");
  await panel.getByRole("form").getByRole("button", { name: "Save" }).click();
  await entry("duration").waitFor();
  await save(page);
  const saved = await readFile(file, "utf8");
  assert.match(saved, /\$duration_0\$ and \$2duration\$/);
  assert.match(saved, /duration_0\^2 = depth/);
  assert.doesNotMatch(saved, /period/);
  assert.match(await read(folder, "notations.toml"), /\[notations\.duration\]/);
  await page.close();
});

test("the notations a library lacks are sent at once, and a document is refused as a library", async () => {
  const own = "[notations.flux]\nsymbol = 'phi'\n\n[notations.field]\nsymbol = 'E'\n\n[notations.speed]\nsymbol = 'c'\n";
  const library = "[notations.speed]\nsymbol = 'c'\n";
  const { page, folder } = await rig.open("# Method\n\nText.\n", { "notations.toml": own, "library.toml": library, "paper.dkw": "PK\u0003\u0004\u0000" });
  const panel = page.getByRole("region", { name: "Notations" });
  await menu(page, "View", "toggleNotations");
  await panel.getByRole("button", { name: "Library", exact: true }).click();
  const choose = async (name) => {
    page.once("dialog", (dialog) => dialog.accept(join(folder, name)));
    await panel.getByRole("button", { name: "Choose library…" }).click();
  };
  await choose("paper.dkw");
  await panel.getByText("paper.dkw is not a notation file. Choose a file that ends in .toml.").waitFor();
  await choose("library.toml");
  await panel.getByRole("article", { name: "speed" }).waitFor();
  await panel.getByRole("button", { name: "Document", exact: true }).click();
  await panel.getByRole("article", { name: "flux" }).getByRole("button", { name: "Send to library" }).waitFor();
  await panel.getByRole("article", { name: "flux" }).locator(".badge", { hasText: "Not in library" }).waitFor();
  assert.equal(await panel.getByRole("article", { name: "speed" }).getByRole("button", { name: "Send to library" }).count(), 0, "it is there");
  await panel.getByRole("button", { name: "Send missing to library (2)" }).click();
  await until(async () => /flux[\s\S]*field/.test(await read(folder, "library.toml")), "both sent");
  await panel.getByRole("button", { name: /^Send/ }).first().waitFor({ state: "detached" });
  await page.close();
});

test("a value is added, used in a formula and changed, and the page and the file follow", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  const before = await glyphs(page);
  await menu(page, "View", "toggleNotations");
  const values = page.getByRole("region", { name: "Values" });
  await values.getByRole("button", { name: "New value" }).click();
  const form = values.getByRole("form", { name: "New value" });
  await form.getByLabel("Name", { exact: true }).fill("D 1");
  assert.equal(await form.getByRole("button", { name: "Save" }).isDisabled(), true);
  await form.getByLabel("Name", { exact: true }).fill("D1");
  await form.getByLabel("Value", { exact: true }).fill("0,25");
  await form.getByLabel("Unit").fill("m");
  await form.getByLabel("Significant figures").fill("3");
  await form.getByRole("button", { name: "Save" }).click();
  const entry = values.getByRole("article", { name: "D1" });
  await entry.locator("[data-symbol]").waitFor();
  assert.match(await entry.innerText(), /Unused/);
  assert.equal(await read(folder, "values.toml"), '[values.D1]\nvalue = 0.25\nunit = "m"\ndigits = 3\n');

  await atEndOfSecondParagraph(page);
  await entry.getByRole("button", { name: "Insert" }).click();
  await until(async () => (await entry.innerText()).includes("1 use"), "the use to be counted");
  await until(async () => (await glyphs(page)) > before, "the number on the page");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\$val\.D1\$/);

  // Another name: the formula follows, and one undo takes both back.
  await entry.getByRole("button", { name: "Edit" }).click();
  await values.getByRole("form", { name: "Edit value" }).getByLabel("Name", { exact: true }).fill("Din");
  await values.getByRole("form", { name: "Edit value" }).getByRole("button", { name: "Save" }).click();
  await values.getByRole("article", { name: "Din" }).waitFor();
  await save(page);
  assert.match(await readFile(file, "utf8"), /\$val\.Din\$/);
  await menu(page, "Edit", "undo");
  await until(async () => (await read(folder, "values.toml")).includes("[values.D1]"), "the old name in the file");
  await save(page);
  assert.match(await readFile(file, "utf8"), /\$val\.D1\$/);
  await page.close();
});
