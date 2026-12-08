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
