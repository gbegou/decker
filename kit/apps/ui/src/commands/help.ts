// The page of shortcuts (F1): every command that has one, with its name, in the order
// of the registry, grouped by the menu it is in.

import type { Words } from "../words/en";
import type { CommandId, Registry } from "./registry";
import { shownShortcut } from "./shortcut";

/** One line of the page: what a key does. */
export interface KeyLine {
  /** The id of the command. */
  id: CommandId;
  /** Its name. */
  name: string;
  /** The keys, as the person reads them. */
  keys: string;
}

/** A menu and the commands of it that have a shortcut. */
export interface KeyGroup {
  /** The menu's title, as a name of the words table. */
  title: keyof Words;
  lines: KeyLine[];
}

/**
 * The shortcuts of a registry, one group for each menu that has some. `menus` is the
 * menu bar: a title and the ids of its items (a `|` is a separator). Commands in no menu
 * come last, under `other`.
 */
export function keyGroups(
  commands: Registry,
  menus: { title: keyof Words; items: (CommandId | "|")[] }[],
  mac: boolean,
  other: keyof Words,
): KeyGroup[] {
  const lineOf = (id: CommandId): KeyLine | null => {
    const command = commands.all().find((candidate) => candidate.id === id);
    if (!command?.shortcut) return null;
    return { id, name: commands.name(command.id), keys: shownShortcut(command.shortcut, mac) };
  };
  const placed = new Set<CommandId>();
  const groups: KeyGroup[] = [];
  for (const menu of menus) {
    const lines: KeyLine[] = [];
    for (const id of menu.items) {
      // A command may be in two menus: it is listed once, in the first.
      if (id === "|" || placed.has(id)) continue;
      const line = lineOf(id);
      if (line) {
        lines.push(line);
        placed.add(id);
      }
    }
    if (lines.length > 0) groups.push({ title: menu.title, lines });
  }
  const rest = commands.all().map((command) => command.id).filter((id) => !placed.has(id));
  const lines = rest.map(lineOf).filter((line): line is KeyLine => line !== null);
  if (lines.length > 0) groups.push({ title: other, lines });
  return groups;
}
