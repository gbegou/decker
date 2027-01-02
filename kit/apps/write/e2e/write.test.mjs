// decker Write from end to end: what a person does in the window, and what it leaves
// in the document's file. What is put in a document, its drawings and the files of other formats
// are in insert.test.mjs, drawing.test.mjs and formats.test.mjs.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { TEXT, atEndOfMethod, caretAtRest, menu, save, status, unfold } from "./steps.mjs";

/** The text of a file inside a `.dkw` document file (a zip), read with the system `unzip`. */
const inside = (file, name) => execFileSync("unzip", ["-p", file, name], { encoding: "utf8" });

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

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
  // A click on the gray around the pages takes the keyboard from the document: the next key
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
  await page.getByRole("menuitemcheckbox", { name: "Source" }).click();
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
  await until(async () => (await status(page, "words")) === "8 words", "the words to be counted again");

  await page.keyboard.press("Control+Shift+z");
  await save(page);
  assert.match(await readFile(file, "utf8"), /## Results\n\nThree new words\./);
  await page.close();
});

test("typing is tracked, listed, and taken back by rejecting it", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await menu(page, "Review", "trackChanges");
  // Nobody has said who they are yet: it is asked, and the text has the keyboard again after it.
  await page.getByRole("dialog", { name: "Settings" }).waitFor();
  await page.keyboard.type("Ana");
  await page.keyboard.press("Enter");
  await page.keyboard.type(" added");
  await menu(page, "View", "toggleReview");
  const change = page.getByRole("article", { name: "Tracked change" });
  await until(async () => (await status(page, "review")) === "Tracking changes (1)", "the status bar to say so");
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
  // The card of the comment the caret is in is marked in the panel, and no more once it has left.
  const here = page.locator("[data-comment].here");
  await page.keyboard.press("Control+Home");
  await until(async () => (await here.count()) === 0, "the comment to be left");
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowLeft");
  await here.getByText("Which method?").waitFor();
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

test("the layout of a thesis is one choice, and chapters asked for in another have larger titles", async () => {
  const { page, file } = await rig.open(`+++\ntitle = "Waves"\n+++\n\n${TEXT}`);
  await menu(page, "View", "toggleDocument");
  const panel = page.getByRole("region", { name: "Document" });
  await unfold(page, "Headings");
  const size = panel.getByLabel("Heading 1 size", { exact: true });
  await panel.getByLabel("Chapter headings", { exact: true }).check();
  await until(async () => (await size.inputValue()) === "20pt", "the size of the titles of chapters");
  await panel.getByLabel(/^Base layout/).selectOption("Thesis");
  await until(async () => (await size.inputValue()) === "22pt", "the layout of a thesis");
  // The title has a page, and so has the one behind it: the text is on the third.
  await until(async () => (await page.locator(".sheet").count()) >= 3, "the pages of a thesis");
  await save(page);
  assert.match(await readFile(file, "utf8"), /base = "Thesis"/);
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
  await panel.getByLabel(/^Base layout/).selectOption("JFM");
  await unfold(page);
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

test("everything is selected in a document that ends with a list decker writes, which stays", async () => {
  const { page, file } = await rig.open("One.\n\nTwo words.\n\n::: {.contents}\n:::\n\n::: {.symbols}\n:::\n");
  await page.locator(".sheet img").first().click();
  await page.keyboard.press("Control+Home");
  await page.keyboard.press("Control+a");
  await page.locator(".selected").first().waitFor();
  await page.keyboard.press("Control+x");
  await until(async () => (await status(page, "words")) === "0 words", "the cut of both paragraphs");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.ok(!/One|Two/.test(text) && /\.contents[^]*\.symbols/.test(text), text);
  await page.close();
});

test("words are found one after the other, and replaced one by one or all at once", async () => {
  const { page, file } = await rig.open(`+++\ntitle = "Tides"\n+++\n\n${TEXT}`);
  await page.locator(".sheet img").first().click();
  await page.keyboard.press("Control+f");
  const bar = page.getByRole("search", { name: "Find and replace" });
  const count = bar.locator("[data-find=count]");
  await bar.getByRole("textbox", { name: "Find" }).fill("PARAGRAPH");
  await until(async () => (await count.innerText()) === "2 results", "the finds");
  // Every one is marked on the page, before any is gone to.
  await until(async () => (await page.locator(".found").count()) === 2, "the marks");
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
  assert.equal(await page.locator(".found").count(), 0, "the marks go with the bar");
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, /The first section\./);
  assert.match(text, /The second section\./);

  // With capitals counting, the same words are not found.
  await page.keyboard.press("Control+f");
  await bar.getByRole("textbox", { name: "Find" }).fill("SECTION");
  await until(async () => (await count.innerText()) === "2 results", "the finds");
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
  // Nothing was changed since this one, and it is said.
  await versions.getByRole("article").first().getByRole("button", { name: "Compare" }).click();
  await versions.getByText("No changes found").waitFor();
  assert.match(await readFile(file, "utf8"), /## Methods and means/);

  // Comparing with the first version shows what was typed since, in the place of the pages.
  const first = versions.getByRole("article").filter({ hasText: "First draft" });
  await first.getByRole("button", { name: "Compare" }).click();
  const comparison = page.getByRole("region", { name: "Comparison" });
  await comparison.getByText(/^Changes since First draft/).waitFor();
  const changes = comparison.getByRole("button", { name: /^(Inserted|Deleted)/ });
  await changes.filter({ hasText: "s and means" }).waitFor();
  assert.equal(await comparison.locator("[data-comparison-count]").innerText(), "2 changes marked on the pages");
  await comparison.locator(".sheet img").first().waitFor();
  await comparison.getByRole("button", { name: "Next change" }).click();
  await until(async () => (await comparison.locator("[aria-current=true]").count()) === 1, "the change to be shown");
  await comparison.locator(".sheet .selected").first().waitFor();
  assert.equal(await page.getByRole("button", { name: /^Bold/ }).isDisabled(), true);
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, "comparison.png") });
  // Typing there changes nothing, and Escape goes back to the document as it was.
  await page.keyboard.type("nothing");
  await page.keyboard.press("Escape");
  await until(async () => (await comparison.count()) === 0, "the comparison to close");
  await versions.waitFor();
  assert.equal(await status(page, "saved"), "Saved");
  assert.match(await readFile(file, "utf8"), /## Methods and means\n/);

  // Going back makes the document what it was, and keeps what it is as versions.
  await first.getByRole("button", { name: "Restore" }).click();
  await versions.getByText("Restored the version of").waitFor();
  await until(async () => (await status(page, "words")) === "8 words", "the old words");
  assert.equal(await readFile(file, "utf8"), TEXT);
  await page.close();
});

/** Whether all of something shows on the screen, with nothing over it. */
const inSight = (found) =>
  found.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const at = (y) => element.contains(document.elementFromPoint(box.left + 4, y));
    return at(box.top + 2) && at(box.bottom - 2);
  });

test("two people share a document: one joins, edits and sends, the other receives tracked changes", async () => {
  const shared = join(await mkdtemp(join(tmpdir(), "decker-shared-")), "place");

  // Ana shares her document with a folder both reach, and sends it there.
  const ana = await rig.open(TEXT);
  await ana.page.setViewportSize({ width: 1024, height: 640 });
  await menu(ana.page, "View", "toggleVersions");
  const hers = ana.page.getByRole("region", { name: "Sharing" });
  await hers.getByPlaceholder("Folder or web address").fill(shared);
  await hers.getByRole("button", { name: "Share", exact: true }).click();
  await hers.getByText("Shared at").waitFor();
  await hers.getByText("nothing is there until you click Send").waitFor();

  // Ben joins from the start screen: his copy goes in a folder of his.
  const ben = await rig.open(TEXT);
  await ben.page.goto(ben.page.url().replace(/&open=[^&]*/, ""));
  await ben.page.getByLabel("Your name", { exact: true }).fill("Ben");
  await ben.page.getByLabel("Your name", { exact: true }).press("Tab");
  await ben.page.getByRole("button", { name: "Join shared document…" }).click();
  await ben.page.getByPlaceholder("Folder or web address").fill(shared);
  const copy = join(await mkdtemp(join(tmpdir(), "decker-ben-")), "paper.dkw");
  await ben.page.getByRole("button", { name: "Download copy…" }).click();
  // He is too early: he is told what is missing, and once Ana has sent, the same place and the same file do.
  await ben.page.getByText("Nothing has been sent to this address yet.").waitFor();
  await hers.getByRole("button", { name: "Send" }).click();
  await hers.getByText("Sent", { exact: true }).waitFor();
  assert.equal(await hers.getByText("nothing is there until you click Send").count(), 0);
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
  // What to do about them is said over the pages, where nothing can hide it.
  const received = ana.page.locator(".question").getByText("Received the changes from Ben.");
  await received.waitFor();
  await until(() => inSight(received), "what was received to be in sight");
  if (process.env.DECKER_PICTURES) await ana.page.screenshot({ path: join(process.env.DECKER_PICTURES, "received.png") });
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

test("the address a document came with is shown, and used only once agreed to", async () => {
  const elsewhere = await mkdtemp(join(tmpdir(), "decker-elsewhere-"));
  const place = elsewhere.replaceAll("\\", "/");
  const stranger = await rig.open(TEXT, {
    ".git/HEAD": "ref: refs/heads/main\n",
    ".git/config": `[remote "origin"]\n\turl = "${place}"\n`,
    ".git/objects/kept": "",
    ".git/refs/kept": "",
  });
  await menu(stranger.page, "View", "toggleVersions");
  const box = stranger.page.getByRole("region", { name: "Sharing" });
  await box.getByText("This document came with this folder or web address.").waitFor();
  assert.equal(await box.getByPlaceholder("Folder or web address").inputValue(), place);
  assert.equal(await box.getByRole("button", { name: "Receive changes" }).count(), 0);
  await box.getByRole("button", { name: "Use address" }).click();
  await box.getByText("Shared at").waitFor();
  await box.getByRole("button", { name: "Receive changes" }).waitFor();
  await stranger.page.close();
});

test("a document kept as a file is saved as a folder and back, with a name typed without an ending", async () => {
  const { page, folder: mine } = await rig.open(TEXT);
  const place = await mkdtemp(join(tmpdir(), "decker-convert-"));
  // As a folder: the name is used as typed.
  const folder = join(place, "Thèse folder");
  let proposed;
  page.once("dialog", (dialog) => ((proposed = dialog.defaultValue()), dialog.accept(folder)));
  await menu(page, "File", "saveAsFolder");
  await until(async () => (await readFile(join(folder, "document.md"), "utf8").catch(() => "")).includes("second paragraph"), "the folder to be written");
  assert.equal(proposed, basename(mine));
  // The window goes on with the copy.
  await until(async () => (await page.title()).includes("Thèse folder"), "the copy to be open");
  // As a file: the ending is added.
  const typed = join(place, "Thèse");
  page.once("dialog", (dialog) => dialog.accept(typed));
  await menu(page, "File", "saveAs");
  await until(async () => (await readFile(`${typed}.dkw`).catch(() => Buffer.alloc(0))).length > 0, "the file to be written");
  assert.match(inside(`${typed}.dkw`, "document.md"), /second paragraph/);
  await page.close();
});
