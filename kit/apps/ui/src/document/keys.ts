// From a key press to what it means in a document.
//
// The rules of editing live on the Rust side (decker-session): this file only names
// the key. "Left with Shift and Control held" becomes
// `{ key: "Left", extend: true, word: true }`; what that does to the selection is
// decided there.

import type { Pressed } from "../commands/shortcut";
import type { Input } from "../wire/Input";
import type { Key } from "../wire/Key";

/** The keys that are not characters, by the name the browser gives them. */
const KEYS: Record<string, Key> = {
  ArrowLeft: "Left",
  ArrowRight: "Right",
  ArrowUp: "Up",
  ArrowDown: "Down",
  Home: "LineStart",
  End: "LineEnd",
  Backspace: "Backspace",
  Delete: "Delete",
  Enter: "Enter",
  Tab: "Tab",
  Escape: "Escape",
};

/**
 * What a key press asks of the document, or `null` when the key is not one of the
 * editing keys (a character, which arrives as typed text instead, or a shortcut).
 */
export function inputOf(pressed: Pressed, mac: boolean): Input | null {
  let key = KEYS[pressed.key];
  if (!key) return null;
  // Enter with Command (Control elsewhere) is a shortcut, a page break: not a key of
  // the text.
  if (key === "Enter" && (mac ? pressed.metaKey : pressed.ctrlKey)) return null;
  // The key that moves by words is Option on a Mac and Control elsewhere.
  const word = mac ? pressed.altKey : pressed.ctrlKey;
  // On a Mac, Command with an arrow goes to the end of the line or of the document.
  if (mac && pressed.metaKey) {
    const far: Partial<Record<Key, Key>> = {
      Left: "LineStart",
      Right: "LineEnd",
      Up: "DocumentStart",
      Down: "DocumentEnd",
    };
    key = far[key] ?? key;
  }
  // Elsewhere, Control with Home or End goes to the start or the end of the document.
  if (!mac && pressed.ctrlKey && key === "LineStart") key = "DocumentStart";
  if (!mac && pressed.ctrlKey && key === "LineEnd") key = "DocumentEnd";
  const moves = !["Backspace", "Delete", "Enter", "Tab", "Escape"].includes(key);
  // Shift extends the selection when the key moves the caret. With Tab it goes
  // backwards (to the cell before, or one level out in a list), which the session
  // also reads from `extend`.
  const extend = pressed.shiftKey && (moves || key === "Tab");
  return { type: "Key", value: { key, extend, word: word && key !== "DocumentStart" && key !== "DocumentEnd" } };
}
