import { expect, test } from "vitest";
import { emptyTable } from "../document/tables";
import type { TableBox } from "../wire/TableBox";
import type { Table } from "../wire/Table";
import { cellCommand, cellOf } from "./tables";

const box = (merges: Table["merges"] = []): TableBox => ({
  table: { ...(emptyTable(2, 2) as { value: Table }).value, merges },
  fills: [],
  stroke: null,
  size: null,
  heights: [],
  rtl: false,
});

test("the cell of the caret is found, and no other text's", () => {
  const at = (part: object) => ({ type: "Text", value: { from: {}, to: { element: 1, part, offset: 0 } } }) as never;
  expect(cellOf(at({ type: "Cell", value: { row: 1, column: 0 } }))).toEqual({ row: 1, column: 0 });
  expect(cellOf(at({ type: "Caption" }))).toBeNull();
  expect(cellOf({ type: "Nothing" })).toBeNull();
});

test("cells are joined up to the edge of the table and split again", () => {
  const first = { row: 0, column: 0 };
  expect(cellCommand("mergeRight", box(), first)).toEqual({ type: "MergeCells", value: { row: 0, column: 0, rows: 1, columns: 2 } });
  expect(cellCommand("mergeRight", box(), { row: 0, column: 1 })).toBeNull();
  expect(cellCommand("splitCell", box(), first)).toBeNull();
  const merged = box([{ row: 0, column: 0, rows: 1, columns: 2 }]);
  expect(cellCommand("splitCell", merged, { row: 0, column: 1 })).toEqual({ type: "UnmergeCells", value: first });
  expect(cellCommand("mergeDown", merged, first)).toEqual({ type: "MergeCells", value: { row: 0, column: 0, rows: 2, columns: 2 } });
});

test("rows go above and below the cell", () => {
  expect(cellCommand("rowBelow", box(), { row: 1, column: 0 })).toEqual({ type: "InsertRow", value: { at: 2 } });
  expect(cellCommand("removeRow", box(), { row: 1, column: 0 })).toEqual({ type: "RemoveRow", value: { row: 1 } });
});
