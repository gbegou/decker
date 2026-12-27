#let top = calc.max(1e-9, ..data.map(row => calc.abs(row.at(1))))
#align(center, layout(((width: all)) => box(width: calc.min(width, all), height: height, grid(
  columns: (auto, 1fr),
  rows: (1fr,) * data.len(),
  column-gutter: 6pt,
  align: (right + horizon, center + horizon),
  ..data.map(((name, value)) => (
    name,
    box(width: 100%, height: 88%, align(center, rect(
      width: 100% * calc.abs(value) / top,
      height: 100%,
      fill: colors.first(),
      // What is written has its color from the bar under it.
      align(center + horizon, box(width: 0pt, if marked {
        place(center + horizon, box(text(fill: if calc.abs(value) < top / 6 { black } else { white }, written(value, ..format))))
      })),
    ))),
  )).flatten(),
))))
