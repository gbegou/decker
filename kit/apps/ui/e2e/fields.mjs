// Steps for the fields of the panels, which send what is typed in them when the person leaves them:
// typed slowly on a slow machine, saved with the keyboard still in them, one right after the other.

import assert from "node:assert/strict";
import { until } from "../../stage/e2e/harness.mjs";
import { lateMessages } from "./page.mjs";

/** Has all that the session says come a quarter of a second late, and in order: a slow machine. */
export const slowly = (page) => lateMessages(page, "", 250);

/** How long the answer to a change takes to be seen then, with what is asked again after it, in milliseconds. */
export const SEEN = 900;

/**
 * Types in a field, leaves it, comes back and types again, while the answer to the first arrives.
 * Gives what went wrong; `null` when the field still has what was typed.
 */
export async function typedMeanwhile(page, field, [first, second]) {
  await field.fill(first);
  await field.press("Tab");
  await field.fill(second);
  await page.waitForTimeout(SEEN);
  const now = await field.inputValue();
  await field.press("Tab");
  return now === second ? null : `shows "${now}" and not "${second}"`;
}

/** Types in a field and saves with the keyboard still in it. Gives what went wrong; `null` when the file has it. */
export async function savedInside(page, field, typed, inFile) {
  await field.fill(typed);
  await page.keyboard.press("Control+s");
  return until(inFile, "the file", 3000).then(() => null, () => `"${typed}" is not in the file`);
}

/** Runs a check on each field of a list of `[name, field, …]`, and gives what was lost, by name. */
export async function lostOf(list, check) {
  const lost = [];
  for (const [name, ...rest] of list) {
    const wrong = await check(...rest).catch((error) => `cannot be typed in: ${String(error).slice(0, 200)}`);
    if (wrong) lost.push(`${name} ${wrong}`);
  }
  return lost;
}

/** Has the answers come a second late: a click is quicker than that. */
export const verySlowly = (page) => lateMessages(page, "", 1000);

/**
 * Presses F4, which waits for what was done before it to be known, and clicks in a field meanwhile; the keyboard must
 * still be there when F4 is done, and what is typed goes in the field.
 */
export async function clickedAfter(page, field) {
  await field.waitFor();
  // Something the session has to answer first.
  await page.keyboard.press("Shift+ArrowRight");
  await page.keyboard.press("F4");
  await field.click();
  await page.waitForTimeout(3000);
  await page.keyboard.press("End");
  await page.keyboard.type("Seen");
  assert.match(await field.inputValue(), /Seen$/);
}

/** Chooses values in a list one after the other, in one go: the session cannot answer between them. */
export const chosenAtOnce = (list, values) =>
  list.evaluate((select, all) => {
    for (const value of all) {
      select.selectedIndex = [...select.options].findIndex((option) => option.text === value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
    }
  }, values);
