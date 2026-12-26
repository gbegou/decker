// A chart, read from an Office file. Its numbers are below: change them, and the drawing follows.
#import "@preview/cetz:0.5.2": canvas, draw
#import "@preview/cetz-plot:0.1.4": plot
#set text(size: 10pt)
#set par(justify: false, spacing: 0.8em, leading: 0.45em)
#let names = ("Run A", "Run B", "Share", "",)
#let colors = (rgb("#4472c4"), rgb("#ed7d31"), rgb("#4472c4"), rgb("#0072b2"),)
// A row for each category: its name, then its value in each series (none: no value).
#let data = (
  ("2 cm", 0.44, 0.5, 0.1, none),
  ("10 cm", 0.99, none, 0.2, none),
  ("a\\b", 1, 3, 0.4, none),
)
// The points of the series in column `k` of the table.
#let points(k) = data.enumerate().filter(((i, row)) => row.at(k) != none).map(((i, row)) => (i, row.at(k)))
// All the values of the columns `from` to `to`.
#let values(from, to) = data.map(row => row.slice(from, to + 1).filter(v => v != none)).flatten()
// The values of the columns `from` to `to` of the table, for bars.
#let bars(from, to) = data.enumerate().map(((i, row)) => (i, ..row.slice(from, to + 1).map(v => if v == none { 0 } else { v })))
// A number as it is written: `digits`: the fewest after the point, and the most; `thousands`: with a comma before each
// three digits; `divided` by a thousand, or a million, first; the words `before` and `after` it.
#let written(value, digits: (0, 4), thousands: false, divided: 1, percent: false, before: "", after: "") = {
  let value = float(value) / divided * if percent { 100 } else { 1 }
  let (whole, ..rest) = str(calc.round(calc.abs(value), digits: digits.last())).split(".")
  let rest = rest.at(0, default: "")
  let rest = rest + "0" * calc.max(0, digits.first() - rest.len())
  if thousands { whole = whole.rev().replace(regex("\\d{3}\\B"), three => three.text + ",").rev() }
  let shown = whole + if rest != "" { "." + rest }
  let sign = if value < 0 and shown.contains(regex("[1-9]")) { "\u{2212}" }
  sign + before + shown + if percent { "%" } + after
}
// The distance between the marks of an axis with `values` and room for `marks` marks: 1, 2 or 5
// times a power of ten.
#let step(values, marks) = {
  if values.len() == 0 { return auto }
  let least = (calc.max(..values) - calc.min(..values)) / marks
  if least <= 0 { return auto }
  let power = calc.pow(10.0, calc.floor(calc.log(least)))
  (1, 2, 5, 10).map(times => times * power).find(step => step >= least * 0.999)
}
// One name in so many is written, so that the longest word has its room.
#let every = {
  let longest = calc.max(1, ..data.map(row => row.first().split()).flatten().map(word => word.clusters().len()))
  calc.clamp(calc.ceil(longest * 0.18cm * data.len() / 9.41cm), 1, data.len())
}
#align(center)[
  #text(size: 1.2em, weight: "bold", top-edge: "ascender", "Speeds")

  #canvas({
    draw.set-style(axes: (stroke: 0.5pt + gray, grid: (stroke: 0.4pt + silver)))
    plot.plot(
      size: (9.41, 4.83),
      axis-style: "scientific-auto",
      legend: none, fill-below: false,
      plot-style: i => (stroke: none, fill: colors.at(calc.rem(i, colors.len()))),
      x-label: "Depth",
      x-min: -0.6, x-max: data.len() - 0.4, x-tick-step: none,
      x-ticks: data.enumerate().filter(((i, row)) => calc.rem(i, every) == 0).map(((i, row)) => (i, box(width: 0.95 * 9.41cm * every / data.len(), align(center, row.first())))),
      y-label: "Speed \"up\"",
      y-tick-step: step((0, ..values(1, 2),), 6),
      y-min: 0,
      y-grid: true,
      y2-label: none,
      y2-tick-step: step((0, ..values(3, 4),), 6),
      y2-min: 0,
      y2-format: v => written(v, digits: (0, 2), percent: true),
      y2-grid: false,
      {
        plot.add-bar(bars(1, 2), mode: "clustered", bar-width: 0.7, axes: ("x", "y"))
        if points(3) != () { plot.add(points(3), axes: ("x", "y2"), style: (stroke: 1.5pt + colors.at(2), fill: colors.at(2))) }
        if points(4) != () { plot.add(points(4), axes: ("x", "y2"), style: (stroke: 1.5pt + colors.at(3), fill: colors.at(3))) }
      },
    )
  })

  #for (name, color) in names.zip(colors) [#box(width: 0.7em, height: 0.7em, fill: color)~#name#h(1.2em, weak: true)]
]
