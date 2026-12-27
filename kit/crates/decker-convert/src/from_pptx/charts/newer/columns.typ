#let all = bars.map(bar => bar.last()).sum(default: 0)
#align(center, plotted(
  bars.map(bar => bar.first()),
  calc.min(0, ..bars.map(bar => bar.last())),
  calc.max(0, ..bars.map(bar => bar.last())) * if marked { 1.06 } else { 1 },
  (up, one) => {
    for (i, (name, value)) in bars.enumerate() {
      let (above, below) = (up(calc.max(0, value)), up(calc.min(0, value)))
      place(dx: (i + 0.02) * one, dy: above, rect(width: 0.96 * one, height: below - above, fill: colors.first()))
      if marked { place(dx: i * one, dy: above - 2pt, box(width: one, height: 0pt, align(center + bottom, written(value, ..format)))) }
    }
    // The share of all reached by each bar with those before it: the top of the plot is all of them.
    if summed and all > 0 {
      let reached(i) = bars.slice(0, i + 1).map(bar => bar.last()).sum() / all
      let points = range(bars.len()).map(i => ((i + 0.5) * one, 100% * (1 - reached(i))))
      place(curve(stroke: 1.5pt + colors.at(1), curve.move(points.first()), ..points.slice(1).map(point => curve.line(point))))
    }
  },
))
