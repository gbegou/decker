// decker Write from end to end: what a person does in the window, and what it leaves
// in the document's file.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

const TEXT = `# Introduction

The first paragraph.

## Method

The second paragraph.
`;

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The text of the status bar's part with a name. */
const status = (page, name) => page.locator(`[data-status=${name}]`).innerText();

/**
 * Saves with the keyboard and waits for the file to be written. It first waits for the
 * window to know that there is something to save: what was just typed may still be
 * on its way to the session.
 */
async function save(page) {
  await until(async () => (await status(page, "saved")) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await status(page, "saved")) === "Saved", "the document to be saved");
}

/** Puts the caret at the end of the heading "Method", through the outline. */
async function atEndOfMethod(page) {
  await page.getByRole("button", { name: "Method" }).click();
  await page.keyboard.press("End");
}

test("a document opens with its pages and its outline", async () => {
  const { page } = await rig.open(TEXT);
  assert.equal(await status(page, "pages"), "1 page");
  assert.equal(await status(page, "words"), "8 words");
  assert.equal(await status(page, "saved"), "Saved");
  const outline = await page.locator("nav button").allInnerTexts();
  assert.deepEqual(outline, ["Introduction", "Method"]);
  await page.close();
});

test("typing changes the page, and saving writes the file", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.type("s and means");
  await until(async () => (await status(page, "words")) === "10 words", "the new word count");
  assert.equal(await status(page, "saved"), "Not saved");
  // The outline follows the document.
  await until(async () => (await page.locator("nav button").allInnerTexts())[1] === "Methods and means");

  await save(page);
  assert.match(await readFile(file, "utf8"), /## Methods and means/);
  await page.close();
});

test("a selection is made bold from the keyboard and from the toolbar", async () => {
  const { page, file } = await rig.open(TEXT);
  const bold = page.locator("[data-command=bold]");
  await atEndOfMethod(page);
  // Down goes into the paragraph under the heading; the word at its end is selected.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("Control+Shift+ArrowLeft");
  await until(async () => (await page.locator(".selected").count()) > 0, "the selection to be painted");
  assert.equal(await bold.getAttribute("aria-pressed"), "false");

  await page.keyboard.press("Control+b");
  await until(async () => (await bold.getAttribute("aria-pressed")) === "true", "the button to be on");
  await save(page);
  assert.match(await readFile(file, "utf8"), /The second \*\*paragraph\*\*\./);

  // The button takes the bold away again, and the keyboard stays in the document.
  await bold.click();
  await until(async () => (await bold.getAttribute("aria-pressed")) === "false", "the button to be off");
  await save(page);
  assert.match(await readFile(file, "utf8"), /The second paragraph\./);
  await page.close();
});

test("undo takes typing back and redo brings it again", async () => {
  const { page } = await rig.open(TEXT);
  const undo = page.locator("[data-command=undo]");
  assert.equal(await undo.isDisabled(), true);
  await atEndOfMethod(page);
  await page.keyboard.type(" one two");
  await until(async () => (await status(page, "words")) === "10 words");
  await page.keyboard.press("Control+z");
  await until(async () => (await status(page, "words")) === "8 words", "the typing to be undone");
  await page.keyboard.press("Control+Shift+z");
  await until(async () => (await status(page, "words")) === "10 words", "the typing to be redone");
  await page.close();
});

/** The box of the caret on screen, once it is elsewhere than `before`. */
function caretAwayFrom(page, before) {
  return until(async () => {
    const box = await page.locator(".caret").boundingBox();
    const moved = box && (!before || Math.abs(box.x - before.x) > 1 || Math.abs(box.y - before.y) > 1);
    return moved ? box : null;
  }, "the caret to move");
}

test("a click puts the caret where the person points", async () => {
  const { page } = await rig.open(TEXT);
  // The caret is first put by the keyboard, to learn where the paragraph is on screen.
  await atEndOfMethod(page);
  const heading = await caretAwayFrom(page, null);
  await page.keyboard.press("ArrowDown");
  const below = await caretAwayFrom(page, heading);
  await page.keyboard.press("Home");
  const start = await caretAwayFrom(page, below);
  await page.keyboard.press("End");
  const end = await caretAwayFrom(page, start);
  assert.ok(end.x > start.x + 50, "the line has some length");

  // A click in the middle of the line puts the caret between its two ends.
  const middle = { x: (start.x + end.x) / 2, y: start.y + start.height / 2 };
  await page.mouse.click(middle.x, middle.y);
  const clicked = await caretAwayFrom(page, end);
  assert.ok(Math.abs(clicked.x - middle.x) < 8, "the caret is at the click");
  assert.ok(Math.abs(clicked.y - start.y) < 1, "on the same line");

  // A double click selects the word under it.
  await page.mouse.dblclick(middle.x, middle.y);
  await until(async () => (await page.locator(".selected").count()) > 0, "the word to be selected");
  await page.close();
});

test("the paragraph style follows the caret and changes the block", async () => {
  const { page, file } = await rig.open(TEXT);
  const style = page.getByLabel("Paragraph style");
  await atEndOfMethod(page);
  await until(async () => (await style.inputValue()) === "heading2", "the style of the heading");
  await page.keyboard.press("ArrowDown");
  await until(async () => (await style.inputValue()) === "paragraph", "the style of the paragraph");

  await style.selectOption("numbers");
  // The keyboard is back in the document: typing goes on in the item.
  await page.keyboard.type("!");
  await save(page);
  assert.match(await readFile(file, "utf8"), /^1\. .*!/m);
  await page.close();
});

test("the document is edited as source, and the pages and the source follow each other", async () => {
  const { page, file } = await rig.open(TEXT);
  await page.locator("[data-command=toggleSource]").click();
  const source = page.getByLabel("Source of the document");
  await until(async () => (await source.innerText()).includes("## Method"), "the source to show");

  // Typed in the source: a new section at the end. The outline, made from the
  // document, shows it; so the session has read the source.
  await source.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("\n## Results\n\nThree new words.\n");
  await until(async () => (await page.locator("nav button").allInnerTexts()).includes("Results"), "the new section");
  await until(async () => (await status(page, "words")) === "12 words", "the new words to be counted");

  // Typed in the pages: the source follows.
  await atEndOfMethod(page);
  await page.keyboard.type("s");
  await until(async () => (await source.innerText()).includes("## Methods"), "the source to follow the pages");

  // One undo in the pages takes the typing back, the next one the edit of the source.
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+z");
  await until(async () => !(await source.innerText()).includes("Results"), "the edit of the source to be undone");
  assert.equal(await status(page, "words"), "8 words");

  await page.keyboard.press("Control+Shift+z");
  await save(page);
  assert.match(await readFile(file, "utf8"), /## Results\n\nThree new words\./);
  await page.close();
});

test("the command palette finds a command by a few letters and runs it", async () => {
  const { page } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("Control+Shift+p");
  await page.getByRole("dialog").waitFor();
  await page.keyboard.type("sel a");
  const offered = page.getByRole("dialog").getByRole("option");
  assert.deepEqual(await offered.allInnerTexts(), ["Select all\nCtrl+A"]);
  await page.keyboard.press("Enter");
  // The palette is gone, the whole document is selected, and typing replaces it.
  await until(async () => (await page.locator(".selected").count()) > 3, "everything to be selected");
  assert.equal(await page.getByRole("dialog").count(), 0);
  await page.keyboard.type("Gone");
  await until(async () => (await status(page, "words")) === "1 word", "the typing to replace everything");
  await page.close();
});

test("the pages are written as a PDF", async () => {
  const { page, folder } = await rig.open(TEXT);
  const target = join(folder, "out.pdf");
  // In a browser the path is asked with a prompt: the test answers it.
  page.once("dialog", (dialog) => dialog.accept(target));
  await page.locator("[data-command=exportPdf]").click();
  const pdf = await until(() => readFile(target).catch(() => null), "the PDF file");
  assert.equal(pdf.subarray(0, 5).toString(), "%PDF-");
  await page.close();
});

test("a document that cannot be opened says why", async () => {
  const { page } = await rig.open(TEXT);
  await page.goto(page.url().replace(/open=[^&]*/, "open=/nowhere/at/all"));
  await page.getByRole("alert").waitFor();
  assert.match(await page.getByRole("alert").innerText(), /could not be opened/);
  await page.close();
});
