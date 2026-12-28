// decker Write from end to end: the commands of the Format, Insert, Table and Review menus
// that no other test runs, and what each writes in the document's file.
//
// Each command is picked in its menu; the document is saved and read back from the disk, the
// command is undone, and the file must be what it was.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Picks a command in a menu of the menu bar, named by its id. */
async function run(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).first().click();
  const item = page.locator(`[data-menu-command=${command}]`);
  assert.equal(await item.isEnabled(), true, `${command} can be done`);
  await item.click();
}

/** Saves until the file suits, and gives its text; says what it was when it never does. */
async function written(page, file, suits, what) {
  let last;
  try {
    return await until(async () => {
      await page.keyboard.press("Control+s");
      last = await readFile(file, "utf8");
      return suits(last) && last;
    }, what);
  } catch (error) {
    throw new Error(`${error.message}: ${last}`);
  }
}

/** That nothing in the document is in error: a mark shows in the problems. */
async function typesets(page, what) {
  assert.equal(await page.locator(".problems .error").count(), 0, `${what} is typeset`);
}

/**
 * Runs commands one after the other on the same state of the document: the file must come to
 * hold what each writes, then be what it was once undone.
 */
async function each(page, file, title, commands, prepare = async () => {}) {
  const start = await readFile(file, "utf8");
  for (const [command, expected] of Object.entries(commands)) {
    await prepare();
    await run(page, title, command);
    await written(page, file, (text) => text !== start && (expected.test?.(text) ?? text.includes(expected)), `${command} to write ${expected}`);
    await typesets(page, command);
    await run(page, "Edit", "undo");
    await written(page, file, (text) => text === start, `${command} to be undone`);
  }
}

/** Opens a document with its last word selected (or only the caret at its end). */
async function atEnd(text, others = {}, select = true) {
  const opened = await rig.open(text, others);
  await opened.page.keyboard.press("Control+End");
  if (select) await lastWord(opened.page);
  return opened;
}

/** Selects the last word of the document. */
async function lastWord(page) {
  await page.keyboard.press("Control+End");
  await page.keyboard.press("Control+Shift+ArrowLeft");
  await until(async () => (await page.locator(".selected").count()) > 0, "the word to be selected");
}

test("each style of the Format menu is written on the word selected, and undone", async () => {
  const { page, file } = await atEnd("The tide moves water\n");
  await each(page, file, "Format", {
    italic: "moves *water*",
    underline: /moves \[water\]\{[^}]*underline/,
    strike: "moves ~~water~~",
    code: "moves `water`",
    subscript: /water/,
    superscript: /water/,
    smallCaps: /moves \[water\]\{[^}]*small/i,
  }, () => lastWord(page));
  await lastWord(page);
  // The two that are easily taken for one another.
  await run(page, "Format", "subscript");
  await written(page, file, (text) => /moves ~water~|sub/.test(text), "the subscript");
  await run(page, "Format", "clearStyle");
  await written(page, file, (text) => text === "The tide moves water\n", "the style to be cleared");
  await page.close();
});

test("each kind of paragraph of the Format menu is written, and undone", async () => {
  const { page, file } = await atEnd("First words.\n\nThe tide\n", {}, false);
  await each(page, file, "Format", {
    heading1: "\n\n# The tide\n",
    heading3: "\n\n### The tide\n",
    bulletList: /\n\n[-*] The tide\n/,
    numberList: /\n\n1\. The tide\n/,
  });
  await run(page, "Format", "heading1");
  await written(page, file, (text) => text.includes("# The tide"), "the heading");
  await run(page, "Format", "paragraph");
  await written(page, file, (text) => text === "First words.\n\nThe tide\n", "the paragraph again");
  await page.close();
});

test("the lists of figures, tables, symbols and acronyms are written and typeset", async () => {
  const { page, file } = await atEnd("# Sea\n\nThe tide\n", {}, false);
  await each(page, file, "Insert", {
    insertFigureList: /figure/i,
    insertTableList: /table/i,
    insertSymbolList: /symbol|notation/i,
    insertAcronymList: /acronym/i,
    insertCreditList: /credits/i,
    insertContents: /contents|toc/i,
    insertIndex: /index/i,
  });
  await page.close();
});

test("the rows, columns and cells of a table change from the menu, and what is written stays", async () => {
  const { page, file } = await atEnd("| tide | moon |\n|---|---|\n| high | full |\n| low | new |\n", {}, false);
  // The last cell is clicked, right after its word.
  const sheet = await page.locator(".sheet").first().boundingBox();
  await page.mouse.click(sheet.x + 428, sheet.y + 174);
  await page.keyboard.press("End");
  // The document as decker writes it, before anything is changed.
  await page.keyboard.type("er");
  await written(page, file, (text) => text.includes("newer"), "the word in the last cell");
  const words = ["tide", "moon", "high", "full", "low", "newer"];
  const start = await readFile(file, "utf8");
  for (const [command, lost] of Object.entries({
    rowAbove: [], rowBelow: [], columnLeft: [], columnRight: [],
    removeRow: ["low", "newer"], removeColumn: ["moon", "full", "newer"],
  })) {
    await run(page, "Table", command);
    const text = await written(page, file, (now) => now !== start, `${command} to change the table`);
    for (const word of words) assert.equal(text.includes(word), !lost.includes(word), `${command}: "${word}" in ${text}`);
    await typesets(page, command);
    await run(page, "Edit", "undo");
    await written(page, file, (now) => now === start, `${command} to be undone`);
  }
  await page.close();
});

test("rejecting every change gives the text back as it was before", async () => {
  const text = "The tide moves water.\n";
  const { page, file } = await atEnd(text, {}, false);
  await run(page, "Review", "trackChanges");
  // Nobody has said who they are yet: it is asked, once.
  await page.getByRole("dialog", { name: "Settings" }).waitFor();
  await page.keyboard.type("Ana");
  await page.keyboard.press("Enter");
  await page.keyboard.type(" And sand.");
  await written(page, file, (now) => now.includes("And sand."), "the change in the file");
  await run(page, "Review", "rejectAll");
  await written(page, file, (now) => !now.includes("sand") && now.includes("The tide moves water."), "the text before the change");
  await page.close();
});

test("next change goes from one tracked change to the other, and the status bar opens their list", async () => {
  const ins = '{.insertion author="Ben"}';
  const { page } = await atEnd(`Deep [cold]${ins} water.\n\nIt [never]${ins} moves.\n`, {}, false);
  await until(async () => (await page.locator("[data-status=review]").innerText()) === "2 tracked changes", "the count");
  await run(page, "Review", "nextChange");
  await page.locator(".selected").first().waitFor();
  const first = await page.locator(".selected").first().boundingBox();
  await run(page, "Review", "nextChange");
  await until(async () => (await page.locator(".selected").first().boundingBox())?.y > first.y, "the second change");
  // After the last comes the first.
  await run(page, "Review", "nextChange");
  await until(async () => (await page.locator(".selected").first().boundingBox())?.y === first.y, "the first again");
  await page.locator("[data-status=review]").click();
  await until(async () => (await page.getByRole("article", { name: "Tracked change" }).count()) === 2, "the list");
  await page.close();
});

test("Cancel in the settings leaves the name as it was", async () => {
  const { page } = await atEnd("The tide.\n", {}, false);
  const box = page.getByRole("dialog", { name: "Settings" });
  const name = async (typed, button) => {
    await page.keyboard.press("Control+,");
    const field = box.getByLabel("Your name");
    const before = await field.inputValue();
    await field.fill(typed);
    await box.getByRole("button", { name: button }).click();
    await until(async () => (await box.count()) === 0, "the box to close");
    return before;
  };
  // The name may be known already: it is the same in every window.
  await name("Ana", "Apply");
  assert.equal(await name("Zoe", "Cancel"), "Ana");
  assert.equal(await name("Ana", "Apply"), "Ana");
  await page.close();
});

test("the whole width of a page shows beside the source in a small window, until the person zooms", async () => {
  const { page } = await atEnd("The tide\n", {}, false);
  await page.setViewportSize({ width: 1100, height: 700 });
  await run(page, "View", "toggleSource");
  const cut = () =>
    page.locator(".area").evaluate((area) => area.querySelector(".sheet").getBoundingClientRect().right > area.getBoundingClientRect().right);
  await until(async () => (await page.locator("[data-pane=source]").count()) > 0 && !(await cut()), "the page to fit beside the source");
  // A click still falls on the letter under the mouse.
  const sheet = await page.locator(".sheet").first().boundingBox();
  await page.mouse.click(sheet.x + sheet.width * 0.9, sheet.y + sheet.height * 0.09);
  await page.keyboard.press("Home");
  await page.keyboard.type("Now: ");
  await until(async () => (await page.locator("[data-pane=source]").innerText()).includes("Now: The tide"), "the letters at the start");
  // The size the person chooses is kept, even if it does not fit.
  await run(page, "View", "zoomIn");
  await run(page, "View", "zoomIn");
  await until(cut, "the zoom asked for");
  await page.close();
});

test("the zoom changes the pages and comes back, and the panels of the View menu open and close", async () => {
  const { page } = await atEnd("The tide\n", {}, false);
  const width = async () => (await page.locator(".sheet").first().boundingBox()).width;
  const start = await width();
  await run(page, "View", "zoomIn");
  await until(async () => (await width()) > start + 5, "larger pages");
  await run(page, "View", "zoomReset");
  await until(async () => Math.abs((await width()) - start) < 1, "the pages as they were");
  await run(page, "View", "zoomOut");
  await until(async () => (await width()) < start - 5, "smaller pages");
  for (const [command, panel] of [["toggleOutline", "nav"], ["toggleProblems", ".problems"]]) {
    const shown = async () => (await page.locator(panel).count()) > 0;
    const was = await shown();
    await run(page, "View", command);
    await until(async () => (await shown()) !== was, `${command} to change the window`);
    await run(page, "View", command);
    await until(async () => (await shown()) === was, `${command} to change it back`);
  }
  await page.close();
});

test("cells are merged to the right and down, split again, and at the edge the reason is said", async () => {
  const { page, file } = await atEnd("| tide | moon |\n|---|---|\n| high | full |\n| low | new |\n", {}, false);
  const sheet = await page.locator(".sheet").first().boundingBox();
  await page.mouse.click(sheet.x + 428, sheet.y + 174);
  await page.keyboard.press("End");
  await page.keyboard.type("er");
  const start = await written(page, file, (text) => text.includes("newer"), "the word in the last cell");
  const words = ["tide", "moon", "high", "full", "low", "newer"];

  // In the last cell there is nothing to merge with, and nothing to split: it is said, and nothing changes.
  for (const command of ["mergeRight", "mergeDown", "splitCell"]) {
    await run(page, "Table", command);
    await until(async () => /Could not (merge|split)/.test(await page.locator("body").innerText()), `why ${command} is not done`);
    await page.keyboard.press("Shift");
    assert.equal(await written(page, file, () => true, "the file"), start);
  }

  // From the cell "high".
  for (let back = 0; back < 3; back += 1) await page.keyboard.press("Shift+Tab");
  for (const command of ["mergeRight", "mergeDown"]) {
    await run(page, "Table", command);
    const merged = await written(page, file, (text) => text !== start, `${command} to change the table`);
    for (const word of words) assert.ok(merged.includes(word), `${command}: "${word}" in ${merged}`);
    await typesets(page, command);
    await run(page, "Table", "splitCell");
    await written(page, file, (text) => text === start, "the cells as they were");
  }
  await page.close();
});
