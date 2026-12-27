// The value a share of the way through sorted values: `exclusive` counts a place before the first and one after the last.
#let quartile(sorted, share) = {
  let count = sorted.len()
  let place = if exclusive { share * (count + 1) - 1 } else { share * (count - 1) }
  let place = calc.clamp(place, 0, count - 1)
  let low = calc.floor(place)
  let high = calc.min(low + 1, count - 1)
  sorted.at(low) + (place - low) * (sorted.at(high) - sorted.at(low))
}
#let all = data.map(row => row.slice(1)).flatten()
#align(center, plotted(
  data.map(row => row.first()),
  calc.min(..all),
  calc.max(..all),
  (up, one) => for (i, (_, ..series)) in data.enumerate() {
    let wide = 0.8 * one / series.len()
    for (k, values) in series.enumerate().filter(((k, values)) => values.len() > 0) {
      let values = values.sorted()
      let (low, middle, high) = (0.25, 0.5, 0.75).map(share => quartile(values, share))
      let reach = 1.5 * (high - low)
      let near = values.filter(value => value >= low - reach and value <= high + reach)
      let left = (i + 0.1) * one + k * wide
      let along = left + wide / 2
      let edge = 0.8pt + colors.at(k).darken(30%)
      // The lines go to the last values that are not far; those that are, are dots.
      for (from, to) in ((low, calc.min(low, ..near)), (high, calc.max(high, ..near))) {
        place(curve(stroke: edge, curve.move((along, up(from))), curve.line((along, up(to)))))
        place(curve(stroke: edge, curve.move((along - wide / 5, up(to))), curve.line((along + wide / 5, up(to)))))
      }
      place(dx: left + 0.05 * wide, dy: up(high), rect(width: 0.9 * wide, height: up(low) - up(high), fill: colors.at(k), stroke: edge))
      place(curve(stroke: edge, curve.move((left + 0.05 * wide, up(middle))), curve.line((left + 0.95 * wide, up(middle)))))
      for value in values.filter(value => value not in near) {
        place(dx: along - 1.5pt, dy: up(value) - 1.5pt, circle(radius: 1.5pt, fill: colors.at(k), stroke: edge))
      }
      // The mean is a cross.
      if means { place(dx: along, dy: up(values.sum() / values.len()), box(width: 0pt, height: 0pt, place(center + horizon, box(text(size: 0.9em, sym.times))))) }
    }
  },
))
