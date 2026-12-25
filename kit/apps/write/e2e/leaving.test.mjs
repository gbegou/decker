// decker Write from end to end: leaving a document. Whatever takes the window elsewhere (Close,
// Open, New, an import) asks first what becomes of the changes that are not saved, and what the
// person answers is done: nothing is asked again at the next opening.

import assert from "node:assert/strict";
import { mkdtemp, readFile, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

const TEXT = "The tide moves water.\n";
const status = (page, name) => page.locator(`[data-status=${name}]`).innerText();
const question = (page) => page.getByRole("alertdialog");
const startScreen = (page) => page.getByRole("button", { name: "New document…" });
const exists = (path) => stat(path).then(() => true, () => false);

/** Types at the end of the document, without waiting: the question must know of it all the same. */
async function type(page, words) {
  await page.locator(".sheet").first().click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type(words);
}

/** A second document to open. */
async function other() {
  const folder = await mkdtemp(join(tmpdir(), "decker-other-"));
  await writeFile(join(folder, "document.md"), "Another one, longer than the first.\n");
  return folder;
}

test("a document without changes closes at once, and the start screen opens it again", async () => {
  const { page, folder } = await rig.open(TEXT);
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator("[data-menu-command=closeFile]").click();
  await startScreen(page).waitFor();
  assert.equal(await page.title(), "decker Write");
  assert.equal(await question(page).count(), 0);
  await page.locator("button.recent", { hasText: folder.split("/").at(-1) }).click();
  await page.waitForSelector(".sheet img");
  await page.close();
});

test("Close asks about unsaved changes: Cancel stays, Don't save drops them for good", async () => {
  const { page, file, folder } = await rig.open(TEXT);
  await type(page, " Sand too.");
  await page.keyboard.press("Control+w");
  await question(page).waitFor();
  assert.match(await question(page).innerText(), new RegExp(`Save the changes to ${folder.split("/").at(-1)}\\?`));
  assert.equal(await page.evaluate(() => document.activeElement?.dataset.answer), "save", "Enter loses nothing");
  // The shortcuts of the window behind are not for the box, nor is a second question asked.
  await page.keyboard.press("Control+w");
  assert.equal(await question(page).count(), 1);
  await page.keyboard.press("Escape");
  await until(async () => (await question(page).count()) === 0, "the question to go");
  assert.equal(await status(page, "words"), "6 words");
  // The keyboard is in the text again.
  await page.keyboard.type(" Salt.");
  await until(async () => (await status(page, "words")) === "7 words", "a word typed after Cancel");

  await page.keyboard.press("Control+w");
  await question(page).getByRole("button", { name: "Don't save" }).click();
  await startScreen(page).waitFor();
  assert.equal(await readFile(file, "utf8"), TEXT);
  await page.locator("button.recent").first().click();
  await page.waitForSelector(".sheet img");
  assert.equal(await status(page, "words"), "4 words");
  assert.equal(await page.locator("[data-answer=take]").count(), 0, "the person answered already");
  await page.close();
});

test("Close saves when asked, and stays when the file cannot be saved", async () => {
  const { page, file } = await rig.open(TEXT);
  await type(page, " Sand too.");
  // Someone else writes the file meanwhile: saving would lose their work.
  await writeFile(file, "Written by someone else.\n");
  await page.keyboard.press("Control+w");
  await question(page).getByRole("button", { name: "Save", exact: true }).click();
  await page.locator("[data-question=file-changed]").waitFor();
  assert.equal(await startScreen(page).count(), 0);
  assert.equal(await readFile(file, "utf8"), "Written by someone else.\n");
  await page.locator("[data-answer=replace]").click();
  await until(async () => (await status(page, "saved")) === "Saved", "the version of the person");

  await type(page, " Salt.");
  await page.keyboard.press("Control+w");
  await question(page).waitFor();
  await page.keyboard.press("Enter");
  await startScreen(page).waitFor();
  assert.match(await readFile(file, "utf8"), /^The tide moves water\.\sSand too\.\sSalt\.\n$/);
  await page.close();
});

test("opening, making and importing a document ask the same, and Cancel makes nothing", async () => {
  const { page, file } = await rig.open(TEXT);
  const [second, place] = [await other(), await mkdtemp(join(tmpdir(), "decker-new-"))];
  const [made, imported] = [join(place, "made.dkw"), join(place, "imported.dkw")];
  const source = join(place, "notes.md");
  await writeFile(source, "# Notes\n\nBrought here.\n");
  await type(page, " Sand too.");
  const answers = [];
  page.on("dialog", (dialog) => dialog.accept(answers.shift()));
  const asks = async (keys, ...paths) => {
    answers.push(...paths);
    await keys();
    await question(page).waitFor();
  };
  const press = (keys) => () => page.keyboard.press(keys);
  const importing = async () => {
    await page.getByRole("menuitem", { name: "File", exact: true }).click();
    await page.locator("[data-menu-command=importFile]").click();
  };

  await asks(press("Control+n"), made);
  await page.keyboard.press("Escape");
  await asks(importing, source, imported);
  await page.keyboard.press("Escape");
  assert.deepEqual([await exists(made), await exists(imported)], [false, false], "nothing is made before the answer");
  await until(async () => (await status(page, "words")) === "6 words", "the document that stays");

  await asks(press("Control+o"), second);
  await question(page).getByRole("button", { name: "Save", exact: true }).click();
  await until(async () => (await status(page, "words")) === "6 words" && (await page.title()).includes("decker-other"), "the other document");
  assert.match(await readFile(file, "utf8"), /Sand too\.\n$/);

  // Without changes nothing is asked.
  answers.push(made);
  await page.keyboard.press("Control+n");
  await until(async () => (await page.title()).includes("made"), "the new document");
  await type(page, "One two.");
  await asks(importing, source, imported);
  await question(page).getByRole("button", { name: "Don't save" }).click();
  await until(async () => (await page.title()).includes("imported"), "the document imported");
  await page.close();

  // What was dropped is gone from the file too: it opens as it was made.
  const again = await rig.openAt(made);
  assert.equal(await status(again, "words"), "0 words");
  assert.equal(await again.locator("[data-answer=take]").count(), 0);
  await again.close();
});

test("the document that is open stays as it is when it is opened again, or another cannot be", async () => {
  const { page, folder } = await rig.open(TEXT);
  await type(page, " Sand too.");
  await until(async () => (await status(page, "words")) === "6 words", "the words typed");
  const open = async (path) => {
    const chosen = page.waitForEvent("dialog").then((dialog) => dialog.accept(path));
    await page.keyboard.press("Control+o");
    await chosen;
  };
  await open(folder);
  await new Promise((resolve) => setTimeout(resolve, 300));
  assert.equal(await question(page).count(), 0);
  // Dropped for one that is not there: the document stays, with its changes.
  await open(join(folder, "nowhere.dkw"));
  await question(page).getByRole("button", { name: "Don't save" }).click();
  await page.locator(".toast[role=alert]").waitFor();
  assert.deepEqual([await status(page, "words"), await status(page, "saved")], ["6 words", "Not saved"]);
  // And the next question is a new one.
  await page.keyboard.press("Control+w");
  await question(page).waitFor();
  await page.close();
});

test("a Typst project asks too", async () => {
  const { page, folder } = await rig.open(TEXT, { "main.typ": "= Waves\n\nDeep water.\n" });
  const file = join(folder, "main.typ");
  await page.goto(page.url().replace(/&open=[^&]*/, `&open=${encodeURIComponent(file)}`));
  await page.locator(".cm-content").click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("Salt.");
  await page.keyboard.press("Control+w");
  await question(page).getByRole("button", { name: "Save", exact: true }).click();
  await startScreen(page).waitFor();
  assert.match(await readFile(file, "utf8"), /Salt\./);
  await page.close();
});

test("a drawing that is open is part of the document that is left, and asking writes nothing", async () => {
  const { page, folder } = await rig.open(TEXT);
  const drawing = page.locator("[data-testid=drawing]");
  const file = join(folder, "figures", "drawing-1.drawing", "presentation.toml");
  const drawn = () => drawing.locator("rect.frame[data-element]").count();
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator("[data-menu-command=insertDrawing]").click();
  await drawing.locator(".sheet img").waitFor();
  const empty = await readFile(file, "utf8");
  await drawing.locator("[data-command=insertRectangle]").click();
  await until(async () => (await drawn()) === 1, "the rectangle");

  // The keys of the file work from the drawing. Cancel leaves everything as it was, the drawing open.
  await page.keyboard.press("Control+w");
  await question(page).getByRole("button", { name: "Cancel" }).click();
  await until(async () => (await question(page).count()) === 0, "the question to go");
  assert.equal(await drawn(), 1);
  assert.equal(await readFile(file, "utf8"), empty, "asking wrote nothing");
  assert.equal(await readFile(join(folder, "document.md"), "utf8"), TEXT);

  await drawing.locator("[data-command=closeDrawing]").click();
  await drawing.waitFor({ state: "detached" });
  await page.keyboard.press("Control+s");
  await until(async () => (await status(page, "saved")) === "Saved", "the document to be saved");
  const saved = await readFile(file, "utf8");
  assert.match(saved, /type = "shape"/);

  // Only the drawing is changed now: it is asked about all the same, and dropped for good.
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator("[data-menu-command=editDrawing]").click();
  await drawing.locator(".sheet img").waitFor();
  await drawing.locator("[data-command=insertEllipse]").click();
  await until(async () => (await drawn()) === 2, "the ellipse");
  await page.keyboard.press("Control+w");
  await question(page).getByRole("button", { name: "Don't save" }).click();
  await startScreen(page).waitFor();
  assert.equal(await readFile(file, "utf8"), saved);
  await page.close();
});

test("Save writes the drawing that is open too", async () => {
  const { page, folder } = await rig.open(TEXT);
  const drawing = page.locator("[data-testid=drawing]");
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator("[data-menu-command=insertDrawing]").click();
  await drawing.locator(".sheet img").waitFor();
  await drawing.locator("[data-command=insertRectangle]").click();
  await page.keyboard.press("Control+w");
  await question(page).getByRole("button", { name: "Save", exact: true }).click();
  await startScreen(page).waitFor();
  assert.match(await readFile(join(folder, "document.md"), "utf8"), /!\[\]\(figures\/drawing-1\.drawing\)/);
  assert.match(await readFile(join(folder, "figures", "drawing-1.drawing", "presentation.toml"), "utf8"), /type = "shape"/);
  await page.close();
});
