// The panes of a window: the text (the pages or the slide), the panels, the lists beside them.
//
// Each carries `data-pane` with its name. F6 takes the keyboard from one to the next, as in
// most editors, so that everything on the window can be reached without a mouse; Escape in a
// panel gives it back to the text (see `leavesPane`).

/** What can hold the keyboard inside a pane. */
export const FOCUSABLE = [
  "input:not([type=hidden], [hidden], :disabled)",
  "select:not(:disabled)",
  "textarea:not(:disabled)",
  "button:not(:disabled, [data-close-panel], [tabindex='-1'])",
  "a[href]",
  "[contenteditable=true]",
  "[tabindex='0']",
].join(",");

/** The name of the pane of the text itself, which Escape goes back to. */
export const TEXT_PANE = "text";

/** The panes that show, in the order of the window. */
function panes(): HTMLElement[] {
  return [...document.querySelectorAll<HTMLElement>("[data-pane]")];
}

/**
 * Gives the keyboard to a field; its words are selected, as when Tab goes to it. So are those of a
 * line of text that is drawn on several (`data-one-line`): what is typed takes their place.
 */
function take(field: HTMLElement): void {
  field.focus();
  const oneLine = field instanceof HTMLTextAreaElement && field.hasAttribute("data-one-line");
  if (field instanceof HTMLInputElement || oneLine) field.select();
}

/** How long a pane still empty may take to show its fields, in milliseconds. */
const PATIENCE = 3000;

/**
 * Gives the keyboard to the first thing of a pane that can take it, else to the pane. A panel
 * that asks the host what to show has no field yet when it opens: its first field gets the
 * keyboard when it comes, if the person has gone nowhere else.
 */
function enter(pane: HTMLElement): void {
  const first = pane.querySelector<HTMLElement>(FOCUSABLE);
  if (first) return take(first);
  pane.tabIndex = -1;
  pane.focus();
  const watch = new MutationObserver(() => {
    const come = pane.querySelector<HTMLElement>(FOCUSABLE);
    if (!come && document.activeElement === pane) return;
    watch.disconnect();
    if (come && document.activeElement === pane) take(come);
  });
  watch.observe(pane, { childList: true, subtree: true, attributes: true });
  setTimeout(() => watch.disconnect(), PATIENCE);
}

/**
 * The rank of the pane after the one at `now` (-1: the keyboard is in none), among `count`,
 * going round at both ends.
 */
export function nextRank(now: number, count: number, forward: boolean): number {
  if (now < 0) return forward ? 0 : count - 1;
  return (now + (forward ? 1 : -1) + count) % count;
}

/** Takes the keyboard to the next pane, or the one before. `text` gives it to the text. */
export function movePane(forward: boolean, text: () => void): void {
  const all = panes();
  if (all.length === 0) return;
  const now = all.findIndex((pane) => pane.contains(document.activeElement));
  const next = all[nextRank(now, all.length, forward)]!;
  if (next.dataset.pane === TEXT_PANE) text();
  else enter(next);
}

/** Gives the keyboard to a pane by its name; does nothing when it does not show. */
export function enterPane(name: string): void {
  const pane = panes().find((one) => one.dataset.pane === name);
  if (pane) enter(pane);
}

/** Whether a key press leaves a panel for the text: Escape that nothing in the panel took. */
export function leavesPane(event: KeyboardEvent): boolean {
  if (event.key !== "Escape" || event.defaultPrevented) return false;
  const pane = (event.target as HTMLElement).closest<HTMLElement>("[data-pane]");
  return pane !== null && pane.dataset.pane !== TEXT_PANE;
}

/** Whether the keyboard is in no field, button or box of the window: what is typed would be lost. */
export function nobodyHasKeyboard(): boolean {
  const nowhere = !document.activeElement || document.activeElement === document.body;
  return nowhere && !document.querySelector("[role=dialog], dialog[open]");
}
