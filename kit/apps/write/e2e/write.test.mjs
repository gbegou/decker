// decker Write from end to end: what a person does in the window, and what it leaves
// in the document's file.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { firstSheet } from "../../ui/e2e/page.mjs";

/** The text of a file inside a `.dkw` document file (a zip), read with the system `unzip`. */
const inside = (file, name) => execFileSync("unzip", ["-p", file, name], { encoding: "utf8" });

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

test("a document just opened is typed in at once, without a click", async () => {
  const { page } = await rig.open("One.\n");
  await page.locator(".caret").waitFor();
  await page.keyboard.type("Hello there ");
  await until(async () => (await status(page, "words")) === "3 words", "the typed words");
  // A click on the grey around the pages takes the keyboard from the document: the next key
  // gives it back.
  await page.evaluate(() => document.activeElement.blur());
  await page.keyboard.type("you ");
  await until(async () => (await status(page, "words")) === "4 words", "the words typed after");
  await page.close();
});

test("typing works after a composition that never ended", async () => {
  // A dead key (^ on a French keyboard) starts a composition; when the window loses the
  // keyboard in the middle, the browser may never say it ended.
  const { page } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.locator("textarea.field").dispatchEvent("compositionstart");
  await page.keyboard.type("s and means");
  await until(async () => (await status(page, "words")) === "10 words", "the typed words");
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
    if (!moved) return null;
    // A key sent before may still move it: it is there once a second look finds it there.
    await new Promise((resolve) => setTimeout(resolve, 100));
    const again = await page.locator(".caret").boundingBox();
    return again && Math.abs(again.x - box.x) < 0.5 && Math.abs(again.y - box.y) < 0.5 ? box : null;
  }, "the caret to move");
}

/** The box of the caret once it has stopped moving: every key sent has been answered. */
async function caretAtRest(page) {
  let last = null;
  return until(async () => {
    const box = await page.locator(".caret").boundingBox();
    const still = box && last && Math.abs(box.x - last.x) < 0.5 && Math.abs(box.y - last.y) < 0.5;
    last = box;
    // Looked at again after a moment longer than a key takes to come back.
    if (!still) await new Promise((resolve) => setTimeout(resolve, 250));
    return still ? box : null;
  }, "the caret to rest");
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
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.getByRole("menuitem", { name: "Source" }).click();
  const source = page.getByLabel("Document source");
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
  await page.close();
});

test("an at sign offers the labels and the works, and the chosen one is put in the line", async () => {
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

  // A work of the bibliography, taken with a click.
  await page.keyboard.type(" and @kn");
  await until(async () => (await offers.count()) === 1, "the work to be offered");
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

/**
 * Picks a command in a menu of the menu bar. The command is named by its id (see
 * src/commands.ts): what an item reads also holds its shortcut.
 */
async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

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

test("typing is tracked, listed, and taken back by rejecting it", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await menu(page, "Review", "trackChanges");
  // Nobody has said who they are yet: it is asked, and the text has the keyboard again after it.
  await page.getByRole("dialog", { name: "Your name" }).waitFor();
  await page.keyboard.type("Ana");
  await page.keyboard.press("Enter");
  await page.keyboard.type(" added");
  await menu(page, "View", "toggleReview");
  const change = page.getByRole("article", { name: "Tracked change" });
  await change.getByText("added").waitFor();
  await save(page);
  // The file keeps the change as a change: who made it is written with it.
  const tracked = await readFile(file, "utf8");
  assert.match(tracked, /track_changes = true/);
  assert.match(tracked, /added/);

  await change.getByRole("button", { name: "Reject" }).click();
  await page.getByText("No tracked changes or comments.").waitFor();
  await save(page);
  assert.doesNotMatch(await readFile(file, "utf8"), /added/);
  await page.close();
});

test("a command given right after a key acts on what the key selected", async () => {
  const { page } = await rig.open(TEXT);
  await atEndOfMethod(page);
  // No wait between the keys: the window has not heard of the selection yet.
  await page.keyboard.press("Shift+Home");
  await page.keyboard.press("Control+Alt+m");
  await page.keyboard.type("Say which.");
  // The letters went in the comment, not over the selected words.
  const field = page.getByRole("textbox", { name: "Comment" });
  await until(async () => (await field.count()) === 1 && (await field.inputValue()) === "Say which.", "the comment");
  await page.keyboard.press("Enter");
  await page.getByRole("article", { name: "Comment" }).getByText("“Method”").waitFor();
  await page.close();
});

test("a comment is written on selected words, answered, and saved", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  // Nothing is selected yet: there is nothing to comment on.
  await page.getByRole("menuitem", { name: "Review", exact: true }).click();
  assert.equal(await page.locator("[data-menu-command=addComment]").isDisabled(), true);
  await page.getByRole("menuitem", { name: "Review", exact: true }).click();

  await page.keyboard.press("Shift+Control+ArrowLeft");
  await menu(page, "Review", "addComment");
  await page.getByRole("textbox", { name: "Comment" }).fill("Which method?");
  await page.keyboard.press("Enter");
  const comment = page.getByRole("article", { name: "Comment" });
  await comment.getByText("“Method”").waitFor();
  await comment.getByRole("textbox", { name: "Reply" }).fill("The usual one.");
  await comment.getByRole("textbox", { name: "Reply" }).press("Enter");
  await comment.getByText("The usual one.").waitFor();
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /Which method\?/);
  assert.match(text, /The usual one\./);

  await comment.getByRole("button", { name: "Delete" }).click();
  await page.getByText("No tracked changes or comments.").waitFor();
  await page.close();
});

test("the command palette finds a command by a few letters and runs it", async () => {
  const { page } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("Control+Shift+p");
  await page.getByRole("dialog").waitFor();
  await page.keyboard.type("select al");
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
  await page.getByRole("menuitem", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Export as PDF…" }).click();
  const pdf = await until(() => readFile(target).catch(() => null), "the PDF file");
  assert.equal(pdf.subarray(0, 5).toString(), "%PDF-");
  await page.close();
});

test("a document that cannot be opened says why", async () => {
  const { page } = await rig.open(TEXT);
  await page.goto(page.url().replace(/open=[^&]*/, "open=/nowhere/at/all"));
  await page.getByRole("alert").waitFor();
  assert.match(await page.getByRole("alert").innerText(), /Could not open/);
  await page.close();
});

test("the start screen makes a new document, signed with the name given there", async () => {
  const { page, folder } = await rig.open(TEXT);
  // The start screen: the page without a document to open.
  await page.goto(page.url().replace(/&open=[^&]*/, ""));
  await page.getByLabel("Your name", { exact: true }).fill("Ana");
  await page.getByLabel("Your name", { exact: true }).press("Tab");
  // The document opened a moment ago is offered again.
  await page.getByRole("navigation", { name: "Recent" }).getByText(folder).waitFor();

  const fresh = join(await mkdtemp(join(tmpdir(), "decker-new-")), "tank");
  // In a browser the folder is asked with a prompt: the test answers it.
  page.once("dialog", (dialog) => dialog.accept(fresh));
  await page.getByRole("button", { name: "New document…" }).click();
  await page.waitForSelector(".sheet img");
  // No ending was typed: the box adds `.dkw`, and the document is one file.
  const file = `${fresh}.dkw`;
  await until(async () => (await readFile(file).catch(() => Buffer.alloc(0))).length > 0, "the file to be made");
  // The new document is named after its file.
  assert.match(inside(file, "document.md"), /title = "tank"/);

  await page.locator(".sheet img").first().click();
  await menu(page, "Review", "trackChanges");
  await page.keyboard.type("Deep");
  await save(page);
  await until(async () => /Ana/.test(inside(file, "document.md")), "the change to be in the file");

  // Back on the start screen, the new document comes first among those opened lately.
  await page.goto(page.url());
  const lately = page.getByRole("navigation", { name: "Recent" }).getByRole("button");
  assert.match(await lately.first().innerText(), /tank/);
  await lately.nth(1).click();
  await page.waitForSelector(".sheet img");
  assert.equal(await status(page, "words"), "8 words");
  await page.close();
});

test("the title block and the layout are set in the panel of the document", async () => {
  const { page, file } = await rig.open(TEXT);
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  await panel.getByRole("textbox", { name: "Title", exact: true }).fill("Deep water");
  await panel.getByRole("textbox", { name: "Title", exact: true }).press("Tab");
  await panel.getByRole("button", { name: "Add author" }).click();
  await panel.getByRole("textbox", { name: "Author name", exact: true }).fill("Ana Diaz");
  await panel.getByRole("textbox", { name: "Author name", exact: true }).press("Tab");
  // The name of a choice holds the words of its options: it is not matched exactly.
  await panel.getByLabel("Columns").selectOption("2");
  await panel.getByLabel(/^Template/).selectOption("JFM");
  // Every field of the layout found its value: none shows a value that is not there.
  await until(async () => (await panel.getByLabel("Text size", { exact: true }).inputValue()) === "10pt", "the layout of the journal");
  for (const field of await panel.locator("fieldset input:not([type]), fieldset select").all()) {
    assert.notEqual(await field.inputValue(), "undefined");
  }
  if (process.env.DECKER_SHOT) await page.screenshot({ path: process.env.DECKER_SHOT });
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /title = "Deep water"/);
  assert.match(text, /Ana Diaz/);
  assert.match(text, /base = "JFM"/);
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
  await panel.getByLabel("Language", { exact: true }).press("Tab");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /lemma/);
  assert.match(text, /Ana/);
  assert.match(text, /```python\nprint\(1\)\n  # twice\n```/);
  await page.close();
});

test("words are copied and pasted, text from elsewhere is pasted plain, and a cut comes back", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("Shift+Control+ArrowLeft");
  // The word shows as selected: there is something to copy.
  await page.locator(".selected").first().waitFor();
  await page.keyboard.press("Control+c");
  await until(() => page.evaluate(() => navigator.clipboard.readText()).then((text) => text === "Method"), "the copy");
  await page.keyboard.press("Control+End");
  await page.keyboard.press("Control+v");
  // The word is pasted right after the full stop: the count of words stays, the file changes.
  await save(page);
  assert.match(await readFile(file, "utf8"), /The second paragraph\.Method\n$/);

  // Text from another program: its stars stay stars, each of its lines is a paragraph.
  await page.evaluate(() => navigator.clipboard.writeText(" a *b*\nlast line"));
  await page.keyboard.press("Control+v");
  await until(async () => (await status(page, "words")) === "12 words", "the pasted lines");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /The second paragraph\.Method\n\na \\\*b\\\*\n\nlast line\n$/);

  // Everything is cut, and pasted back as it was.
  await page.keyboard.press("Control+a");
  await page.locator(".selected").first().waitFor();
  await page.keyboard.press("Control+x");
  await until(async () => (await status(page, "words")) === "0 words", "the cut");
  await page.keyboard.press("Control+v");
  await until(async () => (await status(page, "words")) === "12 words", "the paste of what was cut");
  await save(page);
  assert.equal(await readFile(file, "utf8"), text);
  await page.close();
});

test("words are found one after the other, and replaced one by one or all at once", async () => {
  const { page, file } = await rig.open(`+++\ntitle = "Tides"\n+++\n\n${TEXT}`);
  await page.locator(".sheet img").first().click();
  await page.keyboard.press("Control+f");
  const bar = page.getByRole("search", { name: "Find and replace" });
  const count = bar.locator("[data-find=count]");
  await bar.getByRole("textbox", { name: "Find" }).fill("PARAGRAPH");
  await until(async () => (await count.innerText()) === "0 of 2", "the finds");
  // Enter goes to the first one, which shows as selected in the page.
  await page.keyboard.press("Enter");
  await until(async () => (await count.innerText()) === "1 of 2", "the first find");
  await page.locator(".selected").first().waitFor();

  await bar.getByRole("textbox", { name: "Replace with" }).fill("section");
  await bar.getByRole("button", { name: "Replace", exact: true }).click();
  await until(async () => (await count.innerText()) === "1 of 1", "the find that is left");
  await bar.getByRole("button", { name: "Replace all" }).click();
  await until(async () => (await count.innerText()) === "No results", "nothing left to find");
  await page.keyboard.press("Escape");
  // The bar goes when the window has drawn again, not at the key itself.
  await until(async () => (await bar.count()) === 0, "the bar to close");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /The first section\./);
  assert.match(text, /The second section\./);

  // With capitals counting, the same words are not found.
  await page.keyboard.press("Control+f");
  await bar.getByRole("textbox", { name: "Find" }).fill("SECTION");
  await until(async () => (await count.innerText()) === "0 of 2", "the finds");
  await bar.getByLabel("Match case").check();
  await until(async () => (await count.innerText()) === "No results", "no find with these capitals");

  // The title is not in the finds; the bar says so, and opens the panel where it is written.
  await bar.getByRole("textbox", { name: "Find" }).fill("Tides");
  await bar.getByRole("button", { name: "Show in title block" }).click();
  await until(() => page.evaluate(() => document.activeElement?.closest("[data-pane=whole]") !== null), "the panel of the title");
  // It is replaced there too, which leaves nothing to say.
  await bar.getByRole("textbox", { name: "Replace with" }).fill("Waves");
  await bar.getByRole("button", { name: "Replace in title block" }).click();
  await until(async () => (await bar.locator("[data-find=title-block]").count()) === 0, "the title without these words");
  // The shortcut comes back to the bar from the panel.
  await page.locator("[data-pane=whole] input, [data-pane=whole] textarea").first().focus();
  await page.keyboard.press("Control+f");
  assert.equal(await bar.getByRole("textbox", { name: "Find" }).evaluate((field) => field === document.activeElement), true);
  await save(page);
  assert.match(await readFile(file, "utf8"), /title = "Waves"/);
  await page.close();
});

test("a version is saved, compared with as tracked changes, and gone back to", async () => {
  const { page, file } = await rig.open(TEXT);
  await menu(page, "View", "toggleVersions");
  const versions = page.getByRole("region", { name: "Versions" });
  await versions.getByText("No versions yet").waitFor();

  // The first version, with a note.
  await versions.getByPlaceholder("Description").fill("First draft");
  await versions.getByRole("button", { name: "Save version" }).click();
  await versions.getByText("First draft").waitFor();
  await versions.getByText("No changes since the last version").waitFor();

  // Words are typed; the second version saves the document too.
  await atEndOfMethod(page);
  await page.keyboard.type("s and means");
  await until(async () => (await status(page, "saved")) === "Not saved", "the change to be shown");
  await versions.getByRole("button", { name: "Save version" }).click();
  await until(async () => (await versions.getByRole("article").count()) === 2, "the second version");
  assert.match(await readFile(file, "utf8"), /## Methods and means/);

  // Comparing with the first version lists what was typed since as a change.
  const first = versions.getByRole("article").filter({ hasText: "First draft" });
  await first.getByRole("button", { name: "Compare" }).click();
  const review = page.getByRole("region", { name: "Changes and comments" });
  await review.getByText("s and means").waitFor();
  // One undo takes the marks away.
  await page.keyboard.press("Control+z");
  await review.getByText("No tracked changes or comments.").waitFor();

  // Going back makes the document what it was, and keeps what it is as versions.
  await first.getByRole("button", { name: "Restore" }).click();
  await versions.getByText("Restored the version of").waitFor();
  await until(async () => (await status(page, "words")) === "8 words", "the old words");
  assert.equal(await readFile(file, "utf8"), TEXT);
  await page.close();
});

test("two people share a document: one joins, edits and sends, the other receives tracked changes", async () => {
  const shared = join(await mkdtemp(join(tmpdir(), "decker-shared-")), "place");

  // Ana shares her document with a folder both reach, and sends it there.
  const ana = await rig.open(TEXT);
  await menu(ana.page, "View", "toggleVersions");
  const hers = ana.page.getByRole("region", { name: "Sharing" });
  await hers.getByPlaceholder("Shared folder or URL").fill(shared);
  await hers.getByRole("button", { name: "Share", exact: true }).click();
  await hers.getByText("Shared at").waitFor();
  await hers.getByRole("button", { name: "Send" }).click();
  await hers.getByText("Sent", { exact: true }).waitFor();

  // Ben joins from the start screen: his copy goes in a folder of his.
  const ben = await rig.open(TEXT);
  await ben.page.goto(ben.page.url().replace(/&open=[^&]*/, ""));
  await ben.page.getByLabel("Your name", { exact: true }).fill("Ben");
  await ben.page.getByLabel("Your name", { exact: true }).press("Tab");
  await ben.page.getByRole("button", { name: "Join shared document…" }).click();
  await ben.page.getByPlaceholder("Shared folder or URL").fill(shared);
  const copy = join(await mkdtemp(join(tmpdir(), "decker-ben-")), "paper.dkw");
  ben.page.once("dialog", (dialog) => dialog.accept(copy));
  await ben.page.getByRole("button", { name: "Download copy…" }).click();
  await ben.page.waitForSelector(".sheet img");
  assert.equal(inside(copy, "document.md"), TEXT);

  // He adds words and sends: what he typed is saved as a version on the way.
  await atEndOfMethod(ben.page);
  await ben.page.keyboard.type("s and means");
  await until(async () => (await status(ben.page, "saved")) === "Not saved", "the change to be shown");
  await menu(ben.page, "View", "toggleVersions");
  const his = ben.page.getByRole("region", { name: "Sharing" });
  await his.getByRole("button", { name: "Send" }).click();
  await his.getByText("Sent", { exact: true }).waitFor();

  // Ana receives: Ben's words are a tracked change under his name, which she accepts.
  await hers.getByRole("button", { name: "Receive changes" }).click();
  await hers.getByText("Received the changes from Ben.").waitFor();
  const change = ana.page.getByRole("article", { name: "Tracked change" });
  await change.getByText("Methods and means").waitFor();
  assert.match(await change.first().innerText(), /Ben/);
  await menu(ana.page, "Review", "acceptAll");
  await save(ana.page);
  assert.match(await readFile(ana.file, "utf8"), /## Methods and means/);
  // There is nothing more to receive.
  await hers.getByRole("button", { name: "Receive changes" }).click();
  await hers.getByText("No new changes").waitFor();
  await ana.page.close();
  await ben.page.close();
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
  const remarks = page.getByRole("region", { name: "Problems" });
  await remarks.getByText("unknown variable: nothing").waitFor();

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
  const remarks = page.getByRole("list", { name: "Parts not imported" });
  await remarks.getByText("nosuchcommand").waitFor();
  page.off("dialog", answer);
  assert.match(inside(target, "document.md"), /Imported words\./);
  await page.close();
});

test("an export says what it could not write", async () => {
  const { page } = await rig.open("A formula $nope(1)$ that LaTeX is not told.\n");
  const target = join(await mkdtemp(join(tmpdir(), "decker-export-")), "paper-latex");
  page.once("dialog", (dialog) => dialog.accept(target));
  await menu(page, "File", "exportLatex");
  const remarks = page.getByRole("list", { name: "Parts not exported" });
  await remarks.getByText("Could not convert a formula to LaTeX").waitFor();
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

/** The elements of the drawing being edited, back to front. */
const drawn = (page) => page.locator("[data-testid=drawing] rect.frame[data-element]").evaluateAll((all) => all.map((one) => one.dataset.element));

/** The text of the SVG picture of the first page of the document. */
const firstPage = firstSheet;

/**
 * The middle of an element of the drawing, in the page, once it has stopped moving. A
 * drawing that has just opened is first laid out at a guessed size, and the area that
 * holds it reports its real size a moment later: a place taken before that is no longer
 * the element's when the mouse comes there. So the box is read again at each frame until
 * three reads in a row agree.
 */
async function middleOfDrawn(page, element) {
  const frame = page.locator(`[data-testid=drawing] rect.frame[data-element="${element}"]`);
  return frame.evaluate(
    (one) =>
      new Promise((resolve) => {
        const read = () => {
          const { x, y, width, height } = one.getBoundingClientRect();
          return `${x},${y},${width},${height}`;
        };
        let last = "";
        let same = 0;
        const look = () => {
          const now = read();
          same = now === last ? same + 1 : 0;
          last = now;
          if (same < 3) return requestAnimationFrame(look);
          const [x, y, width, height] = now.split(",").map(Number);
          resolve({ x: x + width / 2, y: y + height / 2 });
        };
        look();
      }),
  );
}

test("a drawing is inserted, drawn on the canvas, shown on the page, saved, and edited again with undo", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  const drawingFile = join(folder, "figures", "drawing-1.drawing", "presentation.toml");
  const before = await firstPage(page);
  await atEndOfMethod(page);
  await menu(page, "Insert", "insertDrawing");
  const drawing = page.locator("[data-testid=drawing]");
  await drawing.locator(".sheet img").waitFor();

  // A rectangle, then a text box typed in on the canvas, as in decker Stage.
  await drawing.locator("[data-command=insertRectangle]").click();
  await until(async () => (await drawn(page)).length === 1, "the rectangle");
  await drawing.locator("[data-command=insertTextBox]").click();
  await page.locator("[data-editing]").waitFor();
  await page.keyboard.type("Pump");
  await page.keyboard.press("Escape");
  await until(async () => (await drawn(page)).length === 2, "the text box");

  // Done: the drawing is saved and the page shows it.
  await drawing.locator("[data-command=closeDrawing]").click();
  await drawing.waitFor({ state: "detached" });
  await until(async () => (await firstPage(page)) !== before && (await firstPage(page)).includes("<image"), "the drawing on the page");
  await until(async () => /text = "Pump"/.test(await readFile(drawingFile, "utf8")), "the drawing to be saved");
  const toml = await readFile(drawingFile, "utf8");
  assert.match(toml, /type = "shape"/);
  assert.match(toml, /text = "Pump"/);
  await save(page);
  assert.match(await readFile(file, "utf8"), /!\[\]\(figures\/drawing-1\.drawing\)/);

  // Opened again from the figure still selected: the rectangle is moved, the move
  // undone and done again with the drawing's own undo.
  await menu(page, "Insert", "editDrawing");
  await drawing.locator(".sheet img").waitFor();
  await until(async () => (await drawn(page)).length === 2, "the elements of the drawing");
  const rectangle = (await drawn(page))[0];
  const middle = await middleOfDrawn(page, rectangle);
  await page.mouse.click(middle.x, middle.y);
  const left = page.locator('[data-field="rect.x"]');
  await left.waitFor();
  const start = Number(await left.inputValue());
  await page.mouse.move(middle.x, middle.y);
  await page.mouse.down();
  await page.mouse.move(middle.x - 60, middle.y + 20, { steps: 8 });
  await page.mouse.up();
  await until(async () => Number(await left.inputValue()) < start - 10, "the rectangle to move left");
  const moved = Number(await left.inputValue());
  await page.keyboard.press("Control+z");
  await until(async () => Number(await left.inputValue()) === start, "the move to be undone");
  await page.keyboard.press("Control+Shift+z");
  await until(async () => Number(await left.inputValue()) === moved, "the move to be done again");
  await drawing.locator("[data-command=closeDrawing]").click();
  await drawing.waitFor({ state: "detached" });
  // The field shows the place rounded; the file has it exact.
  const lefts = async () => [...(await readFile(drawingFile, "utf8")).matchAll(/rect = \[([\d.-]+)/g)].map((found) => Number(found[1]));
  await until(async () => (await lefts()).some((place) => Math.abs(place - moved) < 0.06), "the drawing to be saved");
  await page.close();
});

test("a document kept as a file is saved as a folder and back, with a name typed without an ending", async () => {
  const { page } = await rig.open(TEXT);
  const place = await mkdtemp(join(tmpdir(), "decker-convert-"));
  // As a folder: the name is used as typed.
  const folder = join(place, "Thèse folder");
  page.once("dialog", (dialog) => dialog.accept(folder));
  await menu(page, "File", "saveAsFolder");
  await until(async () => (await readFile(join(folder, "document.md"), "utf8").catch(() => "")).includes("second paragraph"), "the folder to be written");
  // The window opens the copy: its menus are made anew, and are used only then.
  await until(async () => (await page.title()).includes("Thèse folder"), "the copy to be open");
  // As a file: the ending is added.
  const typed = join(place, "Thèse");
  page.once("dialog", (dialog) => dialog.accept(typed));
  await menu(page, "File", "saveAs");
  await until(async () => (await readFile(`${typed}.dkw`).catch(() => Buffer.alloc(0))).length > 0, "the file to be written");
  assert.match(inside(`${typed}.dkw`, "document.md"), /second paragraph/);
  await page.close();
});
