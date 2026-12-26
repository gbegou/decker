// The changes made to the table of a chart: a value, a name, a color, a row, a series.
// Each gives a new chart, whose source (`writeChart`) is one change of the element, and so
// one step to undo.
//
// The rows are only in the numbers. A series is also in what draws it: a line has a call of
// its own, and columns a range (`bars(1, 3)`). `withColumn` and `withoutColumn` change those.

import type { Chart, Ink, Row, Value } from "./chartSource";
import { shownColor, type ThemeColors } from "./colors";
import { hexOf } from "../document/fields";
import type { Paint } from "../wire/Paint";
import type { Role } from "../wire/Role";

/** How many columns of the table a series takes: a point has two numbers. */
export const width = (chart: Chart) => (chart.shape === "points" ? 2 : 1);

/** How many columns of numbers the table has. */
export const columns = (chart: Chart) => (chart.shape === "slices" ? 1 : chart.series.length * width(chart));

/** The fewest rows it is drawn with: a radar has three branches at least. */
export const fewestRows = (chart: Chart) => (chart.shape === "categories" && chart.filled ? 3 : 1);

/** A copy with other rows. */
const withRows = (chart: Chart, rows: Row[]): Chart => ({ ...chart, rows });

/** The list with a value put in at a rank. */
const inserted = <T>(list: T[], at: number, ...values: T[]): T[] => [...list.slice(0, at), ...values, ...list.slice(at)];

/** The list without some of its values, from a rank on. */
const removed = <T>(list: T[], at: number, count = 1): T[] => [...list.slice(0, at), ...list.slice(at + count)];

/** The list with another value at a rank. */
const changed = <T>(list: T[], at: number, value: T): T[] => list.map((old, rank) => (rank === at ? value : old));

/** Whether a chart can show a value. */
export const takes = (chart: Chart, value: Value) => !chart.filled || value === null || value >= 0;

/**
 * The chart with another value in a cell. A pie and a radar have no empty value: it is 0. A point needs both
 * its numbers: the first one typed comes with a 0, and one taken out takes the other with it.
 */
export function withValue(chart: Chart, row: number, column: number, value: Value): Chart {
  const old = chart.rows[row];
  if (!old) return chart;
  let values = changed(old.values, column, value ?? (chart.filled ? 0 : null));
  if (chart.shape === "points") {
    const other = column % 2 === 0 ? column + 1 : column - 1;
    values = changed(values, other, value === null ? null : (values[other] ?? 0));
  }
  return withRows(chart, changed(chart.rows, row, { ...old, values }));
}

/** The chart with another name for a category or a slice. */
export function withRowName(chart: Chart, row: number, name: string): Chart {
  const old = chart.rows[row];
  return old ? withRows(chart, changed(chart.rows, row, { ...old, name })) : chart;
}

/** The chart with another name for a series. */
export const withSeriesName = (chart: Chart, series: number, name: string): Chart => ({
  ...chart,
  series: changed(chart.series, series, name),
});

/** The chart with another color for a series or a slice. */
export const withInk = (chart: Chart, rank: number, ink: Ink): Chart => ({ ...chart, colors: changed(chart.colors, rank, ink) });

/** The rows whose values are written in a way of their own, by their ranks from 0: `only: (0, 2,)`, `but: (1,)`. */
const PICKED = /\b(only|but): \(((?:\d+, ?)*)\)/g;

/** What is around the lists of a chart whose rows have other ranks; `null` for one that is gone. */
function aroundRows(chart: Chart, row: (old: number) => number | null): Chart["around"] {
  const [head, colors, data, drawing] = chart.around;
  const moved = drawing.replace(PICKED, (_, what: string, ranks: string) => {
    const kept = [...ranks.matchAll(/\d+/g)].map((found) => row(+found[0])).filter((rank) => rank !== null);
    return `${what}: (${kept.map((rank) => `${rank},`).join(" ")})`;
  });
  return [head, colors, data, moved];
}

/** The chart with a row more, after a rank; a color is asked for when it is a slice. */
export function withRow(chart: Chart, after: number, ink: (used: Ink[]) => Ink): Chart {
  const blank: Row = { name: "", values: Array.from({ length: columns(chart) }, () => (chart.filled ? 0 : null)) };
  // A point somewhere else would change the axes: the new one is on the one before, until it is moved.
  const row = chart.shape === "points" ? (chart.rows[Math.max(after, 0)] ?? { name: "", values: blank.values.map(() => 0) }) : blank;
  const rows = inserted(chart.rows, after + 1, row);
  const colors = chart.shape === "slices" ? inserted(chart.colors, after + 1, ink(chart.colors)) : chart.colors;
  return { ...chart, rows, colors, around: aroundRows(chart, (old) => (old > after ? old + 1 : old)) };
}

/** The chart without a row. */
export function withoutRow(chart: Chart, row: number): Chart {
  if (chart.rows.length <= fewestRows(chart)) return chart;
  const colors = chart.shape === "slices" ? removed(chart.colors, row) : chart.colors;
  const around = aroundRows(chart, (old) => (old === row ? null : old > row ? old - 1 : old));
  return { ...chart, rows: removed(chart.rows, row), colors, around };
}

/** The ranges of columns a drawing speaks of: `bars(1, 3)`. */
const RANGES = /\b(bars|values|sums)\((\d+), (\d+)\)/g;

/** The columns of a stacked series: the first of its stack, its own, the last. */
const STACKED = /\bstacked\((\d+), (\d+)(?:, of: (\d+))?\)/g;

/** The columns of the values written on a series: the first of its plot, its own, the last. */
const WRITTEN = /\bplaces\((\d+), (\d+), (\d+)/g;

/** What a drawing takes by its rank from 0: a color, the points of a series. */
const RANKS = /\b(data|colors)\.at\((\d+)\)/g;

/** The points of the line in a column. */
const POINTS = /\bpoints\((\d+)\)/g;

/** A drawing whose columns have other numbers; `last` gives that of the last of a range. */
function renumbered(drawing: string, column: (old: number) => number, last: (old: number) => number): string {
  return drawing
    .replace(RANGES, (_, what: string, from: string, to: string) => `${what}(${column(+from)}, ${last(+to)})`)
    .replace(STACKED, (_, from: string, own: string, of: string | undefined) => {
      const whole = of === undefined ? "" : `, of: ${last(+of)}`;
      return `stacked(${column(+from)}, ${column(+own)}${whole})`;
    })
    .replace(WRITTEN, (_, from: string, own: string, to: string) => `places(${column(+from)}, ${column(+own)}, ${last(+to)}`)
    .replace(RANKS, (_, what: string, rank: string) => `${what}.at(${column(+rank + 1) - 1})`)
    .replace(POINTS, (_, own: string) => `points(${column(+own)})`);
}

/** Whether a line of a drawing is the call that writes the values of a column on the plot. */
const writes = (line: string, column: number) =>
  line.includes("write-values(") && new RegExp(`\\b(?:places\\(\\d+, ${column},|data\\.at\\(${column - 1}\\))`).test(line);

/** Whether a line of a drawing is the call that draws the line, the area or the points in a column. */
function draws(line: string, column: number): boolean {
  return line.includes("plot.add(") && new RegExp(`\\b(?:points\\(${column}\\)|stacked\\(\\d+, ${column}[,)]|data\\.at\\(${column - 1}\\))`).test(line);
}

/** Whether what draws a chart can be given another series: it says by itself how each is drawn. */
export function takesSeries(chart: Chart): boolean {
  if (chart.shape === "slices") return false;
  const drawing = chart.around[3];
  // A radar goes through the names.
  if (/\bradarchart\(/.test(drawing) && drawing.includes("names.enumerate()")) return true;
  const inBars = [...drawing.matchAll(RANGES)].filter((found) => found[1] === "bars").map((found) => [+found[2]!, +found[3]!]);
  const lines = drawing.split("\n");
  return chart.series.every((_, series) => {
    const column = series + 1;
    return inBars.some(([from, to]) => from! <= column && column <= to!) || lines.some((line) => draws(line, column));
  });
}

/** The drawing with a column more after `after` (from 1), drawn as that one is. */
function withColumn(drawing: string, after: number): string {
  const moved = renumbered(drawing, (old) => (old > after ? old + 1 : old), (old) => (old >= after ? old + 1 : old));
  return moved
    .split("\n")
    .flatMap((line) => {
      if (!draws(line, after) && !writes(line, after)) return [line];
      const own = renumbered(line, (old) => (old === after ? old + 1 : old), (old) => old)
        // The start of its stack stays, also when the series copied is the first.
        .replace(/\b(?:stacked|places)\(\d+/, /\b(?:stacked|places)\(\d+/.exec(line)?.[0] ?? "");
      // What is on top of a stack is drawn first: the others cover the rest of its area.
      return /\bstacked\(|, fill: true/.test(line) ? [own, line] : [line, own];
    })
    .join("\n");
}

/** The drawing without a column. */
function withoutColumn(drawing: string, column: number): string {
  const kept = drawing.split("\n").filter((line) => !draws(line, column) && !writes(line, column)).join("\n");
  return renumbered(kept, (old) => (old > column ? old - 1 : old), (old) => (old >= column ? old - 1 : old))
    .split("\n")
    .filter((line) => !([...line.matchAll(RANGES)].some((found) => found[1] === "bars" && +found[3]! < +found[2]!)))
    .join("\n")
    .replace(RANGES, (range, _, from: string, to: string) => (+to < +from ? "GONE" : range))
    // An axis nothing is read on any more has no marks to space.
    .replace(/\bstep\(\((?:[-\d.]+, )*\.\.GONE,\), \d+\)/g, "auto")
    .replace(/\.\.GONE,? ?/g, "");
}

/** The chart with a series more, after a rank, drawn as that one is. */
export function withSeries(chart: Chart, after: number, ink: (used: Ink[]) => Ink): Chart {
  if (!takesSeries(chart)) return chart;
  const [size, at] = [width(chart), after + 1];
  const blank = (row: Row): Value[] => {
    // At the same places across as the series before, on 0.
    if (chart.shape === "points") return row.values[2 * after] === null ? [null, null] : [row.values[2 * after] ?? 0, 0];
    return [chart.filled ? 0 : null];
  };
  const [head, colors, data, drawing] = chart.around;
  return {
    ...chart,
    series: inserted(chart.series, at, ""),
    colors: inserted(chart.colors, at, ink(chart.colors)),
    rows: chart.rows.map((row) => ({ ...row, values: inserted(row.values, at * size, ...blank(row)) })),
    around: [head, colors, data, withColumn(drawing, at)],
  };
}

/** The chart without a series; the last one stays. */
export function withoutSeries(chart: Chart, series: number): Chart {
  if (chart.series.length < 2 || !takesSeries(chart)) return chart;
  const size = width(chart);
  const [head, colors, data, drawing] = chart.around;
  return {
    ...chart,
    series: removed(chart.series, series),
    colors: removed(chart.colors, series),
    rows: chart.rows.map((row) => ({ ...row, values: removed(row.values, series * size, size) })),
    around: [head, colors, data, withoutColumn(drawing, series + 1)],
  };
}

/** The roles of a theme given to new series, in this order. */
const NEXT: Role[] = ["color1", "color2", "color3", "color4", "color5", "accent", "quiet"];

/** The colors of new series once those of the theme are used, told apart also by who sees few of them (Okabe and Ito). */
const MORE = ["#0072b2", "#e69f00", "#009e73", "#cc79a7", "#56b4e9", "#d55e00", "#f0e442"];

/** A color for a new series: the first of the theme, then of `MORE`, that no other has. */
export function nextInk(used: Ink[], theme: ThemeColors | null): Ink {
  const hex = (ink: Ink) => (typeof ink === "object" && "markup" in ink ? ink.markup : hexOf(shownColor(ink, theme)));
  const taken = new Set(used.map(hex));
  const paint = (color: string): Paint => ({
    red: Number.parseInt(color.slice(1, 3), 16),
    green: Number.parseInt(color.slice(3, 5), 16),
    blue: Number.parseInt(color.slice(5, 7), 16),
  });
  const offered: Paint[] = [...(theme ? NEXT : []), ...MORE.map(paint)];
  return offered.find((color) => !taken.has(hex(color))) ?? offered[used.length % offered.length]!;
}
