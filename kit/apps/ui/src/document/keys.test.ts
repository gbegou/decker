import { expect, test } from "vitest";
import type { Pressed } from "../commands/shortcut";
import { shortcutOf, shownShortcut } from "../commands/shortcut";
import { inputOf } from "./keys";

const press = (key: string, held: Partial<Pressed> = {}): Pressed => ({
  key,
  ctrlKey: false,
  metaKey: false,
  shiftKey: false,
  altKey: false,
  ...held,
});

test("an arrow moves, with shift it extends, with control it goes by words", () => {
  expect(inputOf(press("ArrowLeft"), false)).toEqual({ type: "Key", value: { key: "Left", extend: false, word: false } });
  expect(inputOf(press("ArrowRight", { shiftKey: true, ctrlKey: true }), false)).toEqual({
    type: "Key",
    value: { key: "Right", extend: true, word: true },
  });
});

test("on a mac, option goes by words and command to the ends", () => {
  expect(inputOf(press("ArrowLeft", { altKey: true }), true)).toEqual({
    type: "Key",
    value: { key: "Left", extend: false, word: true },
  });
  expect(inputOf(press("ArrowUp", { metaKey: true }), true)).toEqual({
    type: "Key",
    value: { key: "DocumentStart", extend: false, word: false },
  });
});

test("control with home goes to the start of the document", () => {
  expect(inputOf(press("Home", { ctrlKey: true }), false)).toEqual({
    type: "Key",
    value: { key: "DocumentStart", extend: false, word: false },
  });
});

test("shift does not extend with backspace, and means backwards with tab", () => {
  expect(inputOf(press("Backspace", { shiftKey: true }), false)).toEqual({
    type: "Key",
    value: { key: "Backspace", extend: false, word: false },
  });
  expect(inputOf(press("Tab", { shiftKey: true }), false)).toEqual({
    type: "Key",
    value: { key: "Tab", extend: true, word: false },
  });
});

test("a character is not an editing key", () => {
  expect(inputOf(press("a"), false)).toBeNull();
});

test("shortcuts are named the same on every system", () => {
  expect(shortcutOf(press("b", { ctrlKey: true }), false)).toBe("Mod+B");
  expect(shortcutOf(press("Z", { metaKey: true, shiftKey: true }), true)).toBe("Mod+Shift+Z");
  expect(shortcutOf(press("b"), false)).toBeNull();
  expect(shortcutOf(press("Control", { ctrlKey: true }), false)).toBeNull();
  // Control alone is not the shortcut key of a Mac.
  expect(shortcutOf(press("b", { ctrlKey: true }), true)).toBeNull();
});

test("shortcuts are shown the way the system writes them", () => {
  expect(shownShortcut("Mod+Shift+Z", false)).toBe("Ctrl+Shift+Z");
  expect(shownShortcut("Mod+Shift+Z", true)).toBe("⌘⇧Z");
  expect(shownShortcut("Mod+Shift+PageDown", false)).toBe("Ctrl+Shift+Page Down");
});

test("enter with control is the shortcut of a page break, not a key of the text", () => {
  expect(inputOf(press("Enter", { ctrlKey: true }), false)).toBeNull();
  expect(inputOf(press("Enter", { metaKey: true }), true)).toBeNull();
  expect(shortcutOf(press("Enter", { ctrlKey: true }), false)).toBe("Mod+Enter");
  expect(inputOf(press("Enter"), false)).toEqual({ type: "Key", value: { key: "Enter", extend: false, word: false } });
});
