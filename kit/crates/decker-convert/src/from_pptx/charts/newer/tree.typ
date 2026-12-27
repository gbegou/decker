// The branches of rows, by the word at `depth`: (word, rows, size). A row without a word there is an end.
#let branches(rows, depth) = {
  let found = (:)
  for row in rows {
    let word = if depth < row.len() - 1 { row.at(depth) } else { "" }
    if word != "" { found.insert(word, found.at(word, default: ()) + (row,)) }
  }
  found.pairs().map(((word, rows)) => (word, rows, rows.map(row => calc.max(0, row.last())).sum()))
    .filter(branch => branch.last() > 0)
}
