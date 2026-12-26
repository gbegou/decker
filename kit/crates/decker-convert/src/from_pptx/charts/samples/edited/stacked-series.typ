// A chart, read from an Office file. Its numbers are below: change them, and the drawing follows.
#import "@preview/cetz:0.5.2": canvas, draw
#import "@preview/cetz-plot:0.1.4": plot
#set text(size: 10pt)
#set par(justify: false, spacing: 0.8em, leading: 0.45em)
#let names = ("Run A", "", "Run B",)
#let colors = (rgb("#4472c4"), rgb("#0072b2"), rgb("#ed7d31"),)
// A row for each category: its name, then its value in each series (none: no value).
#let data = (
  ("2 cm", 0.44, none, 0.5),
  ("10 cm", 0.99, none, none),
  ("a\\b", 1, none, 3),
)
// The points of the series in column `k`, on top of those from column `from`; `of` columns are the whole.
#let stacked(from, k, of: none) = data.enumerate().map(((i, row)) => {
  let sum(to) = row.slice(from, to + 1).filter(v => v != none).sum(default: 0)
  (i, if of == none { sum(k) } else { 100 * sum(k) / calc.max(sum(of), 1e-9) })
})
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
  calc.clamp(calc.ceil(longest * 0.18cm * data.len() / 10.35cm), 1, data.len())
}
#align(center)[
  #text(size: 1.2em, weight: "bold", top-edge: "ascender", "Speeds")

  #canvas({
    draw.set-style(axes: (stroke: 0.5pt + gray, grid: (stroke: 0.4pt + silver)))
    plot.plot(
      size: (10.35, 4.83),
      axis-style: "scientific-auto",
      legend: none, fill-below: false,
      plot-style: i => (stroke: none, fill: colors.at(calc.rem(i, colors.len()))),
      x-label: "Depth",
      x-min: -0.6, x-max: data.len() - 0.4, x-tick-step: none,
      x-ticks: data.enumerate().filter(((i, row)) => calc.rem(i, every) == 0).map(((i, row)) => (i, box(width: 0.95 * 10.35cm * every / data.len(), align(center, row.first())))),
      y-label: "Speed \"up\"",
      y-tick-step: step((0, 100), 6),
      y-min: 0,
      y-max: 100,
      y-format: v => [#calc.round(v, digits: 1)%],
      y-grid: true,
      {
        plot.add(stacked(1, 3, of: 3), axes: ("x", "y"), style: (stroke: 1.5pt + colors.at(2), fill: colors.at(2)), fill: true)
        plot.add(stacked(1, 2, of: 3), axes: ("x", "y"), style: (stroke: 1.5pt + colors.at(1), fill: colors.at(1)), fill: true)
        plot.add(stacked(1, 1, of: 3), axes: ("x", "y"), style: (stroke: 1.5pt + colors.at(0), fill: colors.at(0)), fill: true)
      },
    )
  })

  #for (name, color) in names.zip(colors) [#box(width: 0.7em, height: 0.7em, fill: color)~#name#h(1.2em, weak: true)]
]
