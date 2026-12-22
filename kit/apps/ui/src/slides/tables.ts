// Tables on slides, as the window needs to know them: the cell the caret is in, and the
// commands of the Table menu for that cell. What a slide's commands act on is selected, so
// they name no element, unlike those of a document (document/tables.ts).

import { mergeAt, widerMerge, type CellPlace, type TableAction } from "../document/tables";
import type { SlideCommand } from "../wire/SlideCommand";
import type { SlideSelection } from "../wire/SlideSelection";
import type { TableBox } from "../wire/TableBox";

/** What the Table menu does at a cell: rows and columns, and joining cells. */
export type CellAction = TableAction | "mergeRight" | "mergeDown" | "splitCell";

/** The cell of a table the caret is in; `null` when it is not in one. */
export function cellOf(selection: SlideSelection | null | undefined): CellPlace | null {
  if (selection?.type !== "Text") return null;
  const { part } = selection.value.to;
  return part.type === "Cell" ? part.value : null;
}

/** The command of an action at a cell; `null` when it cannot be done there. */
export function cellCommand(action: CellAction, box: TableBox, cell: CellPlace): SlideCommand | null {
  const { table } = box;
  const { row, column } = cell;
  switch (action) {
    case "rowAbove":
      return { type: "InsertRow", value: { at: row } };
    case "rowBelow":
      return { type: "InsertRow", value: { at: row + 1 } };
    case "columnLeft":
      return { type: "InsertColumn", value: { at: column } };
    case "columnRight":
      return { type: "InsertColumn", value: { at: column + 1 } };
    case "removeRow":
      return table.rows.length > 1 ? { type: "RemoveRow", value: { row } } : null;
    case "removeColumn":
      return table.columns.length > 1 ? { type: "RemoveColumn", value: { column } } : null;
    case "mergeRight":
    case "mergeDown": {
      const merge = widerMerge(table, cell, action === "mergeRight" ? "right" : "down");
      return merge ? { type: "MergeCells", value: merge } : null;
    }
    case "splitCell": {
      const merge = mergeAt(table, cell);
      return merge ? { type: "UnmergeCells", value: { row: merge.row, column: merge.column } } : null;
    }
  }
}
