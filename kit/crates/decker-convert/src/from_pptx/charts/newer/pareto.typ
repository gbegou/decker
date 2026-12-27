// The sum of each name, the highest first.
#let bars = {
  let sums = (:)
  for (name, value) in data { sums.insert(name, sums.at(name, default: 0) + value) }
  sums.pairs().sorted(key: pair => -pair.last())
}
