// The Typst a new Typst element starts with: a drawing, a plot, a listing of code. Each
// is a short working example the person changes; CeTZ and cetz-plot are bundled with
// decker (kit/crates/decker-typeset/src/packages.rs), so they typeset without a network.

import { textOf } from "../document/plain";
import type { ElementKind } from "../wire/ElementKind";
import type { SlideParagraph } from "../wire/SlideParagraph";

/** The versions of the bundled packages the starters import. */
export const CETZ = "@preview/cetz:0.5.2";
export const CETZ_PLOT = "@preview/cetz-plot:0.1.4";

/** What a Typst element is started for. */
export type Starter = "figure" | "chart" | "plot" | "code";

/**
 * A column chart, in the form of those read from Office files (`decker-convert/src/from_pptx/charts/write.rs`):
 * its numbers can be edited in the table of the panel. Its colors are the theme's, and it is as large as its box.
 */
const CHART = `// A chart. Its numbers are below: change them, and the drawing follows.
#import "${CETZ}": canvas, draw
#import "${CETZ_PLOT}": plot
#set text(size: 14pt)
#set par(justify: false, spacing: 0.8em, leading: 0.45em)
#let names = ("Series 1", "Series 2",)
#let colors = (theme.accent, theme.quiet,)
// A row for each category: its name, then its value in each series (none: no value).
#let data = (
  ("A", 4, 2),
  ("B", 6, 3),
  ("C", 5, 7),
)
// The values of the columns \`from\` to \`to\` of the table, for bars.
#let bars(from, to) = data.enumerate().map(((i, row)) => (i, ..row.slice(from, to + 1).map(v => if v == none { 0 } else { v })))
// The axis of \`values\`: from 0, or below the lowest, to a mark past the highest, and the distance between its marks:
// 1, 2 or 5 times a power of ten, \`marks\` of them or so.
#let axis(values, marks) = {
  let (low, high) = (calc.min(0, ..values), calc.max(0, ..values))
  if low == high { return (low: 0, high: 1, step: 0.2) }
  let least = (high - low) / marks
  let power = calc.pow(10.0, calc.floor(calc.log(least)))
  let step = (1, 2, 5, 10).map(times => times * power).find(step => step >= least * 0.999)
  let room = (high - low) / 20
  if low < 0 { low -= room }
  if high > 0 { high += room }
  (low: calc.floor(low / step) * step, high: calc.ceil(high / step) * step, step: step)
}
#let ends = axis(data.map(row => row.slice(1)).flatten().filter(v => v != none), 6)
// The size of the plot in centimeters: the box, less the room of the numbers, the names and the legend.
#let plot-size = (frame.width - 56pt, frame.height - 52pt).map(side => calc.max(side / 1cm, 3))
#align(center)[
  #canvas({
    draw.set-style(axes: (stroke: 0.5pt + gray, grid: (stroke: 0.4pt + silver)))
    plot.plot(
      size: (..plot-size,),
      axis-style: "scientific-auto",
      legend: none, fill-below: false,
      plot-style: i => (stroke: none, fill: colors.at(calc.rem(i, colors.len()))),
      x-label: none,
      x-min: -0.6, x-max: data.len() - 0.4, x-tick-step: none,
      x-ticks: data.enumerate().map(((i, row)) => (i, box(width: plot-size.first() * 0.95cm / data.len(), align(center, row.first())))),
      y-label: none,
      y-min: ends.low, y-max: ends.high, y-tick-step: ends.step,
      y-grid: true,
      {
        plot.add-bar(bars(1, 2), mode: "clustered", bar-width: 0.7, axes: ("x", "y"))
      },
    )
  })

  #for (name, color) in names.zip(colors) [#box(width: 0.7em, height: 0.7em, fill: color)~#name#h(1.2em, weak: true)]
]
`;

/** The markup a new Typst element of a purpose starts with. */
export function starter(what: Starter): string {
  switch (what) {
    case "figure":
      return [
        `#import "${CETZ}"`,
        "#context cetz.canvas({",
        "  import cetz.draw: *",
        "  set-style(stroke: text.fill)",
        "  circle((0, 0), radius: 1, fill: blue.lighten(70%))",
        '  line((-1.6, 0), (1.6, 0), mark: (end: ">"))',
        "  content((0, 1.5), [A drawing])",
        "})",
      ].join("\n");
    case "chart":
      return CHART;
    case "plot":
      return [
        `#import "${CETZ}"`,
        `#import "${CETZ_PLOT}": plot`,
        "#set text(size: 14pt)",
        // The numbers and the letters of the axes are around what `size` says.
        "// As large as its box, less the room of the numbers and the letters of the axes.",
        "#let size = (frame.width - 72pt, frame.height - 42pt).map(side => calc.max(side / 1cm, 2))",
        "#context cetz.canvas({",
        "  let ink = text.fill // the text color of the slide",
        "  cetz.draw.set-style(axes: (stroke: ink, tick: (stroke: ink)))",
        "  plot.plot(size: size, x-label: $t$, y-label: $y$, x-tick-step: 1, y-tick-step: 0.5, {",
        // In the color of the text, told apart by their dashes: seen on a light and on a dark slide.
        "    plot.add(domain: (0, 2 * calc.pi), style: (stroke: 2pt + ink), x => calc.sin(x))",
        '    plot.add(domain: (0, 2 * calc.pi), style: (stroke: (paint: ink, thickness: 2pt, dash: "dashed")), x => calc.cos(x))',
        "  })",
        "})",
      ].join("\n");
    case "code":
      return [
        "#set text(size: 16pt)",
        "```python",
        "def fibonacci(n):",
        "    return n if n < 2 else fibonacci(n - 1) + fibonacci(n - 2)",
        "```",
      ].join("\n");
  }
}

/** The variables of the texts of layouts, in the order the panel lists them (see variables.rs). */
export const VARIABLES = ["slide", "slides", "section", "subsection", "title", "presentation", "date", "credits"] as const;

/** A variable as it is written in a text: `{{slide}}`. */
export function written(variable: string): string {
  return `{{${variable}}}`;
}

/** A text box of one line, as the content of a new element: a variable put on a layout. */
export function lineBox(words: string): ElementKind {
  const paragraph: SlideParagraph = { text: textOf(words), align: null, bullet: null, numbers: null, start: null, mark: null, rtl: null, space_before: null, space_after: null, line_spacing: null, size: null, font: null, click: null };
  const body = { paragraphs: [paragraph], align: null, shrink: false, no_wrap: false, not_bold: false };
  return { type: "Text", value: { placeholder: null, body, fill: null, stroke: null } };
}
