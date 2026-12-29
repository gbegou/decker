// Steps the end-to-end tests of decker Write share: a small document, saving, reaching
// a place of it, choosing a command in a menu.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { until } from "./harness.mjs";

/** A small document: two sections of one paragraph each. */
export const TEXT = `# Introduction

The first paragraph.

## Method

The second paragraph.
`;

/** The text of the status bar's part with a name. */
export const status = (page, name) => page.locator(`[data-status=${name}]`).innerText();

/**
 * Saves with the keyboard and waits for the file to be written. It first waits for the
 * window to know that there is something to save: what was just typed may still be
 * on its way to the session.
 */
export async function save(page) {
  await until(async () => (await status(page, "saved")) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await status(page, "saved")) === "Saved", "the document to be saved");
}

/** Saves and gives the text of the file, checked against a pattern. */
export async function savedMatching(page, file, pattern) {
  await save(page);
  const text = await readFile(file, "utf8");
  assert.match(text, pattern);
  return text;
}

/** Puts the caret at the end of the heading "Method", through the outline. */
export async function atEndOfMethod(page) {
  await page.getByRole("button", { name: "Method", exact: true }).click();
  await page.keyboard.press("End");
}

/** Puts the caret at the end of the paragraph under "Method". */
export async function atEndOfSecondParagraph(page) {
  await atEndOfMethod(page);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("End");
}

/** Selects the last word of the paragraph under "Method": "paragraph". */
export async function selectLastWord(page) {
  await atEndOfSecondParagraph(page);
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("Control+Shift+ArrowLeft");
  await until(async () => (await page.locator(".selected").count()) > 0, "the selection to be painted");
}

/** Chooses a command in a menu of the menu bar. */
export async function menu(page, title, command) {
  await page.getByRole("menuitem", { name: title, exact: true }).click();
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** The box of the caret once it has stopped moving: every key sent has been answered. */
export async function caretAtRest(page) {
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

/** Opens the folded groups of the panel of the document: those with these titles, or all of them. */
export async function unfold(page, ...titles) {
  const panel = page.getByRole("region", { name: "Document" });
  await panel.locator("[data-group]").first().waitFor();
  const folds = panel.locator("[data-group] legend button");
  for (const fold of await folds.all()) {
    const wanted = titles.length === 0 || titles.includes((await fold.innerText()).trim());
    if (wanted && (await fold.getAttribute("aria-expanded")) === "false") await fold.click();
  }
}
