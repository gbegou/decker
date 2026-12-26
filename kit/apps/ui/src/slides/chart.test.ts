// Tests of the table of a chart: what is read from the sources an import writes
// (`decker-convert/src/from_pptx/charts/samples`), and what is written back. The sources changed
// here are kept in `samples/edited`, where a test of the Rust side has Typst draw each.
// After a change meant: DECKER_GOLDEN=write npx vitest run src/slides/chart.test.ts, and read the difference.

import { describe, expect, it } from "vitest";
import {
  columns, nextInk, takesSeries, withInk, withoutRow, withoutSeries, withRow, withRowName, withSeries, withSeriesName, withValue,
} from "./chart";
import { cellsOf, isTable, numberIn, pasted } from "./chartPaste";
import { type Chart, type Ink, readChart, writeChart } from "./chartSource";
import { colorsOf } from "./colors";
import { starter } from "./starters";

const SAMPLES = "../../../../crates/decker-convert/src/from_pptx/charts/samples";
const FILES: Record<string, string> = import.meta.glob("../../../../crates/decker-convert/src/from_pptx/charts/samples/**/*.typ", {
  query: "?raw",
  import: "default",
  eager: true,
});
/** Whether the sources kept are written again, and what writes a file: these tests alone need a file of the computer. */
const { process } = globalThis as { process?: { env: Record<string, string | undefined> } };
const writing = process?.env["DECKER_GOLDEN"] === "write";
const { writeFileSync } = await import(/* @vite-ignore */ ["node", "fs"].join(":"));
const NAMES = ["columns", "labels", "second_axis", "stacked", "points", "pie", "radar", "single", "single_slices"];

const source = (name: string) => FILES[`${SAMPLES}/${name}.typ`] ?? "";
const ink = (used: Ink[]): Ink => nextInk(used, null);

/** The chart of a sample. */
function sample(name: string): Chart {
  const chart = readChart(source(name));
  if (!chart) throw new Error(`${name} is not read`);
  return chart;
}

/** Checks the source of a chart changed against the one kept. */
function kept(name: string, chart: Chart): string {
  const text = writeChart(chart);
  if (writing) writeFileSync(new URL(`${SAMPLES}/edited/${name}.typ`, import.meta.url), text);
  else expect(text).toBe(source(`edited/${name}`));
  // What is written is read again the same, but for a last row that no series has a point in.
  const last = chart.rows.findLastIndex((row) => row.values.some((value) => value !== null));
  expect(readChart(text)?.rows).toEqual(chart.shape === "points" ? chart.rows.slice(0, last + 1) : chart.rows);
  return text;
}

describe("the source of a chart", () => {
  it("is read, and written back letter for letter", () => {
    for (const name of NAMES) expect(writeChart(sample(name))).toBe(source(name));
    expect(sample("columns").rows[1]).toEqual({ name: "10 cm", values: [0.99, null] });
    expect(sample("points").rows[2]).toEqual({ name: "", values: [2, 1, null, null] });
    expect(sample("pie")).toMatchObject({ shape: "slices", series: [], filled: true });
    expect(sample("radar").filled).toBe(true);
    const own = readChart(starter("chart"));
    expect(own?.colors).toEqual(["accent", "quiet"]);
    expect(own && writeChart(own)).toBe(starter("chart"));
  });

  it("is left alone when it is another Typst, or has more than values in its lists", () => {
    for (const other of ["", "#circle()", starter("plot"), starter("figure")]) expect(readChart(other)).toBeNull();
    const columns = source("columns");
    expect(readChart(columns.replace("0.99", "1/3"))).toBeNull();
    expect(readChart(columns.replace("0.99,", "0.99, // checked\n"))).toBeNull();
    expect(readChart(columns.replace(", none)", ")"))).toBeNull();
  });

  it("keeps a color written some other way", () => {
    const chart = readChart(source("columns").replace(/#let colors = \(rgb\("[^"]*"\)/, "#let colors = (blue.lighten(20%)"))!;
    expect(chart.colors[0]).toEqual({ markup: "blue.lighten(20%)" });
    expect(writeChart(chart)).toContain("#let colors = (blue.lighten(20%), rgb(");
  });
});

describe("the changes of a chart", () => {
  it("are of a value, a name and a color", () => {
    let chart = withValue(sample("columns"), 0, 1, -2.5);
    chart = withInk(withSeriesName(withRowName(chart, 1, 'the "10\\'), 0, "Run C"), 0, "accent");
    const text = kept("columns-values", chart);
    expect(text).toContain('#let names = ("Run C", "Run B",)\n#let colors = (theme.accent, rgb(');
    expect(text).toContain('  ("the \\"10\\\\", 0.99, none),');
  });

  it("are of rows", () => {
    const chart = withRowName(withRow(sample("columns"), 2, ink), 3, "New");
    expect(kept("columns-row", chart)).toContain('  ("New", none, none),\n)');
    expect(withoutRow(chart, 0).rows.map((row) => row.name)).toEqual(["10 cm", "a\\b", "New"]);
    // A slice has a color.
    const pie = withValue(withRow(sample("pie"), 0, ink), 1, 0, 4);
    expect(pie.colors).toHaveLength(4);
    kept("pie-row", pie);
    // A radar is not drawn with fewer than three branches.
    expect(withoutRow(sample("radar"), 0).rows).toHaveLength(3);
    kept("points-row", withValue(withRow(sample("points"), 2, ink), 3, 0, 4));
  });

  it("are of series, in the drawing too", () => {
    expect(kept("columns-series", withSeries(sample("columns"), 0, ink))).toContain("bars(1, 3)");
    // The columns of the first axis get one more, and the line of the second is still the last.
    const second = kept("second_axis-series", withSeries(sample("second_axis"), 1, ink));
    expect(second).toMatch(/bars\(1, 3\).*[^]*plot\.add\(points\(4\).*colors\.at\(3\)/);
    expect(second).toContain("..values(4, 4)");
    // A line more is a call more.
    const lines = kept("second_axis-line", withSeries(sample("second_axis"), 2, ink));
    expect(lines).toMatch(/points\(3\).*colors\.at\(2\)[^]*points\(4\).*colors\.at\(3\)/);
    // What is on top of a stack is drawn first, and the shares are of all.
    const stacked = kept("stacked-series", withSeries(sample("stacked"), 0, ink));
    expect(stacked.match(/stacked\(\d+, \d+, of: \d+\)/g)).toEqual(["stacked(1, 3, of: 3)", "stacked(1, 2, of: 3)", "stacked(1, 1, of: 3)"]);
    expect(kept("points-series", withSeries(sample("points"), 1, ink))).toContain("data.at(2)");
    kept("radar-series", withSeries(sample("radar"), 1, ink));
    // The values written on a series are written on the one made from it.
    const labels = kept("labels-series", withSeries(sample("labels"), 0, ink));
    expect(labels.match(/\bplaces\(\d+, \d+, \d+/g)).toEqual(["places(1, 1, 3", "places(1, 2, 3", "places(1, 3, 3"]);
    expect(takesSeries(sample("pie"))).toBe(false);
  });

  it("keep the values written on single points with their rows", () => {
    const more = kept("single-row", withRow(sample("single"), 0, ink));
    expect(more).toContain("but: (2, 3,)");
    expect(more).toContain("only: (3,)");
    const less = kept("single-less", withoutRow(sample("single"), 2));
    expect(less).toContain("but: (1,)");
    expect(less).toContain("only: ()");
    expect(kept("single_slices-less", withoutRow(sample("single_slices"), 0))).toContain("only: (1,)");
    expect(writeChart(withoutRow(withRow(sample("single"), 0, ink), 1))).toBe(source("single"));
  });

  it("take a series out of the drawing", () => {
    expect(kept("columns-less", withoutSeries(sample("columns"), 0))).toContain("bars(1, 1)");
    const labels = kept("labels-less", withoutSeries(sample("labels"), 0));
    expect(labels.match(/\bplaces\(\d+, \d+, \d+/g)).toEqual(["places(1, 1, 1"]);
    // Nothing is read on the second axis any more.
    const second = kept("second_axis-less", withoutSeries(sample("second_axis"), 2));
    expect(second).not.toContain("plot.add(points");
    expect(second).not.toMatch(/\b(?:values|bars)\(3/);
    kept("second_axis-bars", withoutSeries(withoutSeries(sample("second_axis"), 0), 0));
    kept("stacked-less", withoutSeries(sample("stacked"), 0));
    kept("points-less", withoutSeries(sample("points"), 0));
    kept("radar-less", withoutSeries(sample("radar"), 0));
    const one = withoutSeries(sample("columns"), 0);
    expect(withoutSeries(one, 0)).toBe(one);
  });

  it("give back what there was when a series added is taken out", () => {
    for (const name of ["columns", "labels", "second_axis", "stacked", "points", "radar"]) {
      const chart = sample(name);
      chart.series.forEach((_, at) => expect(writeChart(withoutSeries(withSeries(chart, at, ink), at + 1))).toBe(source(name)));
    }
  });

  it("leave no point with one number, and no value of a pie empty", () => {
    const points = sample("points");
    expect(withValue(points, 2, 2, 7).rows[2]!.values).toEqual([2, 1, 7, 0]);
    expect(withValue(points, 0, 1, null).rows[0]!.values.slice(0, 2)).toEqual([null, null]);
    expect(withValue(sample("pie"), 0, 0, null).rows[0]!.values).toEqual([0]);
  });

  it("may take every value out", () => {
    for (const name of ["labels", "second_axis", "stacked", "points", "pie", "radar"]) {
      let chart = sample(name);
      for (let row = 0; row < chart.rows.length; row += 1)
        for (let column = 0; column < columns(chart); column += 1) chart = withValue(chart, row, column, null);
      const text = writeChart(chart);
      expect(readChart(text)).not.toBeNull();
      if (name !== "points") kept(`${name}-empty`, chart);
      else if (writing) writeFileSync(new URL(`${SAMPLES}/edited/${name}-empty.typ`, import.meta.url), text);
      else expect(text).toBe(source(`edited/${name}-empty`));
    }
  });

  it("give a new series a color of the theme that no other has", () => {
    const theme = colorsOf(null);
    expect(nextInk([], theme)).toBe("color1");
    // Without a palette every color of it is the accent.
    expect(nextInk(["accent"], theme)).toBe("quiet");
    expect(nextInk(["accent", "quiet"], theme)).toEqual({ red: 0, green: 0x72, blue: 0xb2 });
    expect(nextInk([], null)).toEqual({ red: 0, green: 0x72, blue: 0xb2 });
  });
});

describe("cells copied from a spreadsheet", () => {
  it("are read by tabs and lines", () => {
    expect(cellsOf("a\tb\r\n1\t\r\n")).toEqual([["a", "b"], ["1", ""]]);
    expect(cellsOf('"two\nlines"\t"a ""b"""\n1\t2')).toEqual([["two lines", 'a "b"'], ["1", "2"]]);
    expect(cellsOf("1\n\n2")).toEqual([["1"], [""], ["2"]]);
    expect(isTable("1.5\n")).toBe(false);
    expect(isTable("1.5\t2")).toBe(true);
  });

  it("have numbers in several writings", () => {
    const read = (cell: string, comma = false) => numberIn(cell, { comma });
    expect(["12", " 1,234.5 ", "1.234,5", "−3", "(4)", "$1,200", "1 234,5", "2e-3", "12 %", ""].map((cell) => read(cell))).toEqual([
      12, 1234.5, 1234.5, -3, -4, 1200, 1234.5, 0.002, 12, null,
    ]);
    expect([read("1,5"), read("0,125"), read("1,234"), read("1,234", true), read("1.234", true)]).toEqual([1.5, 0.125, 1234, 1.234, 1234]);
    expect([read("n/a"), read("12 cm"), read("2010-05")]).toEqual([undefined, undefined, undefined]);
    expect(numberIn("12 %", { shares: true })).toBe(0.12);
  });

  it("go in from a cell on, and the table grows", () => {
    const done = pasted(sample("columns"), { row: 2, column: 1 }, cellsOf("5\t6\n7\tno"), ink);
    expect(done.skipped).toBe(1);
    expect(done.chart.rows.map((row) => row.values)).toEqual([[0.44, 0.5, null], [0.99, null, null], [1, 5, 6], [null, 7, null]]);
    expect(columns(done.chart)).toBe(3);
    kept("columns-pasted", done.chart);
    // On the names of the series: one row up.
    const named = pasted(sample("columns"), { row: -1, column: 0 }, cellsOf("X\tY\n1\t2"), ink).chart;
    expect([named.series, named.rows[0]!.values]).toEqual([["X", "Y"], [1, 2]]);
  });

  it("with their names above take the place of all", () => {
    const table = cellsOf("\tLow\tMid\tHigh\n2010\t1,5\t2,25\t1,234\n2011\t4\t5\t6");
    const done = pasted(sample("columns"), { row: 0, column: 0 }, table, ink);
    expect(done.skipped).toBe(0);
    expect(done.chart.series).toEqual(["Low", "Mid", "High"]);
    expect(done.chart.rows).toEqual([{ name: "2010", values: [1.5, 2.25, 1.234] }, { name: "2011", values: [4, 5, 6] }]);
    kept("columns-replaced", done.chart);
    // Points: the first column is across, for each series.
    const points = pasted(sample("points"), { row: 0, column: 0 }, cellsOf("t\tA\tB\n0\t1\t2\n1\t\t4"), ink).chart;
    expect(points.series).toEqual(["A", "B"]);
    expect(points.rows.map((row) => row.values)).toEqual([[0, 1, 0, 2], [null, null, 1, 4]]);
    const pie = pasted(sample("pie"), { row: 0, column: -1 }, cellsOf("Part\tShare\nSea\t70\nLand\t-30"), ink);
    expect(pie.chart.rows).toEqual([{ name: "Sea", values: [70] }, { name: "Land", values: [0] }]);
    expect([pie.skipped, pie.chart.colors.length]).toEqual([1, 2]);
    kept("pie-replaced", pie.chart);
  });
});
