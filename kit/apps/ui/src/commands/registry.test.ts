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

test("what a command does before it waits its turn is done at once, when it can run", () => {
  const did: string[] = [];
  const waiting: (() => void)[] = [];
  const registry = new Registry({ run: (command) => void waiting.push(command) });
  const pressed = (key: string) => ({ key, ctrlKey: true, metaKey: false, shiftKey: false, altKey: false });
  registry.add({ id: "save", shortcut: "Mod+S", before: () => did.push("before"), run: () => did.push("run") });
  registry.add({ id: "undo", shortcut: "Mod+Z", before: () => did.push("never"), run: () => {}, enabled: () => false });
  registry.press(pressed("z"), false);
  registry.press(pressed("s"), false);
  expect(did).toEqual(["before"]);
  waiting.forEach((command) => command());
  expect(did).toEqual(["before", "run"]);
});

test("a command that looks at nothing says so to what keeps the order", () => {
  const asked: unknown[] = [];
  const registry = new Registry({ run: (_, how) => void asked.push(how?.atOnce) });
  registry.add({ id: "find", shortcut: "Mod+F", run: () => {}, atOnce: true }, { id: "save", shortcut: "Mod+S", run: () => {} });
  registry.press(ctrl("f"), false);
  registry.press(ctrl("s"), false);
  expect(asked).toEqual([true, undefined]);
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

test("a command chosen in a menu first does what must be done at once, as its shortcut does", () => {
  const ran: string[] = [];
  const registry = new Registry();
  registry.add({ id: "insertTextBox", shortcut: "Mod+Shift+T", before: () => ran.push("before"), run: () => ran.push("run") });
  registry.choose("insertTextBox");
  expect(ran).toEqual(["before", "run"]);
});

test("a command found by another word for it goes to what the word names", () => {
  const ran: string[] = [];
  const registry = new Registry();
  registry.add({ id: "toggleDocument", run: () => ran.push("run"), runFor: (word) => ran.push(word) }, { id: "save", run: () => ran.push("save") });
  registry.choose("toggleDocument");
  registry.choose("toggleDocument", "margins");
  registry.choose("save", "write");
  expect(ran).toEqual(["run", "margins", "save"]);
});
