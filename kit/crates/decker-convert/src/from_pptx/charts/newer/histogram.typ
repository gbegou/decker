// The width of a bar, when `size` does not say it: Scott's rule, as in Office.
#let bins = {
  let (low, high) = (calc.min(..data), calc.max(..data))
  let mean = data.sum() / data.len()
  let spread = calc.sqrt(data.map(value => calc.pow(value - mean, 2)).sum() / calc.max(1, data.len() - 1))
  let size = if size != auto { size } else if count != auto { (high - low) / count } else { 3.5 * spread / calc.root(data.len(), 3) }
  let size = if size <= 0 { 1 } else { size }
  let count = calc.clamp(calc.ceil((high - low) / size - 1e-9), 1, 200)
  range(count).map(i => (low + i * size, low + (i + 1) * size))
}
#let bars = bins.enumerate().map(((i, (from, to))) => {
  // Two digits of the width of a bar say its ends.
  let shown(value) = written(calc.round(value, digits: calc.max(0, 1 - calc.floor(calc.log(to - from)))), ..format)
  let words = shown(from) + ", " + shown(to) + "]"
  let slack = 1e-9 * calc.max(1, calc.abs(to))
  (if i == 0 { "[" } else { "(" } + words, data.filter(value => (i == 0 or value > from + slack) and value <= to + slack).len())
})
