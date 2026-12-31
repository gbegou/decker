// decker Write from end to end: the bibliography manager. An entry is pasted as BibTeX and
// cited, the reference list shows on the page, the `.bib` on the disk holds it; its key is
// renamed and the citation in `document.md` follows; one undo takes the rename back.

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

const BOOK = "@book{knuth1984,\n  author = {Knuth, Donald E.},\n  title = {The {TeX}book: a long and careful title},\n  publisher = {Addison-Wesley},\n  year = 1984\n}\n";

/** The SVG text of the first page, and how many glyphs it draws: a reference list adds many. */
const glyphs = async (page) => ((await firstSheet(page)).match(/<use /g) ?? []).length;

/** The text of a file of the folder, or nothing when it is not there. */
const read = (folder, name) => readFile(join(folder, name), "utf8").catch(() => "");

test("an entry pasted as BibTeX is cited, listed on the page, renamed everywhere, and the rename is undone", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  const panel = page.getByRole("region", { name: "Bibliography" });
  const before = await glyphs(page);
  await menu(page, "View", "toggleBibliography");

  // Paste the BibTeX: the work is in the panel and in a file made for it.
  await panel.getByRole("button", { name: "Paste entries" }).click();
  await panel.getByLabel("BibTeX, RIS or CSL-JSON").fill(BOOK);
  await panel.getByRole("button", { name: "Add entries" }).click();
  const entry = panel.getByRole("article", { name: "knuth1984" });
  await entry.waitFor();
  await until(async () => (await read(folder, "references.bib")).includes("@book{knuth1984,"), "the work in the file");
  assert.match(await entry.innerText(), /Not cited/);

  // Cite it at the caret: the reference list appears on the page.
  await atEndOfSecondParagraph(page);
  await entry.getByRole("button", { name: "Cite", exact: true }).click();
  await until(async () => (await entry.innerText()).includes("1 citation"), "the use to be counted");
  await until(async () => (await glyphs(page)) > before + 20, "the reference list on the page");
  await save(page);
  const cited = await readFile(file, "utf8");
  assert.match(cited, /bibliography = \["references\.bib"\]/);
  assert.match(cited, /@knuth1984/);

  // Rename the key: the file and the citation follow.
  await entry.getByRole("button", { name: "Edit" }).click();
  const form = panel.getByRole("form", { name: "Edit" });
  await form.getByLabel("Citation key").fill("knuth84");
  await form.getByRole("button", { name: "Save" }).click();
  await panel.getByRole("article", { name: "knuth84" }).waitFor();
  await until(async () => (await read(folder, "references.bib")).includes("@book{knuth84,"), "the new key in the file");
  await save(page);
  const renamed = await readFile(file, "utf8");
  assert.match(renamed, /@knuth84/);
  assert.doesNotMatch(renamed, /@knuth1984/);

  // One undo brings the old key back in the file and in the text.
  await page.keyboard.press("Control+z");
  await until(async () => (await read(folder, "references.bib")).includes("@book{knuth1984,"), "the old key in the file");
  await panel.getByRole("article", { name: "knuth1984" }).waitFor();
  await save(page);
  assert.match(await readFile(file, "utf8"), /@knuth1984/);
  await page.close();
});

test("an entry the file did not have is added without touching what the file held", async () => {
  const original = "% my references\n@string{mit = \"MIT Press\"}\n\n@Book{lamport1986,\n\ttitle = \"LaTeX\",\n\tpublisher = mit # \" Books\",\n\tyear = 1986\n}\n";
  const { page, folder } = await rig.open(`+++\nbibliography = ["works.bib"]\n+++\n\n# Method\n\nText.\n`, { "works.bib": original });
  const panel = page.getByRole("region", { name: "Bibliography" });
  await menu(page, "View", "toggleBibliography");
  await panel.getByRole("article", { name: "lamport1986" }).waitFor();
  await menu(page, "Insert", "newBibEntry");
  const form = panel.getByRole("form", { name: "New entry" });
  await form.getByLabel("Citation key").fill("knuth1984");
  await form.getByLabel("Title *").fill("The TeXbook");
  await form.getByRole("button", { name: "Save" }).click();
  await panel.getByRole("article", { name: "knuth1984" }).waitFor();
  const text = await read(folder, "works.bib");
  assert.ok(text.startsWith(original), "what the file held is the same, byte for byte");
  assert.match(text, /@article\{knuth1984,/);
  await page.close();
});

/** A library of two entries, one with keywords written two ways. */
const LIBRARY = "% library\n@book{knuth1984,\n\tauthor = {Knuth, Donald E.},\n\ttitle = {The TeXbook},\n\tkeywords = {typesetting; Flow},\n\tyear = 1984\n}\n\n@article{lamport1986, title = {LaTeX}, author = {Lamport, Leslie}, year = 1986, keywords = {flow}}\n";

/** Chooses the library file: the page asks for its path in a prompt. */
async function chooseLibrary(page, panel, path) {
  page.once("dialog", (dialog) => dialog.accept(path));
  await panel.getByRole("button", { name: "Choose library…" }).click();
  await panel.getByText(path).waitFor();
}

test("keywords are renamed in every work in one undo step, and merged", async () => {
  const bib = "@book{a, title = {A}, keywords = {Flow, heat}}\n@book{b, title = {B}, keywords = {flow; x}}\n@book{c, title = {C}}\n";
  const { page, folder } = await rig.open(`+++\nbibliography = ["works.bib"]\n+++\n\n# Method\n\nText.\n`, { "works.bib": bib });
  const panel = page.getByRole("region", { name: "Bibliography" });
  await menu(page, "View", "toggleBibliography");
  await panel.getByRole("article", { name: "a" }).waitFor();
  await panel.getByRole("button", { name: "Keywords", exact: true }).click();
  // The hint marks the two spellings and offers the merge.
  await panel.getByText("Similar keywords: Flow, flow.").waitFor();
  await panel.getByRole("group", { name: "heat", exact: true }).getByRole("button", { name: "Rename" }).click();
  await panel.getByLabel("New name (heat)").fill("thermal");
  await panel.getByRole("group", { name: "heat", exact: true }).getByRole("button", { name: "Rename" }).click();
  await until(async () => (await read(folder, "works.bib")).includes("{Flow, thermal}"), "the keyword renamed");
  // Merge flow into Flow with the hint's button: both entries follow, the other entry is untouched.
  await panel.getByRole("button", { name: /Merge flow into Flow/ }).click();
  await until(async () => (await read(folder, "works.bib")).includes("keywords = {Flow; x}"), "the merge, with its own separator");
  const merged = await read(folder, "works.bib");
  assert.ok(merged.endsWith("@book{c, title = {C}}\n"), "an entry without keywords is not rewritten");
  // One undo takes the merge back.
  await page.keyboard.press("Control+z");
  await until(async () => (await read(folder, "works.bib")).includes("keywords = {flow; x}"), "the merge undone");
  await page.close();
});

test("an entry is cited from the library: the entry is copied as written, in one undo step", async () => {
  const { page, file, folder } = await rig.open(`+++\nbibliography = ["works.bib"]\n+++\n\n# Method\n\nText here.\n`, { "works.bib": "% mine\n" });
  const library = join(folder, "library.bib");
  await (await import("node:fs/promises")).writeFile(library, LIBRARY);
  const panel = page.getByRole("region", { name: "Bibliography" });
  await menu(page, "View", "toggleBibliography");
  await panel.getByRole("button", { name: "Library", exact: true }).click();
  await chooseLibrary(page, panel, library);
  assert.match(await read(rig.settingsFolder, "settings.toml"), /library\.bib/);
  const entry = panel.getByRole("article", { name: "knuth1984" });
  await entry.waitFor();
  await panel.getByLabel("Search…").fill("typesetting");
  await panel.getByRole("article", { name: "lamport1986" }).waitFor({ state: "detached" });
  await atEndOfSecondParagraph(page);
  await entry.getByRole("button", { name: "Cite", exact: true }).click();
  const written = "@book{knuth1984,\n\tauthor = {Knuth, Donald E.},\n\ttitle = {The TeXbook},\n\tkeywords = {typesetting; Flow},\n\tyear = 1984\n}\n";
  await until(async () => (await read(folder, "works.bib")).includes(written), "the entry copied as written");
  await save(page);
  assert.match(await readFile(file, "utf8"), /@knuth1984/);
  await panel.getByText("In document").waitFor();
  // The library is outside undo: its keywords are renamed in its file at once, and undo leaves them.
  await page.keyboard.press("Control+z");
  await until(async () => (await read(folder, "works.bib")) === "% mine\n", "the copy undone");
  await save(page);
  assert.doesNotMatch(await readFile(file, "utf8"), /@knuth1984/);
  assert.equal(await read(folder, "library.bib"), LIBRARY, "the library was not touched by citing");
  await page.close();
});

test("a keyword is renamed in the library file, outside the undo history", async () => {
  const { page, folder } = await rig.open(`# Method\n\nText.\n`);
  const library = join(folder, "library.bib");
  await (await import("node:fs/promises")).writeFile(library, LIBRARY);
  const panel = page.getByRole("region", { name: "Bibliography" });
  await menu(page, "View", "toggleBibliography");
  await panel.getByRole("button", { name: "Library", exact: true }).click();
  await chooseLibrary(page, panel, library);
  await panel.getByRole("button", { name: "Keywords", exact: true }).click();
  await panel.getByRole("group", { name: "Flow", exact: true }).getByRole("button", { name: "Merge into…" }).click();
  await panel.getByLabel("Merge Flow into").selectOption("flow");
  await panel.getByRole("button", { name: "Merge", exact: true }).click();
  await until(async () => (await read(folder, "library.bib")).includes("keywords = {typesetting; flow}"), "the library file changed");
  const text = await read(folder, "library.bib");
  assert.ok(text.startsWith("% library\n@book{knuth1984,\n\tauthor"), "the rest of the file is as it was");
  assert.ok(text.endsWith("keywords = {flow}}\n"), "the other entry is not rewritten");
  await page.close();
});

test("the form suggests the keywords in use and writes the chosen one with the file's separator", async () => {
  const bib = "@book{a, title = {A}, keywords = {Écoulement; heat}}\n@book{b, title = {B}}\n@book{c, title = {C}}\n";
  const { page, folder } = await rig.open(`+++\nbibliography = ["works.bib"]\n+++\n\n# Method\n\nText.\n`, { "works.bib": bib });
  const panel = page.getByRole("region", { name: "Bibliography" });
  await menu(page, "View", "toggleBibliography");
  await panel.getByRole("article", { name: "b" }).getByRole("button", { name: "Edit" }).click();
  const form = panel.getByRole("form", { name: "Edit" });
  // Case and accents do not matter to the suggestions: "ecoul" finds "Écoulement".
  await form.getByLabel("Add keyword").fill("ecoul");
  await form.getByRole("option", { name: "Écoulement" }).getByRole("button").click();
  await form.getByLabel("Add keyword").fill("HEAT");
  await form.getByLabel("Add keyword").press("Enter");
  await form.getByRole("button", { name: "Save" }).click();
  await until(async () => (await read(folder, "works.bib")).includes("keywords = {Écoulement; heat}}"), "the keywords in the file");
  // Filtering by a keyword hides the entries without it.
  await panel.getByRole("article", { name: "b" }).getByRole("button", { name: "heat" }).click();
  await panel.getByRole("article", { name: "c" }).waitFor({ state: "detached" });
  await panel.getByRole("article", { name: "a" }).waitFor();
  await page.close();
});

test("the form follows the entry chosen, and asks before it drops what was typed", async () => {
  const bib = BOOK + "@article{airy1841,\n  author = {Airy, George},\n  title = {Tides and waves},\n  journal = {Encyclopaedia Metropolitana},\n  year = 1841\n}\n";
  const { page, folder } = await rig.open(`+++\nbibliography = ["references.bib"]\n+++\n\n${TEXT}`, { "references.bib": bib });
  const panel = page.getByRole("region", { name: "Bibliography" });
  await menu(page, "View", "toggleBibliography");
  const entry = (key) => panel.getByRole("article", { name: key });
  const form = panel.getByRole("form");
  const title = form.getByLabel("Title *");
  await entry("airy1841").getByRole("button", { name: "Edit" }).click();
  await until(async () => (await title.inputValue()) === "Tides and waves", "the fields of the first entry");
  // Nothing was typed: the other entry takes its place at once.
  await entry("knuth1984").getByRole("button", { name: "Edit" }).click();
  await until(async () => (await title.inputValue()).startsWith("The {TeX}book"), "the fields of the second entry");
  await panel.getByRole("button", { name: "New entry" }).click();
  await until(async () => (await title.inputValue()) === "", "an empty form for a new entry");

  // With something typed, the form stays until the person says so.
  await title.fill("Half a title");
  await entry("airy1841").getByRole("button", { name: "Edit" }).click();
  await panel.getByRole("button", { name: "Continue editing" }).click();
  assert.equal(await title.inputValue(), "Half a title");
  await entry("airy1841").getByRole("button", { name: "Edit" }).click();
  await panel.getByRole("button", { name: "Discard" }).click();
  await until(async () => (await title.inputValue()) === "Tides and waves", "the entry asked for");
  // What is saved is the entry shown.
  await title.fill("Tides");
  await form.getByRole("button", { name: "Save" }).click();
  await until(async () => (await read(folder, "references.bib")).includes("title = {Tides}"), "the change in the file");
  assert.match(await read(folder, "references.bib"), /The \{TeX\}book: a long/);
  await page.close();
});
