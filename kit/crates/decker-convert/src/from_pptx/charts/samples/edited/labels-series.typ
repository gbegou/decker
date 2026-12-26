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
// All the values of the columns `from` to `to`.
#let values(from, to) = data.map(row => row.slice(from, to + 1).filter(v => v != none)).flatten()
// The values of the columns `from` to `to` of the table, for bars.
#let bars(from, to) = data.enumerate().map(((i, row)) => (i, ..row.slice(from, to + 1).map(v => if v == none { 0 } else { v })))
// Writes values on the plot: each place is (across, up, value), `side` where the words are from there; `turns`: the
// other way for a value under 0.
#let write-values(places, side, digits: 4, percent: false, turns: false) = for (x, y, value) in places {
  let shown = calc.round(if percent { value * 100 } else { value }, digits: digits)
  let side = if turns and value < 0 { side.inv() } else { side }
  let beside = (
    top: bottom + center, bottom: top + center, right: left + horizon, left: right + horizon, center: center + horizon,
  )
  let words = pad(2.5pt, text(size: 0.9em)[#shown#if percent [%]])
  draw.content((x, y), box(width: 0pt, height: 0pt, place(beside.at(repr(side)), words)))
}
// The end of an axis with `values`, with room over the highest for the words written there.
#let headroom(values) = {
  if values.len() == 0 { return auto }
  calc.max(..values) + 0.12 * (calc.max(0, ..values) - calc.min(0, ..values))
}
// Where the values of the column `k` are written, with those of the columns `from` to `to`, side by side (`how` is
// "apart") or on one another ("stacked", or "shares" of a hundred): at the end of each, or `at` a share of it.
#let places(from, k, to, how, at: 1, bars: false, across: false) = {
  data.enumerate().filter(((i, row)) => row.at(k) != none).map(((i, row)) => {
    let sum(from, to) = row.slice(from, to).filter(v => v != none).sum(default: 0)
    let up = at * row.at(k) + if how == "apart" { 0 } else { sum(from, k) }
    let up = if how == "shares" { 100 * up / calc.max(sum(from, to + 1), 1e-9) } else { up }
    let along = i + if bars and how == "apart" { (k - (from + to) / 2) * 0.7 / (to - from + 1) } else { 0 }
    if across { (up, along, row.at(k)) } else { (along, up, row.at(k)) }
  })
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
      y-tick-step: step((0, ..values(1, 3),), 6),
      y-min: 0,
      y-grid: true,
      y-max: headroom((0, ..values(1, 3),)),
      {
        plot.add-bar(bars(1, 3), mode: "clustered", bar-width: 0.7, axes: ("x", "y"))
        plot.annotate(axes: ("x", "y"), resize: false, write-values(places(1, 1, 3, "apart", bars: true), top, turns: true))
        plot.annotate(axes: ("x", "y"), resize: false, write-values(places(1, 2, 3, "apart", bars: true), top, turns: true))
        plot.annotate(axes: ("x", "y"), resize: false, write-values(places(1, 3, 3, "apart", bars: true), top, turns: true))
      },
    )
  })

  #for (name, color) in names.zip(colors) [#box(width: 0.7em, height: 0.7em, fill: color)~#name#h(1.2em, weak: true)]
]
