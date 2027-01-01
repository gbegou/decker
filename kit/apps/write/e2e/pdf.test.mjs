// The box "Export as PDF" of decker Write: what it shows, what it keeps in the document, what
// it writes in the file, and what it says of a standard the document does not meet.

import assert from "node:assert/strict";
import { mkdtemp, readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu } from "./steps.mjs";

const TEXT = `+++
title = "Tides over a ridge"
keywords = ["tides", "mixing"]

[[authors]]
name = "Ana Lopes"
+++

# Introduction

A formula, $x^2$, in the first paragraph.

$$ a/b $$

![A picture without a description](wave.png)
`;

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Opens the box, and waits until it knows the document. */
async function boxOf(page) {
  await page.keyboard.press("Control+Shift+E");
  const box = page.locator("[data-pdf-dialog]");
  await box.locator(".body:not([inert])").waitFor();
  return box;
}

/** Exports what the box says; gives the file as text (its metadata is not compressed). */
async function exported(page, box) {
  const target = join(await mkdtemp(join(tmpdir(), "decker-pdf-")), "out.pdf");
  page.once("dialog", (dialog) => dialog.accept(target));
  await box.getByRole("button", { name: "Export…" }).click();
  await page.getByText("Exported to").waitFor();
  await page.locator(".question", { hasText: target }).getByRole("button", { name: "Close" }).click();
  return readFile(target, "latin1");
}

const value = (box, label) => box.getByLabel(label, { exact: true }).inputValue();

test("the metadata shows the title block; other words go into the file and stay in the document", async () => {
  const { page, folder } = await rig.open(TEXT);
  let box = await boxOf(page);
  await until(async () => (await value(box, "Title")) === "Tides over a ridge", "the title of the title block");
  assert.equal(await page.evaluate(() => document.activeElement?.closest("[data-pdf-dialog]") !== null), true, "the box has the keyboard");
  assert.equal(await value(box, "Authors"), "Ana Lopes");
  assert.equal(await value(box, "Keywords"), "tides, mixing");
  await box.getByLabel("Title", { exact: true }).fill("A shorter title");
  await box.getByLabel("Keywords", { exact: true }).fill("");
  const pdf = await exported(page, box);
  assert.match(pdf, /A shorter title/);
  assert.doesNotMatch(pdf, /tides, mixing/);

  // In the file already, which was saved and stays so.
  await until(async () => /A shorter title/.test(await readFile(join(folder, "document.md"), "utf8")), "the title in the file");
  assert.equal(await page.getByText("Not saved").isVisible(), false);

  // Kept, and the button goes back to the title block.
  box = await boxOf(page);
  await until(async () => (await value(box, "Title")) === "A shorter title", "the title kept");
  assert.equal(await value(box, "Keywords"), "");
  await box.getByRole("button", { name: "Use title block" }).first().click();
  await until(async () => (await value(box, "Title")) === "Tides over a ridge", "the title of the title block again");
  // Escape changes nothing: the document still says the other title.
  await page.keyboard.press("Escape");
  await box.waitFor({ state: "detached" });
  box = await boxOf(page);
  await until(async () => (await value(box, "Title")) === "A shorter title", "the title still kept");
  await page.keyboard.press("Escape");
  await box.waitFor({ state: "detached" });
  // It was an edit: undo takes it back.
  await page.keyboard.press("Control+z");
  box = await boxOf(page);
  await until(async () => (await value(box, "Title")) === "Tides over a ridge", "the edit undone");
  await page.close();
});

test("an anonymous file has empty fields that cannot be changed, and names nobody", async () => {
  const { page } = await rig.open(TEXT);
  const box = await boxOf(page);
  await box.getByLabel("Anonymous file").check();
  await box.getByLabel("Hide authors").check();
  for (const label of ["Title", "Authors", "Subject", "Keywords"]) {
    await until(async () => (await value(box, label)) === "", `no words in ${label}`);
    assert.ok(await box.getByLabel(label, { exact: true }).isDisabled(), label);
  }
  const pdf = await exported(page, box);
  assert.doesNotMatch(pdf, /Lopes|Tides over|CreationDate|<dc:(title|creator|subject)/);
  await page.close();
});

test("a standard lists what is missing, shows its place, and locks the tags", async () => {
  const { page } = await rig.open(TEXT);
  let box = await boxOf(page);
  const problems = box.locator(".problems");
  assert.equal(await problems.count(), 0);
  await box.getByLabel("PDF standard").selectOption("ua-1");
  assert.ok(await box.getByLabel("Accessibility tags").isDisabled());
  // The way out is still there, and the place is one click away.
  const place = problems.getByRole("button").first();
  await place.waitFor();
  assert.ok(await box.getByRole("button", { name: "Export…" }).isEnabled());
  await place.click();
  await box.waitFor({ state: "detached" });

  // PDF/A needs a date: giving one makes the list go.
  box = await boxOf(page);
  await box.getByLabel("PDF standard").selectOption("a-2b");
  await box.getByLabel("Date", { exact: true }).selectOption("none");
  await problems.getByText("needs a date").waitFor();
  await box.getByLabel("Date", { exact: true }).selectOption("other");
  await problems.waitFor({ state: "detached" });
  await box.getByLabel("Other date").fill("2026-03-14");
  const pdf = await exported(page, box);
  assert.match(pdf, /2026-03-14/);
  assert.match(pdf, /pdfaid:part/);
  await page.close();
});

test("a list of pages that cannot be read is said before the export", async () => {
  const { page } = await rig.open(TEXT);
  const box = await boxOf(page);
  await box.getByLabel("Pages").fill("one");
  await box.getByRole("alert").waitFor();
  assert.ok(await box.getByRole("button", { name: "Export…" }).isDisabled());
  await box.getByLabel("Pages").fill("1");
  // Some of the pages have no tags.
  assert.ok(await box.getByLabel("Accessibility tags").isDisabled());
  assert.match(await exported(page, box), /^%PDF-/);
  await page.close();
});

test("a Typst project is asked for what its source does not say", async () => {
  const { page, folder } = await rig.open("Nothing.", { "main.typ": '#set document(title: "Waves", author: "Ana Lopes")\n= Waves\n' });
  await page.goto(page.url().replace(/&open=[^&]*/, `&open=${encodeURIComponent(join(folder, "main.typ"))}`));
  await page.waitForSelector(".sheet img");
  await menu(page, "File", "exportPdf");
  const box = page.locator("[data-pdf-dialog]");
  await box.locator(".body:not([inert])").waitFor();
  assert.equal(await box.getByLabel("Title", { exact: true }).count(), 0);
  await box.getByLabel("Anonymous file").check();
  assert.doesNotMatch(await exported(page, box), /Lopes/);
  await page.close();
});

test("a document with tracked changes says that the PDF shows them marked", async () => {
  const { page } = await rig.open(TEXT);
  await page.locator(".sheet img").first().click({ position: { x: 300, y: 200 } });
  let box = await boxOf(page);
  await box.locator("[data-pdf-changes]").waitFor({ state: "detached" });
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+Shift+T");
  await page.getByRole("dialog", { name: "Settings" }).waitFor();
  await page.keyboard.type("Ana");
  await page.keyboard.press("Enter");
  await page.getByRole("dialog", { name: "Settings" }).waitFor({ state: "detached" });
  await page.keyboard.type("New ");
  box = await boxOf(page);
  await box.getByText("The document has 1 tracked change.").waitFor();
  await page.close();
});

const EDITIONS = `+++
[editions.client]
name = "For the client"

[editions.internal]
name = "Internal"
shows = ["internal"]
+++

Question.

::: {only="internal"}
${"So.\n\n".repeat(70)}:::
`;

test("a PDF is of the first edition, unless one asks for another, for that file only", async () => {
  // More than a page of the block: the file with it is longer.
  const { page } = await rig.open(EDITIONS);
  const pagesOf = (pdf) => pdf.match(/\/Type\s*\/Page\b/g)?.length;
  let box = await boxOf(page);
  const choice = () => box.getByLabel("Edition");
  assert.deepEqual(await choice().locator("option").allInnerTexts(), ["For the client", "Internal", "Everything", "All editions"]);
  assert.equal(pagesOf(await exported(page, box)), 1);
  box = await boxOf(page);
  await choice().selectOption("Internal");
  await box.getByText("Shows the blocks tagged internal").waitFor();
  assert.ok(pagesOf(await exported(page, box)) > 1);
  // The next file may be for the client.
  box = await boxOf(page);
  assert.equal(await choice().inputValue(), "client");
  await page.keyboard.press("Escape");
  await page.close();
});

test("a document with nothing to leave out is not asked about editions", async () => {
  const { page } = await rig.open(TEXT);
  const box = await boxOf(page);
  assert.equal(await box.getByLabel("Edition").count(), 0);
  await page.close();
});
