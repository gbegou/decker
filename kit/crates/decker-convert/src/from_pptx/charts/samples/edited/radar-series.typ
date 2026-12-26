// A chart, read from an Office file. Its numbers are below: change them, and the drawing follows.
#import "@preview/cetz:0.5.2": canvas, draw
#import "@preview/cetz-plot:0.1.4": chart
#set text(size: 10pt)
#set par(justify: false, spacing: 0.8em, leading: 0.45em)
#let names = ("Run A", "Run B", "",)
#let colors = (rgb("#4472c4"), rgb("#ed7d31"), rgb("#0072b2"),)
// A row for each branch: its name, then its value in each series.
#let data = (
  ("2 cm", 0.44, 0.5, 0),
  ("10 cm", 0.99, 0, 0),
  ("a\\b", 1, 3, 0),
)
// The value at the end of the branches; auto: the largest.
#let top = auto
#let top = if top == auto { calc.max(1e-9, ..data.map(row => row.slice(1)).flatten()) } else { top }
#align(center)[
  #text(size: 1.2em, weight: "bold", top-edge: "ascender", "Speeds")

  #canvas(chart.radarchart(
    data.map(row => row.first()),
    names.enumerate().map(((k, name)) => data.map(row => calc.min(row.at(k + 1) / top, 1))),
    data-style: colors.map(color => (stroke: 1.5pt + color, fill: none)),
    web-style: (stroke: 0.4pt + silver),
    radius: 2.16,
  ))

  #for (name, color) in names.zip(colors) [#box(width: 0.7em, height: 0.7em, fill: color)~#name#h(1.2em, weak: true)]
]
