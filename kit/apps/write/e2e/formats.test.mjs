// Files of other formats in decker Write: what is exported, imported and merged.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { TEXT, menu, status } from "./steps.mjs";

/** The text of a file inside a `.dkw` document file (a zip), read with the system `unzip`. */
const inside = (file, name) => execFileSync("unzip", ["-p", file, name], { encoding: "utf8" });

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

test("the pages are written as a PDF", async () => {
  const { page, folder } = await rig.open(TEXT);
  const target = join(folder, "out.pdf");
  // In a browser the path is asked with a prompt: the test answers it.
  page.once("dialog", (dialog) => dialog.accept(target));
  await page.getByRole("menuitem", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Export as PDF…" }).click();
  await page.locator("[data-pdf-dialog]").getByRole("button", { name: "Export…" }).click();
  const pdf = await until(() => readFile(target).catch(() => null), "the PDF file");
  assert.equal(pdf.subarray(0, 5).toString(), "%PDF-");
  await page.close();
});

/** Whether this computer has the LaTeX decker uses. */
const hasLatex = (() => {
  try {
    execFileSync("pdflatex", ["--version"]);
    return true;
  } catch {
    return false;
  }
})();

test("a drawing in LaTeX code is typeset once the person agrees, and shown in the pages", { skip: !hasLatex && "no LaTeX here" }, async () => {
  const drawing = "\\documentclass{article}\n\\begin{document}\nA drawing.\n\\end{document}\n";
  const { page, folder } = await rig.open("![A drawing.](drawings/a.pdf){#fig:a}\n", { "drawings/a.tex": drawing });
  const typeset = join(folder, "drawings/a.pdf");
  const exportTo = async (name) => {
    page.once("dialog", (dialog) => dialog.accept(join(folder, name)));
    await menu(page, "File", "exportLatex");
  };
  const box = page.getByRole("alertdialog");
  await exportTo("none");
  await box.getByText("drawings/a.tex").waitFor();
  await box.getByRole("button", { name: "Cancel" }).click();
  await box.waitFor({ state: "detached" });
  await exportTo("without");
  await box.getByRole("button", { name: "Export without drawings" }).click();
  await page.getByText("was not typeset").waitFor();
  assert.equal(await readFile(typeset).catch(() => null), null);
  assert.equal(await readFile(join(folder, "none/main.tex")).catch(() => null), null);
  const shown = () => page.locator(".sheet img").first().getAttribute("src");
  const before = await shown();
  await exportTo("with");
  await box.getByRole("button", { name: "Typeset", exact: true }).click();
  for (const place of [typeset, join(folder, "with/drawings/a.pdf")]) {
    const pdf = await until(() => readFile(place).catch(() => null), "the drawing");
    assert.equal(pdf.subarray(0, 5).toString(), "%PDF-");
  }
  await until(async () => (await shown()) !== before, "the page with the drawing");
  await page.close();
});

test("a Typst project opens as source beside its pages, says where Typst stops, and is saved", async () => {
  const { page, folder } = await rig.open(TEXT, { "main.typ": "= Waves\n\nDeep water.\n" });
  const file = join(folder, "main.typ");
  await page.goto(page.url().replace(/&open=[^&]*/, `&open=${encodeURIComponent(file)}`));
  await page.waitForSelector(".sheet img");
  // The source is there without asking; the menus of a document are not.
  const source = page.getByRole("textbox", { name: "Document source" });
  await source.getByText("Deep water.").waitFor();
  assert.equal(await page.getByRole("menuitem", { name: "Review", exact: true }).count(), 0);
  // A Typst project is not a document that can be kept as a file: no copy is offered, by a key either.
  await page.getByRole("menuitem", { name: "File", exact: true }).first().click();
  const copies = page.locator("[data-menu-command=saveAs]:enabled, [data-menu-command=saveAsFolder]:enabled");
  assert.equal(await copies.count(), 0);
  await page.keyboard.press("Escape");
  let asked = false;
  const answer = (dialog) => ((asked = true), dialog.dismiss());
  page.on("dialog", answer);
  await page.keyboard.press("Control+Shift+s");

  // A mistake is typed at the end: Typst's words show, with the line.
  await source.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("#nothing()");
  const problems = page.getByRole("region", { name: "Problems" });
  await problems.getByText("unknown variable: nothing").waitFor();

  // Mended, and saved with the keyboard still in the source.
  for (let count = 0; count < "#nothing()".length; count += 1) await page.keyboard.press("Backspace");
  await page.keyboard.type("Shallow too.");
  await until(async () => (await status(page, "saved")) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await status(page, "saved")) === "Saved", "the project to be saved");
  assert.equal(await readFile(file, "utf8"), "= Waves\n\nDeep water.\nShallow too.");
  assert.equal(asked, false, "no place for a copy was asked for");
  await page.close();
});

test("the document is exported as LaTeX", async () => {
  const { page } = await rig.open(TEXT);
  const target = join(await mkdtemp(join(tmpdir(), "decker-export-")), "paper-latex");
  page.once("dialog", (dialog) => dialog.accept(target));
  await menu(page, "File", "exportLatex");
  await page.getByText("Exported to").waitFor();
  const tex = await readFile(join(target, "main.tex"), "utf8");
  assert.match(tex, /\\documentclass/);
  assert.match(tex, /The second paragraph\./);
  await page.close();
});

test("the document is exported as pandoc Markdown", async () => {
  const { page } = await rig.open(TEXT);
  const target = join(await mkdtemp(join(tmpdir(), "decker-export-")), "paper-pandoc");
  page.once("dialog", (dialog) => dialog.accept(target));
  await menu(page, "File", "exportPandoc");
  await page.getByText("Exported to").waitFor();
  assert.match(await readFile(join(target, "main.md"), "utf8"), /# Introduction/);
  await page.close();
});

test("the document is exported as a Word file", async () => {
  const { page } = await rig.open(TEXT);
  const target = join(await mkdtemp(join(tmpdir(), "decker-export-")), "paper.docx");
  page.once("dialog", (dialog) => dialog.accept(target));
  await menu(page, "File", "exportWord");
  await page.getByText("Exported to").waitFor();
  // A Word file is a zip: it starts with the letters PK.
  assert.equal((await readFile(target)).subarray(0, 2).toString(), "PK");
  await page.close();
});

test("a Word file that comes back is merged, and says whose changes it brings", async () => {
  const { page } = await rig.open(TEXT);
  const target = join(await mkdtemp(join(tmpdir(), "decker-merge-")), "paper.docx");
  // The same answer twice: where to write the Word file, then which file to merge.
  const answer = (dialog) => dialog.accept(target);
  page.on("dialog", answer);
  await menu(page, "File", "exportWord");
  await page.getByText("Exported to").waitFor();
  await menu(page, "File", "mergeWord");
  // Nobody changed the file: its last author is "Word", and no change comes with it.
  await page.getByText("Merged the changes from Word.").waitFor();
  page.off("dialog", answer);
  await page.close();
});

test("a LaTeX file is imported as a new document, with what was not understood", async () => {
  const { page } = await rig.open(TEXT);
  const from = await mkdtemp(join(tmpdir(), "decker-import-"));
  const source = join(from, "main.tex");
  const tex = "\\documentclass{article}\n\\begin{document}\nImported words. \\nosuchcommand\n\\end{document}\n";
  await writeFile(source, tex);
  const target = join(from, "paper.dkw");
  // Two questions, answered in turn: which file, then which folder.
  const answers = [source, target];
  const answer = (dialog) => dialog.accept(answers.shift());
  page.on("dialog", answer);
  await menu(page, "File", "importFile");
  const problems = page.getByRole("list", { name: "Parts not imported" });
  await problems.getByText("nosuchcommand").waitFor();
  // The button stays outside the list that scrolls, and closes the news.
  await page.locator(".toast").getByRole("button", { name: "Close" }).click();
  await problems.waitFor({ state: "detached" });
  page.off("dialog", answer);
  assert.match(inside(target, "document.md"), /Imported words\./);
  await page.close();
});

test("an export says what it could not write", async () => {
  const { page } = await rig.open("A formula $nope(1)$ that LaTeX is not told.\n");
  const target = join(await mkdtemp(join(tmpdir(), "decker-export-")), "paper-latex");
  page.once("dialog", (dialog) => dialog.accept(target));
  await menu(page, "File", "exportLatex");
  const problems = page.getByRole("list", { name: "Parts not exported" });
  await problems.getByText("Could not convert a formula to LaTeX").waitFor();
  await page.close();
});

test("the document is exported as a Typst project with what it needs", async () => {
  const { page } = await rig.open(TEXT);
  const target = join(await mkdtemp(join(tmpdir(), "decker-export-")), "paper-typst");
  // In a browser the place is asked with a prompt: the test answers it.
  page.once("dialog", (dialog) => dialog.accept(target));
  await menu(page, "File", "exportTypst");
  await page.getByText("Exported to").waitFor();
  assert.match(await readFile(join(target, "main.typ"), "utf8"), /The second paragraph\./);
  assert.match(await readFile(join(target, "decker.typ"), "utf8"), /#let/);
  await page.close();
});
