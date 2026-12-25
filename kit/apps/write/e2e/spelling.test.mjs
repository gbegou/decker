// decker Write from end to end: misspelled words are underlined, corrected from the menu of
// the right button, ignored for the document, and not looked for in another language.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { menu, savedMatching, selectLastWord, TEXT } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** A document with one misspelled word, "teh". */
const WRONG = "# Waves\n\nSome teh text.\n";

/** The number of red lines on the pages. */
const squiggles = (page) => page.locator("[data-squiggle]").count();

/** Right-clicks just above the first red line, on the word. */
async function rightClickWord(page) {
  const box = await page.locator("[data-squiggle]").first().boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y - 5, { button: "right" });
}

test("a misspelt word is underlined and loses its line when it is corrected from the menu", async () => {
  const { page, file } = await rig.open(WRONG);
  await until(async () => (await squiggles(page)) === 1, "one red line");
  await rightClickWord(page);
  const suggestions = page.locator("[data-line=suggestion]");
  await until(async () => (await suggestions.count()) > 0, "suggestions in the menu");
  assert.ok((await suggestions.count()) <= 6);
  // The menu also offers to ignore the word and to add it to the dictionary.
  for (const name of ["ignoreOnce", "ignoreDocument", "add"]) assert.equal(await page.locator(`[data-line=${name}]`).count(), 1);
  await page.locator("[data-line=suggestion]", { hasText: /^\s*the\s*$/ }).click();
  await until(async () => (await squiggles(page)) === 0, "the red line to go");
  await savedMatching(page, file, /Some the text\./);
  // One undo step brings the misspelled word back, and its line.
  await page.keyboard.press("Control+z");
  await savedMatching(page, file, /Some teh text\./);
  // The caret is back in the word, which is not underlined while it is there.
  await page.keyboard.press("End");
  await until(async () => (await squiggles(page)) === 1, "the red line to come back");
  await page.close();
});

test("the word being typed is not underlined until it is finished", async () => {
  const { page } = await rig.open(TEXT);
  await page.getByRole("button", { name: "Method", exact: true }).click();
  await page.keyboard.press("End");
  await page.keyboard.type(" zzqx");
  // The caret is in the word: no line, however long one waits.
  await new Promise((resolve) => setTimeout(resolve, 700));
  assert.equal(await squiggles(page), 0);
  await page.keyboard.type(" ");
  await until(async () => (await squiggles(page)) === 1, "the line under the finished word");
  await page.close();
});

test("the menu key opens the menu at the caret", async () => {
  const { page } = await rig.open(WRONG);
  await until(async () => (await squiggles(page)) === 1, "one red line");
  const box = await page.locator("[data-squiggle]").first().boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y - 5);
  // Let the click reach the session, so that the caret is where the click was.
  await new Promise((resolve) => setTimeout(resolve, 300));
  await page.keyboard.press("Shift+F10");
  await until(async () => (await page.locator("[data-line=suggestion]").count()) > 0, "suggestions in the menu");
  await page.keyboard.press("Escape");
  await until(async () => (await page.locator("[role=menu]").count()) === 0, "the menu to close");
  await page.close();
});

test("F7 selects the next misspelt word and opens its menu, going round at the end", async () => {
  const { page, file } = await rig.open("# Waves\n\nSome teh text and a wrod.\n");
  await until(async () => (await squiggles(page)) === 2, "two red lines");
  await page.getByRole("button", { name: "Waves", exact: true }).click();
  await page.keyboard.press("F7");
  await until(async () => (await page.locator("[data-line=suggestion]").count()) > 0, "the menu of the first word");
  // The menu is the word's: choosing a suggestion replaces it.
  await page.locator("[data-line=suggestion]", { hasText: /^\s*the\s*$/ }).click();
  await savedMatching(page, file, /Some the text and a wrod\./);
  await until(async () => (await squiggles(page)) === 1, "one red line left");
  await page.keyboard.press("F7");
  await until(async () => (await page.locator("[data-line=suggestion]", { hasText: /^\s*word\s*$/ }).count()) === 1, "the second word's menu");
  await page.keyboard.press("Escape");
  // From the last word, the next one is found again from the start, and the bar says so.
  await page.keyboard.press("F7");
  await until(async () => (await page.locator("[data-status=spelling-notice]").count()) === 1, "the notice");
  assert.match(await page.locator("[data-status=spelling-notice]").innerText(), /start of the document/);
  await page.keyboard.press("Escape");
  await page.close();
});

test("ignoring a word in the document removes its line and writes spelling.txt", async () => {
  const { page, folder } = await rig.open(WRONG);
  await until(async () => (await squiggles(page)) === 1, "one red line");
  await rightClickWord(page);
  await page.locator("[data-line=ignoreDocument]").click();
  await until(async () => (await squiggles(page)) === 0, "the red line to go");
  const words = await readFile(join(folder, "spelling.txt"), "utf8");
  assert.match(words, /^teh$/m);
  await page.close();
});

test("adding a word to the dictionary writes the person's word list, not the real one", async () => {
  const { page } = await rig.open(WRONG);
  await until(async () => (await squiggles(page)) === 1, "one red line");
  await rightClickWord(page);
  await page.locator("[data-line=add]").click();
  await until(async () => (await squiggles(page)) === 0, "the red line to go");
  assert.match(await readFile(join(rig.settingsFolder, "words.txt"), "utf8"), /^teh$/m);
  await page.close();
});

test("a run in French inside an English paragraph is not flagged", async () => {
  const text = `# Waves\n\nSome teh text and [la pensée n'est qu'un éclair]{lang="fr"} here.\n`;
  const { page } = await rig.open(text);
  await until(async () => (await squiggles(page)) === 1, "the line under teh");
  await new Promise((resolve) => setTimeout(resolve, 700));
  assert.equal(await squiggles(page), 1);
  await page.close();
});

test("spelling off hides every line, and the choice is kept", async () => {
  const { page } = await rig.open(WRONG);
  await until(async () => (await squiggles(page)) === 1, "one red line");
  await page.locator("[data-status=spelling]").click();
  await until(async () => (await squiggles(page)) === 0, "the lines to go");
  assert.equal(await page.locator("[data-status=spelling]").innerText(), "Spelling: off");
  assert.equal(await page.evaluate(() => localStorage.getItem("decker.spelling")), "off");
  await page.locator("[data-status=spelling]").click();
  await until(async () => (await squiggles(page)) === 1, "the line to come back");
  await page.close();
});

test("the language of the selected words is chosen from the Review menu", async () => {
  const { page, file } = await rig.open(TEXT);
  await selectLastWord(page);
  await menu(page, "Review", "languageSelection");
  await page.locator("[data-line=fr]").click();
  await savedMatching(page, file, /\[paragraph\]\{lang="fr"\}/);
  // The status bar names the language at the caret.
  await until(async () => (await page.locator("[data-status=language]").innerText()) === "French", "the status bar to say French");
  await page.close();
});

test("the language of a paragraph is set and cleared", async () => {
  const { page, file } = await rig.open(TEXT);
  await page.getByRole("button", { name: "Method", exact: true }).click();
  await page.keyboard.press("ArrowDown");
  await menu(page, "Review", "languageParagraph");
  await page.locator("[data-line=zxx]").click();
  await savedMatching(page, file, /lang="zxx"/);
  await menu(page, "Review", "languageParagraph");
  await page.locator("[data-line=same]").click();
  const text = await savedMatching(page, file, /The second paragraph\./);
  assert.doesNotMatch(text, /zxx/);
  await page.close();
});

test("a language with no dictionary is said once in the status bar", async () => {
  const text = `# Waves\n\nSome text and [ein Satz auf Deutsch]{lang="de"} here.\n`;
  const { page } = await rig.open(text);
  const notice = page.locator("[data-status=no-dictionary]");
  await until(async () => (await notice.count()) === 1, "the notice");
  assert.match(await notice.innerText(), /there is no dictionary for German \(de\)\./);
  // The folder is asked of the host after the notice shows, so it comes a moment later.
  await until(async () => /dictionaries/.test(await notice.innerText()), "the folder in the notice");
  await page.close();
});
