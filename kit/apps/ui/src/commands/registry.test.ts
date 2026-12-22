import { expect, test } from "vitest";
import { Registry } from "./registry";

const ctrl = (key: string) => ({ key, ctrlKey: true, metaKey: false, shiftKey: false, altKey: false });

test("a shortcut runs its command, unless the command cannot be done now", () => {
  const ran: string[] = [];
  const registry = new Registry();
  registry.add(
    { id: "save", shortcut: "Mod+S", run: () => ran.push("save") },
    { id: "undo", shortcut: "Mod+Z", run: () => ran.push("undo"), enabled: () => false },
  );
  expect(registry.press(ctrl("s"), false)).toBe(true);
  // The key is still taken (the browser must not act on it), but nothing runs.
  expect(registry.press(ctrl("z"), false)).toBe(true);
  expect(registry.press(ctrl("q"), false)).toBe(false);
  expect(ran).toEqual(["save"]);
});

test("in a field, only the commands that work everywhere take their shortcut", () => {
  const ran: string[] = [];
  const registry = new Registry();
  registry.add(
    { id: "save", shortcut: "Mod+S", run: () => ran.push("save"), everywhere: true },
    { id: "bold", shortcut: "Mod+B", run: () => ran.push("bold") },
  );
  expect(registry.press(ctrl("s"), false, true)).toBe(true);
  expect(registry.press(ctrl("b"), false, true)).toBe(false);
  expect(ran).toEqual(["save"]);
});

test("a character typed with AltGr is no shortcut, though Windows reports Control and Alt", () => {
  const ran: string[] = [];
  const registry = new Registry();
  registry.add({ id: "toggleSource", shortcut: "Mod+Alt+@", run: () => ran.push("source") });
  // AltGr+0 on a French keyboard types "@".
  const altGr = { key: "@", ctrlKey: true, metaKey: false, shiftKey: false, altKey: true };
  expect(registry.press({ ...altGr, getModifierState: (key: string) => key === "AltGraph" }, false)).toBe(false);
  // The same keys held as Control and Alt on their own still make the shortcut.
  expect(registry.press({ ...altGr, getModifierState: () => false }, false)).toBe(true);
  expect(ran).toEqual(["source"]);
});
