// A chart, read from an Office file. Its numbers are below: change them, and the drawing follows.
#import "@preview/cetz:0.5.2": canvas, draw
#import "@preview/cetz-plot:0.1.4": plot
#set text(size: 10pt)
#set par(justify: false, spacing: 0.8em, leading: 0.45em)
#let names = ("Run A", "Run B", "",)
#let colors = (rgb("#4472c4"), rgb("#ed7d31"), rgb("#0072b2"),)
// The points of each series: across, then up.
#let data = (
  ((0.5, 3), (1.5, -4), (2, 1),),
  ((1, 2), (2, 5),),
  ((1, 0), (2, 0),),
)
// The distance between the marks of an axis with `values` and room for `marks` marks: 1, 2 or 5
// times a power of ten.
#let step(values, marks) = {
  if values.len() == 0 { return auto }
  let least = (calc.max(..values) - calc.min(..values)) / marks
  if least <= 0 { return auto }
  let power = calc.pow(10.0, calc.floor(calc.log(least)))
  (1, 2, 5, 10).map(times => times * power).find(step => step >= least * 0.999)
}
#align(center)[
  #text(size: 1.2em, weight: "bold", top-edge: "ascender", "Speeds")

  #canvas({
    draw.set-style(axes: (stroke: 0.5pt + gray, grid: (stroke: 0.4pt + silver)))
    plot.plot(
      size: (10.9, 5.38),
      axis-style: "scientific-auto",
      legend: none, fill-below: false,
      plot-style: i => (stroke: none, fill: colors.at(calc.rem(i, colors.len()))),
      x-label: none,
      x-tick-step: step((..data.join().map(point => point.at(0)),), 8),
      x-grid: false,
      y-label: none,
      y-tick-step: step((..data.join().map(point => point.at(1)),), 7),
      y-grid: false,
      {
        if data.at(0) != () { plot.add(data.at(0), axes: ("x", "y"), style: (stroke: 1.5pt + colors.at(0), fill: colors.at(0)), mark: "o", mark-size: 0.18, mark-style: (stroke: none, fill: colors.at(0))) }
        if data.at(1) != () { plot.add(data.at(1), axes: ("x", "y"), style: (stroke: 1.5pt + colors.at(1), fill: colors.at(1)), mark: "o", mark-size: 0.18, mark-style: (stroke: none, fill: colors.at(1))) }
        if data.at(2) != () { plot.add(data.at(2), axes: ("x", "y"), style: (stroke: 1.5pt + colors.at(2), fill: colors.at(2)), mark: "o", mark-size: 0.18, mark-style: (stroke: none, fill: colors.at(2))) }
      },
    )
  })

  #for (name, color) in names.zip(colors) [#box(width: 0.7em, height: 0.7em, fill: color)~#name#h(1.2em, weak: true)]
]
