// The commands of the Insert menu beyond formulas, figures and tables: a page break,
// the lists the document builds from itself, raw Typst, an index entry, and the
// shortcuts that make a paragraph a heading.
//
// Kept apart from commands.ts so that each file stays short; `commandsOf` adds these
// to the registry with the others.

import type { Command } from "$ui/commands/registry";
import { ANSWER, LISTINGS, listingBlock } from "$ui/document/insert";
import type { OpenDocument } from "$ui/document/open.svelte";
import type { Shape } from "$ui/wire/Shape";

/** What these commands need from the window. */
export interface InsertWindow {
  /** Adds a block of raw Typst and opens its panel. */
  insertRaw: () => void;
  /** Marks the caret's place for the index and opens the panel of the mark. */
  insertIndexEntry: () => void;
}

export function insertCommands(document: OpenDocument, window: InsertWindow): Command[] {
  /** A command that gives the paragraph of the caret a shape: a heading, a paragraph. */
  const shape = (id: "heading1" | "heading2" | "heading3" | "paragraph" | "bulletList" | "numberList", value: Shape, shortcut: string): Command => ({
    id,
    shortcut,
    active: () => JSON.stringify(document.shown?.shape) === JSON.stringify(value),
    run: () => document.input({ type: "Shape", value }),
  });
  /** Prints a named value where the caret is. */
  const putValue = (name: string) => document.putInline([{ kind: { type: "Math", value: { source: `val.${name}` } }, revision: null, comments: [] }]);
  return [
    {
      id: "insertPageBreak",
      shortcut: "Mod+Enter",
      run: () => document.input({ type: "PutBlock", value: { type: "PageBreak" } }),
    },
    { id: "insertAnswer", run: () => document.input({ type: "PutBlock", value: ANSWER }) },
    { id: "insertPoints", run: () => putValue("points") },
    { id: "insertExercisePoints", run: () => putValue("exercisePoints") },
    ...LISTINGS.map(
      ({ id, listing }): Command => ({ id, run: () => document.input({ type: "PutBlock", value: listingBlock(listing) }) }),
    ),
    { id: "insertRaw", run: window.insertRaw },
    { id: "insertIndexEntry", shortcut: "Mod+Alt+X", run: window.insertIndexEntry, opens: true },
    shape("heading1", { type: "Heading", value: 1 }, "Mod+Alt+1"),
    shape("heading2", { type: "Heading", value: 2 }, "Mod+Alt+2"),
    shape("heading3", { type: "Heading", value: 3 }, "Mod+Alt+3"),
    shape("paragraph", { type: "Paragraph" }, "Mod+Alt+0"),
    shape("bulletList", { type: "Item", value: { ordered: false } }, "Mod+Shift+L"),
    shape("numberList", { type: "Item", value: { ordered: true } }, "Mod+Shift+O"),
    {
      id: "insertAppendix",
      run: () => document.input({ type: "PutBlock", value: { type: "Heading", value: { level: 1, text: [], numbered: true, appendix: true, file: null, section_language: null } } }),
    },
  ];
}
