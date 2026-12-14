import { expect, test } from "vitest";
import type { Table } from "../wire/Table";
import type { Part } from "../wire/Part";
import type { Selection } from "../wire/Selection";
import { cellOf, emptyTable, mergeAt, tableCommand, widerMerge } from "./tables";

const caretIn = (part: Part): Selection => {
  const at = { block: 7, part, offset: 0 };
  return { type: "Text", value: { anchor: at, focus: at } };
};

test("the cell of the caret is found, and there is none outside a table", () => {
  const inCell = caretIn({ type: "Cell", value: { row: 2, column: 1 } });
  expect(cellOf(inCell)).toEqual({ block: 7, row: 2, column: 1 });
  expect(cellOf(caretIn({ type: "Body" }))).toBeNull();
  expect(cellOf({ type: "Block", value: 7 })).toBeNull();
  expect(cellOf(null)).toBeNull();
});

test("an empty table has its size and one header row", () => {
  const table = emptyTable(3, 2);
  if (table.type !== "Table") throw new Error("not a table");
  expect(table.value.rows.length).toBe(3);
  expect(table.value.rows.every((row) => row.length === 2)).toBe(true);
  expect(table.value.columns.length).toBe(2);
  expect(table.value.header_rows).toBe(1);
});

test("the actions of the menu name the row or the column next to the caret", () => {
  const cell = { block: 7, row: 2, column: 1 };
  expect(tableCommand("rowAbove", cell)).toEqual({ type: "InsertRow", value: { block: 7, at: 2 } });
  expect(tableCommand("rowBelow", cell)).toEqual({ type: "InsertRow", value: { block: 7, at: 3 } });
  expect(tableCommand("columnRight", cell)).toEqual({ type: "InsertColumn", value: { block: 7, at: 2 } });
  expect(tableCommand("removeColumn", cell)).toEqual({ type: "RemoveColumn", value: { block: 7, column: 1 } });
});

test("a cell merges with the next to the right or below, and a merged cell grows", () => {
  const kind = emptyTable(3, 3);
  if (kind.type !== "Table") throw new Error("a table");
  const table: Table = kind.value;
  const cell = { block: 1, row: 0, column: 1 };
  expect(widerMerge(table, cell, "right")).toEqual({ row: 0, column: 1, rows: 1, columns: 2 });
  // At the right edge, nothing to merge with.
  expect(widerMerge(table, { ...cell, column: 2 }, "right")).toBeNull();
  const merged = { ...table, merges: [{ row: 0, column: 1, rows: 1, columns: 2 }] };
  expect(mergeAt(merged, { ...cell, column: 2 })).toEqual({ row: 0, column: 1, rows: 1, columns: 2 });
  expect(widerMerge(merged, cell, "down")).toEqual({ row: 0, column: 1, rows: 2, columns: 2 });
  expect(mergeAt(merged, { ...cell, row: 1 })).toBeNull();
});
