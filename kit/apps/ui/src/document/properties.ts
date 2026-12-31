// What the status bar offers to show in the panel of properties (the inspector).
//
// The panel opens by itself for a formula, a citation or a block selected as a whole. For
// the rest that has properties (the table a cell is in, a heading, a list item, a theorem)
// it does not: opening a panel at each move of the caret would take room from the page and
// move the page sideways. Instead the status bar shows a small button naming the thing
// ("Heading properties"), only while the panel is closed, as a word processor's contextual
// tab does; F4 does the same from the keyboard. Once the panel is open it follows the caret.

import { THEOREMS } from "./shapes";
import type { Shown } from "../wire/Shown";
import type { Words } from "../words/en";

/** The names of the atoms the panel has fields for. */
const ATOMS: Partial<Record<string, keyof Words>> = {
  Math: "inspector.formula",
  Citation: "inspector.citation",
  Reference: "inspector.reference",
  IndexMark: "inspector.index",
};

/**
 * The name of what the selection is in that has a panel of properties, `null` when it has
 * none (ordinary text). A block selected as a whole is named by the panel's own title, as
 * its kind is not in what the session describes of the selection.
 */
export function propertiesOf(shown: Shown | null): keyof Words | null {
  if (!shown) return null;
  if (shown.atom) return ATOMS[shown.atom.type] ?? null;
  const selection = shown.selection;
  if (selection.type === "Block") return "inspector.title";
  if (selection.type !== "Text") return null;
  const part = selection.value.focus.part.type;
  if (part === "Cell") return "inspector.table";
  if (part === "Caption") return "inspector.title";
  switch (shown.shape?.type) {
    case "Heading":
      return "inspector.heading";
    case "Item":
      return "inspector.item";
    case "Theorem": {
      // A solution, a lemma: by its own name. One of a kind of the author's own has none here.
      const known = THEOREMS.find((kind) => shown.shape?.type === "Theorem" && kind === shown.shape.value);
      return known ? `shape.${known}` : "inspector.title";
    }
    default:
      return null;
  }
}
