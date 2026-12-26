// A chart, read from an Office file. Its numbers are below: change them, and the drawing follows.
#import "@preview/cetz:0.5.2": canvas, draw
#import "@preview/cetz-plot:0.1.4": chart
#set text(size: 10pt)
#set par(justify: false, spacing: 0.8em, leading: 0.45em)
#let names = ("2 cm", "", "10 cm", "a\\b",)
#let colors = (rgb("#4472c4"), rgb("#0072b2"), rgb("#ed7d31"), rgb("#a5a5a5"),)
// The size of each slice, in the order of the names.
#let data = (1, 4, 2, 3,)
#align(center)[
  #text(size: 1.2em, weight: "bold", top-edge: "ascender", "Speeds")

  #if data.sum(default: 0) > 0 { canvas(chart.piechart(
    data.enumerate().map(((i, value)) => (value, i)),
    value-key: 0, label-key: 1,
    radius: 2.63,
    inner-radius: 0,
    slice-style: colors,
    stroke: 0.7pt + white,
    inner-label: (content: none, radius: 120%),
    outer-label: (content: none),
    legend: (label: none),
  )) }

  #for (name, color) in names.zip(colors) [#box(width: 0.7em, height: 0.7em, fill: color)~#name#h(1.2em, weak: true)]
]
