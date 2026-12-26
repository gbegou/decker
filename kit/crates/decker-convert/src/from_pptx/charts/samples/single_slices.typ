// A chart, read from an Office file. Its numbers are below: change them, and the drawing follows.
#import "@preview/cetz:0.5.2": canvas, draw
#import "@preview/cetz-plot:0.1.4": chart
#set text(size: 10pt)
#set par(justify: false, spacing: 0.8em, leading: 0.45em)
#let names = ("2 cm", "10 cm", "a\\b",)
#let colors = (rgb("#4472c4"), rgb("#ed7d31"), rgb("#a5a5a5"),)
// The size of each slice, in the order of the names.
#let data = (1234.5, 2, 3000,)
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
// Whether the row `i` of the table, from 0, is one of `only` (`auto`: all of them) and none of `but`.
#let picked(i, only: auto, but: ()) = i not in but and (only == auto or i in only)
// What is written on the slice `i`, from 0.
#let words-on(value, i) = {
  if picked(i, but: (1, 2,)) { written(value, digits: (2, 2), thousands: true, before: "€") }
  if picked(i, only: (2,)) { "The \"top\"" }
}
#align(center)[
  #text(size: 1.2em, weight: "bold", top-edge: "ascender", "Speeds")

  #if data.sum(default: 0) > 0 { canvas(chart.piechart(
    data.enumerate().map(((i, value)) => (value, i)),
    value-key: 0, label-key: 1,
    radius: 2.63,
    inner-radius: 0,
    slice-style: colors,
    stroke: 0.7pt + white,
    inner-label: (content: words-on, radius: 120%),
    outer-label: (content: none),
    legend: (label: none),
  )) }

  #for (name, color) in names.zip(colors) [#box(width: 0.7em, height: 0.7em, fill: color)~#name#h(1.2em, weak: true)]
]
