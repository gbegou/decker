// What stands under each bar, and where the bar ends.
#let bars = {
  let sum = 0
  for (name, value, total) in data {
    let from = if total { 0 } else { sum }
    sum = if total { value } else { sum + value }
    ((from, sum),)
  }
}
#align(center, plotted(
  data.map(row => row.first()),
  calc.min(0, ..bars.flatten()),
  calc.max(0, ..bars.flatten()) * if marked { 1.06 } else { 1 },
  (up, one) => for (i, (from, to)) in bars.enumerate() {
    let (_, value, total) = data.at(i)
    let color = if total { colors.at(2) } else if value < 0 { colors.at(1) } else { colors.at(0) }
    let (above, below) = (up(calc.max(from, to)), up(calc.min(from, to)))
    place(dx: (i + 0.17) * one, dy: above, rect(width: 0.66 * one, height: below - above, fill: color))
    // A thread to the next bar.
    if i + 1 < bars.len() { place(dx: (i + 0.83) * one, dy: up(to), line(length: 0.34 * one, stroke: 0.4pt + gray)) }
    if marked { place(dx: i * one, dy: above - 2pt, box(width: one, height: 0pt, align(center + bottom, written(value, ..format)))) }
  },
))
