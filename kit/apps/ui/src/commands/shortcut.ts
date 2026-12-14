// Keyboard shortcuts as text: "Mod+B", "Mod+Shift+Z".
//
// "Mod" is the Command key on a Mac and Control elsewhere, so that one table of
// shortcuts serves every system.

/** The parts of a keyboard event a shortcut depends on. */
export interface Pressed {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
}

/** Whether the page runs on a Mac. */
export function onMac(): boolean {
  return typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
}

/**
 * The shortcut a key press makes, or `null` when it is no shortcut (a letter typed
 * alone, a modifier key on its own).
 */
export function shortcutOf(pressed: Pressed, mac: boolean): string | null {
  const mod = mac ? pressed.metaKey : pressed.ctrlKey;
  // A function key is a shortcut on its own (F1: help).
  if (/^F\d{1,2}$/.test(pressed.key) && !mod) {
    return [pressed.altKey ? "Alt" : "", pressed.shiftKey ? "Shift" : "", pressed.key].filter(Boolean).join("+");
  }
  if (!mod) return null;
  if (["Control", "Meta", "Shift", "Alt"].includes(pressed.key)) return null;
  // Letters are compared in upper case: with Shift held the browser gives "Z", without
  // it "z".
  const key = pressed.key.length === 1 ? pressed.key.toUpperCase() : pressed.key;
  return ["Mod", pressed.altKey ? "Alt" : "", pressed.shiftKey ? "Shift" : "", key].filter(Boolean).join("+");
}

/** A shortcut as the person reads it: "Ctrl+B", or "⌘B" on a Mac. */
export function shownShortcut(shortcut: string, mac: boolean): string {
  if (!mac) return shortcut.replace("Mod", "Ctrl");
  return shortcut.replace("Mod+", "⌘").replace("Shift+", "⇧").replace("Alt+", "⌥");
}
