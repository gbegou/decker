// Looking at a window of a trial from outside it: what shows, whether it is still, and how to give up
// when a question of the system stops the page.

import { findIn, look } from "./seen.mjs";

/**
 * Waits for some work on a page, or until a question of the system waits for its answer: until then the
 * page does nothing, and the work would never end. Gives `null` when a question came.
 */
export function unlessBox(person, work) {
  // What still goes on when the question comes may fail later: nobody waits for it any more.
  work.catch(() => {});
  if (person.box) return Promise.resolve(null);
  return new Promise((resolve, reject) => {
    const hear = () => {
      person.hearers.delete(hear);
      resolve(null);
    };
    person.hearers.add(hear);
    work.finally(() => person.hearers.delete(hear)).then(resolve, reject);
  });
}

/** What shows in a window, or in a part of it. */
export const whatShows = (window, part = null) => window.page.evaluate(look, part);

/** Whether some words show in a window. */
export const isPresent = async (window, words) => findIn(await whatShows(window), words).length > 0;

/** How long the program must have said nothing, in milliseconds, for a page to be done. */
const SILENCE = 400;

/**
 * Waits until a window has looked the same for a moment, and its program has answered all it was asked,
 * at most `patience` milliseconds. Whether it does.
 */
export async function still(window, patience) {
  const end = Date.now() + patience;
  // The caret that blinks is not a change.
  const now = () => window.page.screenshot({ animations: "disabled", caret: "hide" });
  try {
    let last = await now();
    for (let same = 0; ; ) {
      await window.page.waitForTimeout(150);
      const next = await now();
      same = next.equals(last) ? same + 1 : 0;
      if (same >= 2 && window.asked.size === 0 && Date.now() - window.heard > SILENCE) return true;
      if (Date.now() > end) return false;
      last = next;
    }
  } catch (error) {
    // The window closed meanwhile: it changes no more.
    if (window.page.isClosed()) return true;
    throw error;
  }
}
