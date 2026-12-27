#let rings = calc.max(1, ..data.map(row => row.len() - 1))
// A part of a ring, from an angle to another, with a word along its middle.
#let part(near, far, from, to, color, words) = {
  let at(radius, angle) = (radius * calc.sin(angle), -radius * calc.cos(angle))
  let count = calc.max(2, calc.ceil((to - from) / 4deg))
  let angles = range(count + 1).map(i => from + (to - from) * i / count)
  place(polygon(fill: color, stroke: 0.7pt + white, ..angles.map(at.with(far)), ..angles.rev().map(at.with(near))))
  let middle = (from + to) / 2
  let (x, y) = at((near + far) / 2, middle)
  let words = text(fill: white, size: 0.9em, words)
  context {
    let (width: long, height: high) = measure(words)
    let along = (near + far) / 2 * calc.min(1.4, (to - from) / 1rad)
    // Across the ring, else along it; a word that has no room is left out.
    let turned = if high < along and long < far - near { if middle < 180deg { middle - 90deg } else { middle + 90deg } } else if (
      long < along and high < far - near
    ) { if 90deg < middle and middle < 270deg { middle + 180deg } else { middle } }
    if turned != none { place(dx: x - long / 2, dy: y - high / 2, box(width: long, height: high, rotate(turned, words))) }
  }
}
#let parts(rows, depth, from, to, radius, color) = {
  let found = branches(rows, depth).sorted(key: branch => -branch.last())
  let all = found.map(branch => branch.last()).sum(default: 0)
  let whole = to - from
  let hole = radius / (rings + 1)
  for (word, rows, size) in found {
    let end = from + whole * size / all
    let color = if color == none { colors.at(calc.rem(names.position(name => name == word), colors.len())) } else { color }
    let words = if marked { word + " " + written(size, ..format) } else { word }
    part(hole * (depth + 1), hole * (depth + 2), from, end, color, words)
    parts(rows, depth + 1, from, end, radius, color)
    from = end
  }
}
#layout(((width: all)) => {
  let wide = calc.min(width, all)
  let radius = calc.min(wide, height) / 2
  // As wide as its room, so that it stays in the middle of it.
  box(width: wide, height: 2 * radius, place(dx: wide / 2, dy: radius, parts(data, 0, 0deg, 360deg, radius, none)))
})
