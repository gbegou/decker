// Cuts a rectangle (left, top, width, height) into parts of these sizes, as near to squares as can be.
#let cut(sizes, (left, top, wide, high)) = {
  let rest = sizes.sum(default: 0)
  let done = 0
  while done < sizes.len() {
    let side = calc.min(wide, high)
    let area = wide * high
    // How far from a square the worst part of a row of `count` is.
    let worst(count) = {
      let row = sizes.slice(done, done + count)
      let deep = row.sum() / rest * area / side
      calc.max(..row.map(size => { let long = size / rest * area / deep; calc.max(long / deep, deep / long) }))
    }
    let count = 1
    while done + count < sizes.len() and worst(count + 1) <= worst(count) { count += 1 }
    let row = sizes.slice(done, done + count)
    let deep = row.sum() / rest * area / side
    let along = 0
    for size in row {
      let long = size / row.sum() * side
      if wide >= high { ((left, top + along, deep, long),) } else { ((left + along, top, long, deep),) }
      along += long
    }
    if wide >= high { left += deep; wide -= deep } else { top += deep; high -= deep }
    rest -= row.sum()
    done += count
  }
}
// Draws rows from `depth` in a rectangle; the ends are written.
#let parts(rows, depth, frame, color) = {
  let found = branches(rows, depth).sorted(key: branch => -branch.last())
  for ((word, rows, _), frame) in found.zip(cut(found.map(branch => branch.last()), frame)) {
    let color = if color == none { colors.at(calc.rem(names.position(name => name == word), colors.len())) } else { color }
    if branches(rows, depth + 1).len() > 0 {
      parts(rows, depth + 1, frame, color)
    } else {
      let (left, top, wide, high) = frame.map(side => side * 1pt)
      let words = text(fill: white, if marked { word + " " + written(rows.map(row => row.last()).sum(), ..format) } else { word })
      place(dx: left, dy: top, box(width: wide, height: high, fill: color, stroke: 0.7pt + white, clip: true, inset: 3pt, align(bottom, words)))
    }
    if depth == 0 and headed and branches(rows, 1).len() > 0 {
      let (left, top, wide, high) = frame.map(side => side * 1pt)
      place(dx: left, dy: top, box(width: wide, height: high, stroke: 1.5pt + white, clip: true, inset: 4pt, text(fill: white, weight: "bold", word)))
    }
  }
}
#align(center, layout(((width: all)) => {
  let wide = calc.min(width, all)
  box(width: wide, height: height, parts(data, 0, (0, 0, wide / 1pt, height / 1pt), none))
}))
