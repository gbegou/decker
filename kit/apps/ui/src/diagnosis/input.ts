// What the keyboard does in a window, from the key to what came of it.
//
// "I type and nothing appears" has many causes: the key never reached the page (another part of
// the system has the keyboard), it reached the wrong field, a shortcut or an input method took
// it, or nobody did anything with it. Each key is followed until its end, and that end is
// counted always and logged in debug mode:
//
//   handled by decker      a part of the page took it (`preventDefault`)
//   typed                  the web view put a character in a field
//   composing              an input method has it (accents, Chinese)
//   nobody handled it      nothing happened: what to look for when a key does nothing
//
// The letters typed are the text of the document: a character is logged as `a letter`, `a digit`,
// `a space` or `a sign`, unless the person asked for the text (`DECKER_DEBUG=text`). With Control
// or Command held it is a shortcut, and logged whole.

import { mode, note } from "./lines";

/** How long the end of a key is waited for: some web views type after the key was told. */
const END = 60;

/** What the keyboard did in this window since it opened. */
export const seen = {
  /** Keys pressed, wherever the keyboard was, modifiers alone left out. */
  keys: 0,
  /** Those nothing came of. */
  unhandled: 0,
  /** Texts put in a field (each `input` event). */
  typed: 0,
  /** Characters composed by an input method. */
  composed: 0,
  /** The last keys, described as in the log, the oldest first. */
  last: [] as string[],
};

/** How many of the last keys are kept. */
const KEPT = 6;

/** The keys that do nothing alone. */
const MODIFIERS = new Set(["Shift", "Control", "Alt", "AltGraph", "Meta", "CapsLock", "NumLock", "Fn", "OS"]);

/** A key as the log says it: what was typed is given by its kind only. */
export function keyText(event: Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey" | "repeat" | "isComposing">): string {
  const held = [event.ctrlKey && "Ctrl", event.metaKey && "Meta", event.altKey && "Alt", event.shiftKey && "Shift"];
  const shortcut = (event.ctrlKey || event.metaKey) && !(event.ctrlKey && event.altKey);
  const open = mode.text || shortcut;
  // A field the browser fills by itself sends a key press that names no key.
  const { key: pressed = "no key", code: from = "" } = event as Partial<KeyboardEvent>;
  const key = open || [...pressed].length > 1 ? pressed : kindOf(pressed);
  // The code names the key pressed (`KeyA`), whatever the layout makes of it.
  const code = open ? from : from.replace(/^(Key|Digit|Numpad)\w+$/, "$1…");
  const also = [event.repeat && "repeated", event.isComposing && "composing"].filter(Boolean).join(", ");
  return `${[...held.filter(Boolean), key].join("+")} (${code || "no code"}${also ? `, ${also}` : ""})`;
}

/** What kind of character a key types. */
function kindOf(key: string): string {
  if (/\p{L}/u.test(key)) return "a letter";
  if (/\p{N}/u.test(key)) return "a digit";
  return /\s/.test(key) ? "a space" : "a sign";
}

/** An element as the log names it: its tag, its first class, what tells it apart. */
export function elementText(element: Element | null): string {
  if (!element) return "nothing";
  const first = typeof element.className === "string" ? element.className.trim().split(/\s+/)[0] : "";
  const role = element.getAttribute("role");
  return `${element.tagName.toLowerCase()}${first ? `.${first}` : ""}${role ? `[${role}]` : ""}`;
}

/** Follows a key to its end. */
function follow(event: KeyboardEvent): void {
  if (MODIFIERS.has(event.key)) {
    if (mode.debug && !event.repeat) note("Trace", "keys", `down ${event.key}`);
    return;
  }
  seen.keys += 1;
  const before = { typed: seen.typed, composed: seen.composed };
  const [key, target, owner] = [keyText(event), elementText(event.target as Element), elementText(document.activeElement)];
  setTimeout(() => {
    let end = "nobody handled it";
    if (event.defaultPrevented) end = "handled by decker";
    else if (event.isComposing || event.key === "Dead" || event.key === "Process" || seen.composed > before.composed) end = "composing";
    else if (seen.typed > before.typed) end = "typed";
    else seen.unhandled += 1;
    seen.last.push(`${key}: ${end}`);
    if (seen.last.length > KEPT) seen.last.shift();
    if (mode.debug) note("Debug", "keys", `${key} in ${target}, keyboard in ${owner}: ${end}`);
  }, END);
}

/** Notes what an input event did, by its kind and the length of its text. */
function inputText(event: InputEvent): string {
  const length = event.data === null || event.data === undefined ? "no text" : `${[...event.data].length} characters`;
  return `${event.type} ${event.inputType}, ${length}${event.isComposing ? ", composing" : ""} in ${elementText(event.target as Element)}`;
}

/** Watches the keyboard, the focus, the selection and the mouse of a page. */
export function watchInput(page: Window & typeof globalThis): void {
  const { document } = page;
  // First of all, before any part of the page can stop the event.
  const hear = <K extends keyof WindowEventMap>(name: K, heard: (event: WindowEventMap[K]) => void) =>
    page.addEventListener(name, heard, { capture: true, passive: true });
  hear("keydown", follow);
  hear("input", (event) => {
    seen.typed += 1;
    if (mode.debug && event instanceof InputEvent) note("Trace", "keys", inputText(event));
  });
  hear("beforeinput", (event) => mode.debug && note("Trace", "keys", inputText(event)));
  for (const name of ["compositionstart", "compositionupdate", "compositionend"] as const) {
    hear(name, (event) => {
      if (name === "compositionend") seen.composed += 1;
      if (mode.debug) note("Debug", "keys", `${name}, ${event.data?.length ?? 0} characters in ${elementText(event.target as Element)}`);
    });
  }
  hear("focusin", (event) => mode.debug && note("Debug", "focus", `the keyboard is in ${elementText(event.target as Element)}`));
  hear("focusout", (event) => {
    if (mode.debug && event.relatedTarget === null) note("Debug", "focus", `the keyboard left ${elementText(event.target as Element)} for nothing`);
  });
  page.addEventListener("focus", () => note("Debug", "focus", "the window has the keyboard"));
  page.addEventListener("blur", () => note("Debug", "focus", "the window lost the keyboard"));
  document.addEventListener("visibilitychange", () => note("Debug", "page", `the page is ${document.visibilityState}`));
  page.addEventListener("resize", () => note("Trace", "page", `size ${page.innerWidth}x${page.innerHeight}, scale ${page.devicePixelRatio}`));
  hear("pointerdown", (event) => {
    if (mode.debug) note("Debug", "mouse", `button ${event.button} at ${Math.round(event.clientX)},${Math.round(event.clientY)} on ${elementText(event.target as Element)}`);
  });
  document.addEventListener("selectionchange", () => mode.debug && note("Trace", "focus", selectionText(document)));
}

/** What the page selects, by the places only. */
function selectionText(document: Document): string {
  const field = document.activeElement;
  if (field instanceof HTMLTextAreaElement || (field instanceof HTMLInputElement && field.selectionStart !== null)) {
    return `selection in ${elementText(field)}: ${field.selectionStart} to ${field.selectionEnd} of ${field.value.length}`;
  }
  const selection = document.getSelection();
  if (!selection || selection.rangeCount === 0) return "selection: none";
  const at = selection.anchorNode instanceof Element ? selection.anchorNode : (selection.anchorNode?.parentElement ?? null);
  return `selection: ${selection.isCollapsed ? "a place" : "a passage"} in ${elementText(at)}`;
}
