// The keys of decker Library, for its box of keys (`HelpBox.svelte`) and for the page of keys of
// the manual (`manual/keys.mjs`). What each does is `say("manager.key.…")`.

import type { LibraryKind } from "$ui/wire/LibraryKind";

/** The name of each key in the words, and the key. */
const KEYS = [
  ["search", "Mod+F"],
  ["new", "Mod+N"],
  ["open", "Mod+O"],
  ["edit", "Enter"],
  ["cite", "Mod+Enter"],
  ["move", "↑ ↓"],
  ["extend", "Shift+↑ ↓"],
  ["all", "Mod+A"],
  ["delete", "Delete"],
  ["undo", "Mod+Z"],
  ["settings", "Mod+,"],
  ["save", "Mod+Enter"],
  ["help", "F1"],
  ["close", "Mod+W"],
] as const;

/** The notations and the pictures have the keys of the window, not those of the list. A library of pictures has no settings. */
const OF_ALL: readonly string[] = ["open", "undo", "help", "close"];

/** The keys of the window of a library. */
export const keysOf = (kind: LibraryKind) =>
  KEYS.filter(([name]) => kind === "Bibliography" || (kind === "Notations" && name === "settings") || OF_ALL.includes(name) || (kind === "Pictures" && name === "search"));
