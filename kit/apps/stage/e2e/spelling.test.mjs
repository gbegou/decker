// decker Stage from end to end, spelling: misspelled words are underlined on the slide and in
// the notes, corrected from the menu of the right button, ignored for the presentation, not
// looked for in another language, and found with F7.
//
// Everything arrives asynchronously (the session checks after the typing, the host says where
// the words are), so each step waits for what it expects rather than asserting at once.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The ids of the slides, in the order of the sorter. */
const slides = (page) => page.locator("[data-slide-item]").evaluateAll((items) => items.map((item) => item.dataset.slideItem));

/** The red lines on the slide shown. */
const squiggles = (page) => page.locator("svg.overlay [data-squiggle]").count();

/** The red lines in the notes. */
const noted = (page) => page.locator(".mirror [data-squiggle]").count();

/** Saves with the keyboard and waits for the file to be written. */
async function save(page) {
  const saved = page.locator("[data-status=saved]");
  await until(async () => (await saved.innerText()) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await saved.innerText()) === "Saved", "the presentation to be saved");
}

/** Saves, and gives the file as it is then. */
async function saved(page, file) {
  await page.keyboard.press("Control+s");
  return readFile(file, "utf8");
}

/** Shows the second slide and types in its title: the caret is at the end of "The moon pulls". */
async function typeInTitle(page) {
  const id = (await slides(page))[1];
  await page.locator(`[data-slide-item="${id}"]`).click();
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
  const frame = page.locator("rect.frame[data-element]").first();
  await frame.waitFor({ state: "attached" });
  const title = await frame.boundingBox();
  await page.mouse.dblclick(title.x + title.width / 2, title.y + title.height / 2);
  await page.locator("line[data-caret]").waitFor({ state: "attached" });
  await page.keyboard.press("End");
}

/** Waits until the number of red lines has been the same for a moment, and gives it. */
async function settled(page) {
  let last = -1;
  let since = Date.now();
  return until(async () => {
    const now = await squiggles(page);
    if (now !== last) {
      last = now;
      since = Date.now();
    }
    return Date.now() - since > 600 ? { count: now } : null;
  }, "the red lines to settle").then((found) => found.count);
}

/** Right-clicks just above a red line, on its word. */
async function rightClickLine(page, locator) {
  const box = await locator.first().boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y - 6, { button: "right" });
}

test("a misspelt word is underlined, corrected from the menu in one step, and comes back with undo", async () => {
  const { page, file } = await rig.open();
  await typeInTitle(page);
  const before = await settled(page);
  await page.keyboard.type(" tnak ");
  await until(async () => (await squiggles(page)) === before + 1, "a red line under the new word");
  await rightClickLine(page, page.locator("svg.overlay [data-squiggle]").last());
  const suggestions = page.locator("[data-line=suggestion]");
  await until(async () => (await suggestions.count()) > 0, "suggestions in the menu");
  assert.ok((await suggestions.count()) <= 6);
  for (const name of ["ignoreOnce", "ignoreDocument", "add", "cut", "copy", "paste", "language"]) {
    assert.equal(await page.locator(`[data-line=${name}]`).count(), 1, name);
  }
  assert.match(await page.locator("[data-line=ignoreDocument]").innerText(), /presentation/);
  await page.locator("[data-line=suggestion]", { hasText: /^\s*tank\s*$/ }).click();
  // The title is "The moon *pulls*": the typed text goes on in the same emphasis.
  await until(async () => /pulls tank\* /.test(await saved(page, file)), "the word replaced in the file");
  // One undo step brings the word back.
  await page.keyboard.press("Control+z");
  await until(async () => /pulls tnak\* /.test(await saved(page, file)), "the word as it was");
  // The caret is back in the word (undo selects it): it is not underlined while it is there.
  await page.keyboard.press("Home");
  await until(async () => (await squiggles(page)) === before + 1, "the red line to come back");
  await page.close();
});

test("the word being typed is not underlined until it is finished", async () => {
  const { page } = await rig.open();
  await typeInTitle(page);
  const before = await settled(page);
  await page.keyboard.type(" zzqx");
  await new Promise((resolve) => setTimeout(resolve, 900));
  assert.equal(await squiggles(page), before);
  await page.keyboard.type(" ");
  await until(async () => (await squiggles(page)) === before + 1, "the line under the finished word");
  await page.close();
});

test("ignoring a word in the presentation writes spelling.txt beside it, and the line goes", async () => {
  const { page, folder } = await rig.open();
  await typeInTitle(page);
  const before = await settled(page);
  await page.keyboard.type(" zzqx ");
  await until(async () => (await squiggles(page)) === before + 1, "a red line under the new word");
  await rightClickLine(page, page.locator("svg.overlay [data-squiggle]").last());
  await page.locator("[data-line=ignoreDocument]").click();
  await until(async () => (await squiggles(page)) === before, "the red line to go");
  await until(async () => (await readFile(join(folder, "spelling.txt"), "utf8").catch(() => "")).trim() === "zzqx", "spelling.txt");
  await page.close();
});

test("words in another language are not flagged once their language is set", async () => {
  const { page, file } = await rig.open();
  await typeInTitle(page);
  const before = await settled(page);
  await page.keyboard.type(" vagues bassin ");
  await until(async () => (await squiggles(page)) === before + 2, "both French words flagged as English");
  // Select what was typed, word by word backwards, and say it is French.
  await page.keyboard.press("Control+Shift+ArrowLeft");
  await page.keyboard.press("Control+Shift+ArrowLeft");
  await page.locator("[data-status=language]").click();
  await page.locator("[data-line=fr]").click();
  await until(async () => (await squiggles(page)) === before, "no red line under French words");
  await save(page);
  assert.match(await readFile(file, "utf8"), /vagues bassin.*\{lang="fr"\}/);
  await page.close();
});

test("the language of a text box is set from the status bar and written to the file", async () => {
  const { page, file } = await rig.open();
  const id = (await slides(page))[1];
  await page.locator(`[data-slide-item="${id}"]`).click();
  await page.waitForSelector(`.sheet[data-slide="${id}"] img`);
  const frame = page.locator("rect.frame[data-element]").first();
  await frame.waitFor({ state: "attached" });
  const box = await frame.boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await until(async () => (await page.locator("rect.frame.chosen").count()) === 1, "the box chosen");
  await page.locator("[data-status=language]").click();
  await page.locator("[data-line=de]").click();
  await save(page);
  assert.match(await readFile(file, "utf8"), /language = "de"/);
  // No dictionary for German here (none built in): the status bar says it once.
  await until(async () => (await page.locator("[data-status=no-dictionary]").count()) === 1, "the notice");
  await page.close();
});

test("the list of languages starts with a language, not with a rule", async () => {
  const { page } = await rig.open();
  await page.getByRole("menuitem", { name: "Review", exact: true }).click();
  await page.locator("[data-menu-command=languagePresentation]").click();
  // The language of the presentation is ticked, and no other.
  const ticked = page.locator("[data-line][aria-checked=true]");
  await until(async () => (await ticked.count()) === 1, "one language ticked");
  assert.match(await ticked.getAttribute("data-line"), /^en/);
  const first = page.getByRole("menu", { name: "Language" }).locator("li").first();
  assert.equal((await first.innerText()).trim(), "No spell check");
  await page.keyboard.press("Escape");
  await page.close();
});

test("the notes are checked, corrected from the menu, and the line goes", async () => {
  const { page, file } = await rig.open();
  const notes = page.locator("textarea[data-notes]");
  await notes.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type(" and the tnak now");
  await until(async () => (await noted(page)) === 1, "a red line in the notes");
  // The caret goes where the right button is pressed; the menu is for that word.
  const word = await page.locator(".mirror [data-squiggle]").boundingBox();
  await page.mouse.click(word.x + word.width / 2, word.y + word.height / 2, { button: "right" });
  await until(async () => (await page.locator("[data-line=suggestion]").count()) > 0, "suggestions");
  await page.locator("[data-line=suggestion]", { hasText: /^\s*tank\s*$/ }).click();
  await until(async () => (await notes.inputValue()).includes("the tank now"), "the word replaced");
  await until(async () => (await noted(page)) === 0, "the red line to go");
  await page.keyboard.press("Control+s");
  await until(async () => /notes = "Start with the photograph. and the tank now"/.test(await readFile(file, "utf8")), "notes saved");
  await page.close();
});

test("the spelling switch of the status bar hides the lines, and F7 goes to the next misspelt word", async () => {
  const { page } = await rig.open();
  await typeInTitle(page);
  const before = await settled(page);
  await page.keyboard.type(" zzqx ");
  await until(async () => (await squiggles(page)) === before + 1, "a red line");
  await page.keyboard.press("Escape");
  // Nothing typed in: F7 puts the caret in the first misspelled word of the slide.
  await page.keyboard.press("F7");
  await until(async () => (await page.locator("line[data-caret]").count()) === 1, "the caret in the word");
  // The word that holds the caret is not underlined.
  await until(async () => (await squiggles(page)) === before, "the word with the caret has no line");
  await page.keyboard.press("Escape");
  await until(async () => (await squiggles(page)) === before + 1, "the line again once the text is left");
  await page.locator("[data-status=spelling]").click();
  await until(async () => (await squiggles(page)) === 0, "no line while spelling is off");
  await page.locator("[data-status=spelling]").click();
  await until(async () => (await squiggles(page)) === before + 1, "the lines back");
  await page.close();
});
