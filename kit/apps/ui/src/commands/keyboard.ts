// The keyboard of the window, for what holds keys back and gives them later (`document/order.ts`).
//
// A key given later is pressed again on what has the keyboard by then. A page can make a key event, but the
// browser does nothing of its own with it: no letter is typed, Tab goes nowhere, Enter sends no form. That is
// done here, for the keys one types and moves with in a field.

import { inTextPane, waitsForField } from "./panes";
import { onMac } from "./shortcut";

/** A key pressed, as it is pressed again later. */
export type KeyPress = KeyboardEventInit & { key: string };

/** What `InOrder` asks of the keyboard; the tests have one of their own. */
export interface Keyboard {
  /** What has the keyboard; `null` when nothing has. */
  at(): unknown;
  /** Whether that is the text: the pages, the slide. */
  inText(): boolean;
  /** Whether that is a panel whose first field is still to come. */
  awaitsField(): boolean;
  /** Types letters there. */
  type(letters: string): void;
  /** Presses a key there, or in the field `to`, which had the keyboard when it was pressed. */
  press(key: KeyPress, to?: unknown): void | Promise<void>;
  /**
   * Keeps each key pressed that `takes` agrees to from everything in the window and hands it over, until called back.
   * `clicked` is told each time the person presses the mouse: the keyboard may go elsewhere.
   */
  hold(takes: () => boolean, held: (key: KeyPress) => void, clicked: () => void): () => void;
}

/** The keys that do nothing alone, and those of a letter still being composed (an accent, Chinese): these go their own way. */
const PASSING = ["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock", "NumLock", "Fn", "Dead", "Process", "Unidentified"];

/** The key of an event, with all that another one is made of. */
export function pressOf(event: KeyboardEvent): KeyPress {
  const { key, code, ctrlKey, metaKey, shiftKey, altKey, repeat } = event;
  return { key, code, ctrlKey, metaKey, shiftKey, altKey, repeat, modifierAltGraph: event.getModifierState("AltGraph") };
}

/** Whether a key types a character. */
export function typesLetter(press: KeyPress, mac: boolean): boolean {
  if (Array.from(press.key).length !== 1) return false;
  if (press.modifierAltGraph) return true;
  // Option types characters on a Mac.
  return !press.ctrlKey && !press.metaKey && (mac || !press.altKey);
}

/** What can have the keyboard: a drawing too, such as the tool that edits the points of a curve. */
type Focused = HTMLElement | SVGElement;
const isFocused = (at: unknown): at is Focused => at instanceof HTMLElement || at instanceof SVGElement;

/** What has the keyboard; the page itself has it when nothing does. */
const active = (): Focused | null => (isFocused(document.activeElement) && document.activeElement !== document.body ? document.activeElement : null);

/** Whether something is written in. */
const written = (at: Focused | null): boolean => (at instanceof HTMLElement && at.isContentEditable) || at instanceof HTMLTextAreaElement || at instanceof HTMLInputElement;

/**
 * Has the browser do something to the field that has the keyboard. In a box without a field, the browser would do it in the
 * one written in last, which is the text behind.
 */
function edit(command: string, letters?: string): void {
  if (written(active())) document.execCommand(command, false, letters);
}

const type = (letters: string): void => edit("insertText", letters);

/** The keyboard of the browser. `pasted`: the text of the clipboard. */
export function browserKeyboard(pasted: () => Promise<string>): Keyboard {
  return {
    at: active,
    inText: () => inTextPane(document.activeElement),
    awaitsField: waitsForField,
    type,
    press: (press, to) => (isFocused(to) && to !== active() ? pressIn(to, press) : pressAgain(press, pasted)),
    hold(takes, held, clicked) {
      const hear = (event: KeyboardEvent): void => {
        // Those made here are for what has the keyboard.
        if (!event.isTrusted || event.isComposing || PASSING.includes(event.key) || !takes()) return;
        event.preventDefault();
        event.stopImmediatePropagation();
        held(pressOf(event));
      };
      // The window hears a key first, before any part of it.
      addEventListener("keydown", hear, true);
      addEventListener("pointerdown", clicked, true);
      return () => {
        removeEventListener("keydown", hear, true);
        removeEventListener("pointerdown", clicked, true);
      };
    },
  };
}

/** Presses a key in a field the keyboard has left since, and leaves it where it is: what is written there now goes on. */
function pressIn(field: Focused, press: KeyPress): void {
  const event = new KeyboardEvent("keydown", { ...press, bubbles: true, cancelable: true });
  if (!field.dispatchEvent(event) || !typesLetter(press, onMac())) return;
  if (!(field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement)) return;
  field.setRangeText(press.key, field.selectionStart ?? 0, field.selectionEnd ?? 0, "end");
  field.dispatchEvent(new InputEvent("input", { bubbles: true, data: press.key, inputType: "insertText" }));
}

/** Presses a key on what has the keyboard, and does what the browser would when nothing there took it. */
function pressAgain(press: KeyPress, pasted: () => Promise<string>): void | Promise<void> {
  const event = new KeyboardEvent("keydown", { ...press, bubbles: true, cancelable: true });
  if (!(active() ?? document.body).dispatchEvent(event)) return;
  // A letter pressed on a slide has its field take the keyboard: the letter goes there.
  const at = active();
  if (!at) return;
  if (press.key === "Tab") return tab(at, press.shiftKey === true);
  if (typesLetter(press, onMac())) return press.key === " " && clicks(at) ? (at as HTMLElement).click() : type(press.key);
  if (press.ctrlKey || press.metaKey) return shortcut(at, press.key.toLowerCase(), pasted);
  if (press.key === "Enter") return enter(at);
  if (press.key === "Backspace") return edit("delete");
  if (press.key === "Delete") return edit("forwardDelete");
  move(at, press);
}

/** Whether the space bar clicks something. */
const clicks = (at: Focused): boolean => at.matches("button, summary, input[type=checkbox], input[type=radio]");

/** What Enter does: a new line, a click, or the form of a field sent as with its button. */
function enter(at: Focused): void {
  if (!(at instanceof HTMLElement)) return;
  if (at instanceof HTMLTextAreaElement) return type("\n");
  if (at.isContentEditable) return edit("insertParagraph");
  if (at.matches("button, a[href], summary")) return at.click();
  if (at instanceof HTMLInputElement) at.form?.querySelector<HTMLElement>("[type=submit], button:not([type])")?.click();
}

/** The shortcuts a field has of its own. */
function shortcut(at: Focused, key: string, pasted: () => Promise<string>): void | Promise<void> {
  if (key === "v") return pasted().then((text) => text && type(text)).then(() => {}, () => {});
  if (key === "a" && (at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement)) return at.select();
  const own = { a: "selectAll", c: "copy", x: "cut", z: "undo", y: "redo" }[key];
  if (own) edit(own);
}

/** Takes the keyboard to what comes after, or before, in the window. */
function tab(at: Focused, back: boolean): void {
  const all = [...document.querySelectorAll<Focused>("a[href], button, input, select, textarea, summary, [tabindex], [contenteditable=true]")].filter(
    (one) => one === at || (one.tabIndex >= 0 && !one.matches(":disabled") && !one.closest("[inert]") && one.getClientRects().length > 0),
  );
  const next = all[all.indexOf(at) + (back ? -1 : 1)];
  next?.focus();
  if (next instanceof HTMLInputElement) next.select();
}

/** Where each key that moves the caret takes it. */
const MOVES: Record<string, [direction: string, by: string]> = {
  ArrowLeft: ["left", "character"],
  ArrowRight: ["right", "character"],
  ArrowUp: ["backward", "line"],
  ArrowDown: ["forward", "line"],
  Home: ["backward", "lineboundary"],
  End: ["forward", "lineboundary"],
};

/** Moves the caret of a field, or what is chosen in a list. */
function move(at: Focused, press: KeyPress): void {
  const [direction, by] = MOVES[press.key] ?? [];
  if (!direction) return;
  if (at instanceof HTMLSelectElement) {
    const rank = at.selectedIndex + (press.key === "ArrowDown" ? 1 : press.key === "ArrowUp" ? -1 : 0);
    if (rank === at.selectedIndex || rank < 0 || rank >= at.options.length) return;
    at.selectedIndex = rank;
    for (const name of ["input", "change"]) at.dispatchEvent(new Event(name, { bubbles: true }));
    return;
  }
  if (written(at)) getSelection()?.modify(press.shiftKey ? "extend" : "move", direction, by);
}
