// Tables, as the window needs to know them: which cell the caret is in, and the
// commands of the Table menu for that cell.
//
// The work itself (adding a row, keeping merged cells right) is done on the Rust
// side (decker-doc, edit/tables.rs); these functions only say which row or column is
// meant.

import type { BlockId } from "../wire/BlockId";
import type { BlockKind } from "../wire/BlockKind";
import type { Command } from "../wire/Command";
import type { Selection } from "../wire/Selection";

/** A cell of a table. Rows and columns count from 0. */
export interface Cell {
  block: BlockId;
  row: number;
  column: number;
}

/** The cell the caret is in, or `null` when it is not in a table. */
export function cellOf(selection: Selection | null | undefined): Cell | null {
  if (selection?.type !== "Text") return null;
  const { block, part } = selection.value.focus;
  return part.type === "Cell" ? { block, row: part.value.row, column: part.value.column } : null;
}

/** An empty table of a size, its first row being the header. */
export function emptyTable(rows: number, columns: number): BlockKind {
  return {
    type: "Table",
    value: {
      columns: Array.from({ length: columns }, () => ({ align: "Left" as const, width: null })),
      // An empty text is an empty list of elements.
      rows: Array.from({ length: rows }, () => Array.from({ length: columns }, () => [])),
      header_rows: rows > 1 ? 1 : 0,
      merges: [],
      caption: [],
    },
  };
}

/** What the Table menu can do at a cell. */
export type TableAction = "rowAbove" | "rowBelow" | "columnLeft" | "columnRight" | "removeRow" | "removeColumn";

/** The editing command for an action of the Table menu at a cell. */
export function tableCommand(action: TableAction, cell: Cell): Command {
  const { block, row, column } = cell;
  switch (action) {
    case "rowAbove":
      return { type: "InsertRow", value: { block, at: row } };
    case "rowBelow":
      return { type: "InsertRow", value: { block, at: row + 1 } };
    case "columnLeft":
      return { type: "InsertColumn", value: { block, at: column } };
    case "columnRight":
      return { type: "InsertColumn", value: { block, at: column + 1 } };
    case "removeRow":
      return { type: "RemoveRow", value: { block, row } };
    case "removeColumn":
      return { type: "RemoveColumn", value: { block, column } };
  }
}
