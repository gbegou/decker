// Steps the scenes of the three apps share.

/** Opens a menu of the menu bar. */
export const openMenu = (page, title) => page.getByRole("menuitem", { name: title, exact: true }).click();

/** Chooses a command in a menu of the menu bar. */
export async function choose(page, title, command) {
  await openMenu(page, title);
  await page.locator(`[data-menu-command=${command}]`).click();
}

/** Answers the next question of the browser (a path, in place of the system's box). */
export const answer = (page, text) => page.once("dialog", (dialog) => dialog.accept(text));

/** Every menu of the bar, one picture each. */
export async function everyMenu(page, step) {
  const titles = await page.locator(".menus .title").allInnerTexts();
  for (const title of titles) {
    await step(`menu-${title.trim().toLowerCase()}`, () => openMenu(page, title.trim()));
    await page.keyboard.press("Escape");
  }
}

/** What the start screen remembers: long and short names. */
export const RECENT = JSON.stringify([
  "/home/ana/papers/internal-tides.dkw",
  "/home/ana/talks/2026-12 Toulouse seminar/ridge-talk.dks",
  "/home/ana/projects/ocean mixing/shared with Bergen/drafts/a rather long name for a manuscript, third revision after the referees (final).dkw",
]);
