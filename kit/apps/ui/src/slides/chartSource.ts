// The numbers of a chart, read from its Typst source and written back.
//
// A chart made from an Office file, or by the command Chart, starts with three lists: the
// names of its series, their colors, and its numbers (`decker-convert/src/from_pptx/charts/write.rs`).
// What draws it comes after, and takes all it shows from them. Only sources of that form are
// read here: any other Typst is left to the field of the markup. What is not one of the lists
// is kept as it is, letter for letter.

import { colorOf, hexOf } from "../document/fields";
import type { Paint } from "../wire/Paint";
import type { Role } from "../wire/Role";
import { ROLES } from "./colors";

/**
 * What the numbers of a chart are: a value for each category in each series; the points of each series,
 * across and up; or the slices of one pie.
 */
export type Shape = "categories" | "points" | "slices";

/** A color: one the panel can choose, or some other Typst, kept as it is written. */
export type Ink = Paint | { markup: string };

/** A value; `null` for none. */
export type Value = number | null;

/** A row of the table. */
export interface Row {
  /** The name of the category, or of the slice; empty for points. */
  name: string;
  /** One for each series; two, across and up, for points; one for a slice. */
  values: Value[];
}

/** A chart as the panel edits it. */
export interface Chart {
  shape: Shape;
  /** The names of the series; none for the slices of a pie. */
  series: string[];
  /** The color of each series, or of each slice. */
  colors: Ink[];
  rows: Row[];
  /** Whether it can show nothing below 0, nor leave a value out: a pie, a radar. */
  filled: boolean;
  /** The source before each of the three lists, and after the last. */
  around: [string, string, string, string];
}

/** A value as Typst writes it: a list, a text, a number, `none`, or something else. */
type Literal = Literal[] | string | number | null | { markup: string };

/** Thrown where a list holds what the panel cannot edit. */
class Unknown extends Error {}

/** Reads the values of a source, one after the other. */
class Reader {
  /** Reads `source` from a place on. */
  constructor(
    private readonly source: string,
    public at: number,
  ) {}

  /** Goes over what matches at this place, and gives it; `null` when nothing does. */
  private take(pattern: RegExp): string | null {
    pattern.lastIndex = this.at;
    const found = pattern.exec(this.source)?.[0];
    if (found === undefined) return null;
    this.at += found.length;
    return found;
  }

  /** The value here. A list with a remark in it is not read: the remark would be lost. */
  value(): Literal {
    this.take(/\s*/y);
    if (this.take(/\(/y)) return this.list();
    const text = this.take(/"(?:[^"\\]|\\.)*"/y);
    if (text !== null) return unescaped(text.slice(1, -1));
    const number = this.take(/[-−+]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?(?![\w%.])/iy);
    if (number !== null) return Number(number.replace("−", "-"));
    if (this.take(/none\b/y)) return null;
    // A call or a name, such as `rgb("#1f4e8c")` or `blue.lighten(20%)`.
    const markup = this.take(/[a-z][\w.-]*(?:\([^()]*\)(?:\.[\w-]+)?)*/iy);
    if (markup === null) throw new Unknown();
    return { markup };
  }

  /** The values of a list, its bracket opened. */
  private list(): Literal[] {
    const values: Literal[] = [];
    for (;;) {
      this.take(/\s*/y);
      if (this.take(/\)/y)) return values;
      values.push(this.value());
      this.take(/\s*/y);
      if (!this.take(/,/y)) {
        // Between brackets without a comma is a value, not a list of one.
        if (values.length < 2 || !this.take(/\)/y)) throw new Unknown();
        return values;
      }
    }
  }
}

/** The text a string of Typst stands for. */
function unescaped(inside: string): string {
  const LETTERS: Record<string, string> = { n: "\n", r: "\r", t: "\t" };
  return inside.replace(/\\(?:u\{([0-9a-f]+)\}|(.))/gi, (_, code: string | undefined, letter: string) =>
    code ? String.fromCodePoint(Math.min(Number.parseInt(code, 16), 0x10ffff)) : (LETTERS[letter] ?? letter),
  );
}

/** The value as a list; what is none is not a chart's. */
function listOf(value: Literal): Literal[] {
  if (!Array.isArray(value)) throw new Unknown();
  return value;
}

/** The value as a text. */
function textOf(value: Literal | undefined): string {
  if (typeof value !== "string") throw new Unknown();
  return value;
}

/** The value as a number or `null`. */
function numberOf(value: Literal | undefined): Value {
  if (value !== null && typeof value !== "number") throw new Unknown();
  return value;
}

/** The value as a color. */
function inkOf(value: Literal): Ink {
  if (value === null || typeof value !== "object" || Array.isArray(value)) throw new Unknown();
  const role = /^theme\.(\w+)$/.exec(value.markup)?.[1];
  if (role && (ROLES as string[]).includes(role)) return role as Role;
  const hex = /^rgb\("(#[0-9a-f]{6})"\)$/i.exec(value.markup)?.[1];
  return (hex ? colorOf(hex) : null) ?? value;
}

/** The rows of the points of the series: the pairs of each side by side. */
function rowsOfPoints(series: Literal[][]): Row[] {
  const pairs = series.map((points) => points.map((point) => listOf(point).map(numberOf)));
  if (pairs.some((points) => points.some((point) => point.length !== 2))) throw new Unknown();
  const count = Math.max(0, ...pairs.map((points) => points.length));
  return Array.from({ length: count }, (_, at) => ({ name: "", values: pairs.flatMap((points) => points[at] ?? [null, null]) }));
}

/** The chart of three lists. */
function chartOf(names: Literal[], inks: Literal[], data: Literal[], around: Chart["around"]): Chart {
  const texts = names.map(textOf);
  const colors = inks.map(inkOf);
  const drawing = around[3];
  if (data.every((value) => typeof value === "number")) {
    if (data.length !== texts.length) throw new Unknown();
    const rows = texts.map((name, at) => ({ name, values: [data[at] as number] }));
    return { shape: "slices", series: [], colors, rows, filled: true, around };
  }
  const lists = data.map(listOf);
  const filled = /\bradarchart\(/.test(drawing);
  if (lists.every((list) => typeof list[0] === "string")) {
    const rows = lists.map((list) => ({ name: textOf(list[0]), values: list.slice(1).map(numberOf) }));
    if (rows.some((row) => row.values.length !== texts.length)) throw new Unknown();
    return { shape: "categories", series: texts, colors, rows, filled, around };
  }
  if (lists.length !== texts.length) throw new Unknown();
  return { shape: "points", series: texts, colors, rows: rowsOfPoints(lists), filled, around };
}

/** The chart a Typst source draws; `null` when it is not one whose numbers can be edited in a table. */
export function readChart(source: string): Chart | null {
  const around: string[] = [];
  const lists: Literal[][] = [];
  let at = 0;
  try {
    for (const name of ["names", "colors", "data"]) {
      const start = new RegExp(`^#let ${name} = (?=\\()`, "m").exec(source.slice(at));
      if (!start) return null;
      const reader = new Reader(source, at + start.index + start[0].length);
      around.push(source.slice(at, reader.at));
      lists.push(listOf(reader.value()));
      at = reader.at;
    }
    around.push(source.slice(at));
    return chartOf(lists[0]!, lists[1]!, lists[2]!, around as Chart["around"]);
  } catch (error) {
    if (error instanceof Unknown) return null;
    throw error;
  }
}

/** A string of Typst. */
const string = (text: string) => `"${text.replace(/[\n\r\t]+/g, " ").replace(/["\\]/g, "\\$&")}"`;

/** A value of Typst. */
const value = (number: Value) => (number === null ? "none" : String(number));

/** A color of Typst. */
function ink(color: Ink): string {
  if (typeof color === "string") return `theme.${color}`;
  return "markup" in color ? color.markup : `rgb("${hexOf(color)}")`;
}

/** A list on one line, a comma after each: a list of one is a list only with it. */
const line = (values: string[]) => `(${values.map((one) => `${one}, `).join("").trimEnd()})`;

/** A list with a line for each value. */
const lines = (values: string[]) => `(\n${values.map((one) => `  ${one},\n`).join("")})`;

/** The points of a series as the source has them: those with both their numbers. */
function pointsOf(chart: Chart, series: number): string {
  const pairs = chart.rows.map((row) => row.values.slice(2 * series, 2 * series + 2));
  return line(pairs.filter((pair) => !pair.includes(null)).map((pair) => `(${pair.map(value).join(", ")})`));
}

/** The numbers of a chart, in the form its drawing reads. */
function dataOf(chart: Chart): string {
  switch (chart.shape) {
    case "slices":
      return line(chart.rows.map((row) => value(row.values[0] ?? 0)));
    case "points":
      return lines(chart.series.map((_, series) => pointsOf(chart, series)));
    case "categories":
      return lines(chart.rows.map((row) => `(${[string(row.name), ...row.values.map(value)].join(", ")})`));
  }
}

/** The Typst source of a chart. */
export function writeChart(chart: Chart): string {
  const names = chart.shape === "slices" ? chart.rows.map((row) => row.name) : chart.series;
  const [head, colors, data, drawing] = chart.around;
  return [head, line(names.map(string)), colors, line(chart.colors.map(ink)), data, dataOf(chart), drawing].join("");
}
