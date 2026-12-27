// The plot in its axes: `names` under it, the marks of the values from `low` to `high` beside it. `draw` is given where
// a value is, down from the top, and the width of a name.
#let plotted(names, low, high, draw) = layout(((width: all)) => {
  let marks = step((low, high), 6)
  let marks = if marks == auto { 1 } else { marks }
  let low = calc.floor(low / marks + 1e-9) * marks
  let high = calc.max(calc.ceil(high / marks - 1e-9) * marks, low + marks)
  let marks = range(int(calc.round((high - low) / marks)) + 1).map(i => low + i * marks)
  let shown = marks.map(mark => written(mark, ..format))
  let beside = calc.max(..shown.map(words => measure(words).width)) + 4pt
  let wide = calc.min(width, all) - beside
  let one = wide / calc.max(1, names.len())
  let under = names.map(name => box(width: one, align(center, text(hyphenate: true, name))))
  let foot = calc.max(0pt, ..under.map(name => measure(name).height)) + 5pt
  let high-of = height - foot
  let up(value) = high-of * (high - value) / (high - low)
  box(width: beside + wide, height: height, {
    for (mark, words) in marks.zip(shown) {
      place(dx: beside, dy: up(mark), line(length: wide, stroke: 0.4pt + if mark == 0 { gray } else { silver }))
      place(dy: up(mark), box(width: beside - 4pt, height: 0pt, align(right + horizon, words)))
    }
    place(dx: beside, box(width: wide, height: high-of, draw(up, one)))
    for (i, name) in under.enumerate() { place(dx: beside + i * one, dy: high-of + 5pt, name) }
  })
})
