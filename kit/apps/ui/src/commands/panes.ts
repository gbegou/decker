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

/** The same without what every selection has at the end of its panel (`data-aside`): nobody opens the panel for it. */
const FIRST = `:is(${FOCUSABLE}):not([data-aside])`;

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

/** The pane whose first field is waited for; `null` when none is. */
let awaited: HTMLElement | null = null;

/** Whether the keyboard is in a pane whose first field is waited for. */
export function waitsForField(): boolean {
  return awaited !== null && document.activeElement === awaited;
}

/** Whether something of the window is in the text: the pages, the slide. */
export function inTextPane(what: Element | null): boolean {
  return what?.closest(`[data-pane="${TEXT_PANE}"]`) != null;
}

/** How long a pane still empty may take to show its fields, in milliseconds. */
const PATIENCE = 3000;

/**
 * Gives the keyboard to the first thing of a pane that can take it, else to the pane. A panel
 * that asks the host what to show has no field yet when it opens, or those of what was selected
 * before, which go away with the keyboard in them: its first field gets the keyboard when it
 * comes, if the person has gone nowhere else.
 */
function enter(pane: HTMLElement): void {
  const first = pane.querySelector<HTMLElement>(FIRST);
  if (first) take(first);
  else {
    pane.tabIndex = -1;
    pane.focus();
  }
  awaited = pane;
  let last: Element | null = first;
  const heard = (event: FocusEvent): void => void (last = event.target as Element);
  pane.addEventListener("focusin", heard);
  const stop = (): void => {
    watch.disconnect();
    pane.removeEventListener("focusin", heard);
    if (awaited === pane) awaited = null;
  };
  const watch = new MutationObserver(() => {
    const now = document.activeElement;
    // A field that goes away leaves the keyboard to nobody. So does Tab for a moment, between a field, which changes
    // the panel as it is left, and the next one: that one gets it.
    if (nobodyHasKeyboard() && last?.isConnected) return;
    const waits = now === pane || nobodyHasKeyboard();
    if (!waits && !pane.contains(now)) return stop();
    const come = pane.querySelector<HTMLElement>(FIRST);
    if (waits && come) take(come);
  });
  watch.observe(pane, { childList: true, subtree: true, attributes: true });
  setTimeout(stop, PATIENCE);
}

/**
 * What a key that takes the keyboard to a pane and back (F4) must know. The key is done a moment after it is
 * pressed, when what was typed before it is known; a person who clicks in the pane meanwhile is where the key
 * was to take them, and is not sent back to the text, where what they type next would replace what is selected.
 *
 * Until then the keyboard is in the text, from the moment the key is pressed: what is typed there waits for the
 * key and goes after it (`document/order.ts`). A field of a panel would take those letters at once.
 */
export class WayBack {
  /**
   * The presses that are not done yet, the first one first: for each, whether the person is where it was to take
   * them. The keyboard was in the pane, or a click has put it there since. A second press can come before the first
   * is done, and each has its own answer.
   */
  private presses: { settled: boolean }[] = [];

  /** `pane`: the name of the pane; `text` gives the keyboard to the text. */
  constructor(
    private readonly pane: string,
    private readonly text: () => void,
  ) {}

  /** The key was pressed: the keyboard is in the text, and clicks in the pane are heard until the key is done. */
  readonly asked = (): void => {
    this.presses.push({ settled: this.has(document.activeElement) });
    addEventListener("pointerdown", this.hear, true);
    this.text();
  };

  /**
   * The key is done: whether the keyboard stays where it is. The person left the pane with the key, or clicked
   * in it since.
   */
  readonly isSettled = (): boolean => {
    const settled = this.presses.shift()?.settled ?? false;
    // The keyboard goes to the pane: the presses that waited behind this one were for the text.
    if (!settled) this.presses = [];
    if (this.presses.length === 0) removeEventListener("pointerdown", this.hear, true);
    return settled;
  };

  private readonly hear = (event: Event): void => {
    if (this.has(event.target)) for (const press of this.presses) press.settled = true;
  };

  /** Whether something of the window is in the pane. */
  private has(what: EventTarget | null): boolean {
    return what instanceof Element && what.closest(`[data-pane="${this.pane}"]`) !== null;
  }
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

/**
 * Whether what is typed with this key would be lost: the keyboard is in nothing, or the person clicked in a
 * panel that has no field at all. A panel whose fields are still to come keeps it.
 */
export function typedNowhere(event: KeyboardEvent): boolean {
  if (nobodyHasKeyboard()) return true;
  const letter = event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey;
  const at = document.activeElement;
  const pane = at?.closest<HTMLElement>("[data-pane]");
  if (!letter || !at || !pane || pane.dataset.pane === TEXT_PANE || pane === awaited || at.matches(FOCUSABLE)) return false;
  return pane.querySelector(FIRST) === null;
}
