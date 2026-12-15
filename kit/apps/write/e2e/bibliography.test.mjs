// decker Write from end to end: the bibliography manager. A work is pasted as BibTeX and
// cited, the reference list shows on the page, the `.bib` on the disk holds it; its key is
// renamed and the citation in `document.md` follows; one undo takes the rename back.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { atEndOfSecondParagraph, menu, save, TEXT } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const BOOK = "@book{knuth1984,\n  author = {Knuth, Donald E.},\n  title = {The {TeX}book: a long and careful title},\n  publisher = {Addison-Wesley},\n  year = 1984\n}\n";

/** The SVG text of the first page, and how many glyphs it draws: a reference list adds many. */
const glyphs = (page) =>
  page.locator(".sheet img").first().evaluate(async (img) => ((await (await fetch(img.src)).text()).match(/<use /g) ?? []).length);

/** The text of a file of the folder, or nothing when it is not there. */
const read = (folder, name) => readFile(join(folder, name), "utf8").catch(() => "");

test("a work pasted as BibTeX is cited, listed on the page, renamed everywhere, and the rename is undone", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  const panel = page.getByRole("region", { name: "Bibliography" });
  const before = await glyphs(page);
  await menu(page, "View", "toggleBibliography");

  // Paste the BibTeX: the work is in the panel and in a file made for it.
  await panel.getByRole("button", { name: "Paste BibTeX" }).click();
  await panel.getByLabel("BibTeX or CSL-JSON to add").fill(BOOK);
  await panel.getByRole("button", { name: "Add the works" }).click();
  const work = panel.getByRole("article", { name: "knuth1984" });
  await work.waitFor();
  await until(async () => (await read(folder, "references.bib")).includes("@book{knuth1984,"), "the work in the file");
  assert.match(await work.innerText(), /Not cited/);

  // Cite it at the caret: the reference list appears on the page.
  await atEndOfSecondParagraph(page);
  await work.getByRole("button", { name: "Cite", exact: true }).click();
  await until(async () => (await work.innerText()).includes("1 citations"), "the use to be counted");
  await until(async () => (await glyphs(page)) > before + 20, "the reference list on the page");
  await save(page);
  const cited = await readFile(file, "utf8");
  assert.match(cited, /bibliography = \["references\.bib"\]/);
  assert.match(cited, /@knuth1984/);

  // Rename the key: the file and the citation follow.
  await work.getByRole("button", { name: "Edit" }).click();
  const form = panel.getByRole("form", { name: "Edit" });
  await form.getByLabel("Key").fill("knuth84");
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
  await menu(page, "Insert", "newWork");
  const form = panel.getByRole("form", { name: "New work" });
  await form.getByLabel("Key").fill("knuth1984");
  await form.getByLabel("Title *").fill("The TeXbook");
  await form.getByRole("button", { name: "Save" }).click();
  await panel.getByRole("article", { name: "knuth1984" }).waitFor();
  const text = await read(folder, "works.bib");
  assert.ok(text.startsWith(original), "what the file held is the same, byte for byte");
  assert.match(text, /@article\{knuth1984,/);
  await page.close();
});
