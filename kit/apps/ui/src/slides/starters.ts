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
export type Starter = "figure" | "plot" | "code";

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
    case "plot":
      return [
        `#import "${CETZ}"`,
        `#import "${CETZ_PLOT}": plot`,
        "#set text(size: 14pt)",
        "#context cetz.canvas({",
        "  let ink = text.fill // the text color of the slide",
        "  cetz.draw.set-style(axes: (stroke: ink, tick: (stroke: ink)))",
        "  plot.plot(size: (14, 8), x-label: $t$, y-label: $y$, x-tick-step: 1, y-tick-step: 0.5, {",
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
export const VARIABLES = ["slide", "slides", "section", "subsection", "title", "presentation", "date"] as const;

/** A variable as it is written in a text: `{{slide}}`. */
export function written(variable: string): string {
  return `{{${variable}}}`;
}

/** A text box of one line, as the content of a new element: a variable put on a layout. */
export function lineBox(words: string): ElementKind {
  const paragraph: SlideParagraph = { text: textOf(words), align: "Left", bullet: null, size: null, font: null };
  const body = { paragraphs: [paragraph], align: "Top" as const, shrink: false };
  return { type: "Text", value: { placeholder: null, body, fill: null, stroke: null } };
}
