// A table copied from a spreadsheet, put in the table of a chart. A spreadsheet copies its
// cells as text: a tab between the columns, a new line between the rows.

import { columns, takes, width, withRow, withRowName, withSeries, withSeriesName, withValue } from "./chart";
import type { Chart, Ink, Value } from "./chartSource";

/** Whether a text copied is a table: more than one cell. A single one is typed in its cell. */
export const isTable = (text: string) => /[\t\n]/.test(text.replace(/\r?\n$/, ""));

/** The cells of a table copied from a spreadsheet, row by row. A cell with a line break in it is between quotes. */
export function cellsOf(text: string): string[][] {
  const rows: string[][] = [[]];
  const pattern = /(?:"((?:[^"]|"")*)"(?=[\t\r\n]|$)|([^\t\r\n]*))(\t|\r\n|\n|\r|$)/y;
  while (pattern.lastIndex < text.length) {
    const [, quoted, plain, end] = pattern.exec(text) ?? [];
    rows.at(-1)!.push((quoted?.replaceAll('""', '"') ?? plain ?? "").replace(/\s+/g, " ").trim());
    if (end && end !== "\t" && pattern.lastIndex < text.length) rows.push([]);
    // A row can end with an empty cell: nothing follows its tab.
    if (end === "\t" && pattern.lastIndex === text.length) rows.at(-1)!.push("");
  }
  return rows;
}

/** How the numbers of a table are written. */
export interface Writing {
  /** Whether the comma is the decimal mark (1,5), and not between the thousands (1,500). */
  comma?: boolean;
  /** Whether the chart keeps shares out of 1, and shows them as percents: `12 %` is then 0.12. */
  shares?: boolean;
}

/** Whether the comma is the decimal mark in some cells: one has it where no thousands can be. */
export const usesComma = (cells: string[]) =>
  cells.some((cell) => /^[-−(]?[\d\s.]*\d,(?:\d{1,2}|\d{4,})\s*[%)€]?$/.test(cell) || /^[-−(]?0,\d+/.test(cell));

/** The number a cell says: `null` for an empty one, `undefined` when it says something else. */
export function numberIn(cell: string, { comma = false, shares = false }: Writing = {}): Value | undefined {
  let text = cell.replace(/[\s  ']/g, "").replace(/^[$€£¥]|[$€£¥]$/g, "").replace("−", "-");
  if (text === "") return null;
  const below = /^\((.+)\)$/.exec(text);
  if (below) text = `-${below[1]}`;
  const percent = text.endsWith("%");
  if (percent) text = text.slice(0, -1);
  const [dot, mark] = [text.lastIndexOf("."), text.lastIndexOf(",")];
  if (dot >= 0 && mark >= 0) {
    // Of the two, the last is the decimal mark.
    text = dot > mark ? text.replaceAll(",", "") : text.replaceAll(".", "").replace(",", ".");
  } else if (mark >= 0) {
    const thousands = !comma && !usesComma([text]) && /^-?\d{1,3}(?:,\d{3})+$/.test(text);
    text = thousands ? text.replaceAll(",", "") : text.replace(",", ".");
  } else if (comma && /^-?\d{1,3}(?:\.\d{3})+$/.test(text)) {
    text = text.replaceAll(".", "");
  }
  if (!/^[-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?$/i.test(text)) return undefined;
  const number = Number(text);
  // Twelve divided by a hundred, without the last digits of a computer.
  return percent && shares ? Number((number / 100).toPrecision(12)) : number;
}

/** Whether a chart keeps shares out of 1 (see `axis` of `charts/write.rs`). */
export const keepsShares = (chart: Chart) => chart.around[3].includes("calc.round(v * 100");

/** What came of a table pasted. */
export interface Pasted {
  chart: Chart;
  /** How many cells had something else than a number the chart can show: they are empty. */
  skipped: number;
}

/** A place in the table; -1 is the row of the names of the series, and the column of those of the rows. */
export interface Place {
  row: number;
  column: number;
}

/** Whether a table has a row of names above its numbers. */
function hasHeader(cells: string[][]): boolean {
  const [first, ...rest] = cells.map((row) => row.slice(1));
  const number = (cell: string) => typeof numberIn(cell) === "number";
  return !!first && first.some((cell) => cell !== "") && !first.some(number) && rest.some((row) => row.some(number));
}

/** Puts a value in a cell. */
function put(into: Pasted, row: number, column: number, cell: string, writing: Writing): Pasted {
  const value = numberIn(cell, writing);
  const fits = value !== undefined && takes(into.chart, value);
  return { chart: withValue(into.chart, row, column, fits ? value : null), skipped: into.skipped + (fits ? 0 : 1) };
}

/** The chart with rows and series added until it has so many. */
function grown(chart: Chart, rows: number, series: number, ink: (used: Ink[]) => Ink): Chart {
  let next = chart;
  while (next.series.length < series) {
    const more = withSeries(next, next.series.length - 1, ink);
    if (more === next) break;
    next = more;
  }
  while (next.rows.length < rows) next = withRow(next, next.rows.length - 1, ink);
  return next;
}

/** The chart of a whole table, with its names: it takes the place of what there was. */
function replaced(chart: Chart, cells: string[][], ink: (used: Ink[]) => Ink, writing: Writing): Pasted {
  const [header = [], ...body] = cells;
  const count = Math.max(...cells.map((row) => row.length)) - 1;
  let next = grown(chart, body.length, count, ink);
  next = { ...next, rows: next.rows.slice(0, Math.max(body.length, 1)) };
  if (next.shape === "slices") next = { ...next, colors: next.colors.slice(0, next.rows.length) };
  next.series.forEach((_, series) => (next = withSeriesName(next, series, header[series + 1] ?? "")));
  let done: Pasted = { chart: next, skipped: 0 };
  next.rows.forEach((_, row) => {
    const own = body[row] ?? [];
    if (done.chart.shape !== "points") done.chart = withRowName(done.chart, row, own[0] ?? "");
    const across = numberIn(own[0] ?? "", writing);
    for (let column = 0; column < Math.max(1, next.series.length); column += 1) {
      const cell = own[column + 1] ?? "";
      if (done.chart.shape !== "points") done = put(done, row, column, cell, writing);
      else {
        // The first column of the table is what is across, for every series.
        const empty = across === null || across === undefined || cell === "";
        done = put(done, row, 2 * column, empty ? "" : (own[0] ?? ""), writing);
        if (!empty) done = put(done, row, 2 * column + 1, cell, writing);
      }
    }
  });
  return done;
}

/**
 * The chart with a table put in from a place on: rows and series are added when it is larger. A whole table,
 * with a row of names above its numbers, takes the place of all there was when it is pasted in the first row.
 */
export function pasted(chart: Chart, at: Place, cells: string[][], ink: (used: Ink[]) => Ink): Pasted {
  const writing: Writing = { comma: usesComma(cells.flat()), shares: keepsShares(chart) };
  if (at.row === 0 && at.column <= 0 && hasHeader(cells)) return replaced(chart, cells, ink, writing);
  const across = Math.max(...cells.map((row) => row.length));
  const series = chart.shape === "slices" ? 0 : Math.ceil((at.column + across) / width(chart));
  let done: Pasted = { chart: grown(chart, at.row + cells.length, series, ink), skipped: 0 };
  cells.forEach((own, down) => {
    const row = at.row + down;
    own.forEach((cell, right) => {
      const column = at.column + right;
      if (row < 0) {
        // The name of a series of points is over its two columns.
        if (column >= 0 && column % width(chart) === 0) done.chart = withSeriesName(done.chart, column / width(chart), cell);
      } else if (column < 0) done.chart = withRowName(done.chart, row, cell);
      else if (column < columns(done.chart)) done = put(done, row, column, cell, writing);
    });
  });
  return done;
}
