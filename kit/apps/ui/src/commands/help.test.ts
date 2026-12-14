import { expect, test } from "vitest";
import { keyGroups } from "./help";
import { Registry } from "./registry";
import { shortcutOf } from "./shortcut";

test("the page of shortcuts groups the commands that have one by menu, each once", () => {
  const registry = new Registry();
  registry.add(
    { id: "save", shortcut: "Mod+S", run: () => {} },
    { id: "open", run: () => {} },
    { id: "bold", shortcut: "Mod+B", run: () => {} },
    { id: "zoomIn", shortcut: "Mod++", run: () => {} },
  );
  const menus = [
    { title: "menu.file" as const, items: ["open", "save", "|", "bold"] as const },
    { title: "menu.edit" as const, items: ["bold"] as const },
  ].map((menu) => ({ title: menu.title, items: [...menu.items] }));
  const groups = keyGroups(registry, menus, false, "menu.view");
  expect(groups.map((group) => [group.title, group.lines.map((line) => line.keys)])).toEqual([
    ["menu.file", ["Ctrl+S", "Ctrl+B"]],
    ["menu.view", ["Ctrl++"]],
  ]);
});

test("a function key is a shortcut without Control", () => {
  const pressed = { key: "F1", ctrlKey: false, metaKey: false, shiftKey: false, altKey: false };
  expect(shortcutOf(pressed, false)).toBe("F1");
  expect(shortcutOf({ ...pressed, key: "a" }, false)).toBeNull();
});
