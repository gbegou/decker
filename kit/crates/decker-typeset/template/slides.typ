// The Typst side of decker's presentations: the functions the source of a presentation
// calls.
//
// As for documents (`decker.typ`), decker writes a presentation as calls of these
// functions with plain values: lengths in points, colors, strings, content. How a slide
// looks is decided here. The source of a presentation starts with
//
//   #import "decker.typ"
//   #import "slides.typ"
//   #show: slides.presentation.with(width: 960pt, height: 540pt, meta: (…), acronyms: (…))
//
// and goes on with one `slides.slide(..)` a page, each holding its elements, each element
// a `slides.element(..)` at its place around what it is (`slides.text-box(..)`,
// `slides.picture(..)`…). The texts inside are written as in a document, with the
// functions of `decker.typ` (a formula that cannot be read, a missing work…).
//
// Written for Typst 0.14.

#import "decker.typ"

// ---------------------------------------------------------------------------------------
// Colors and sizes
// ---------------------------------------------------------------------------------------

// The size of text where neither the paragraph, the placeholder nor the theme gives one.
#let text-size = 20pt
// What stands out where the theme has no accent: the header of a table, the current
// section of an outline.
#let default-accent = rgb("#1f4e8c")
// The sections of an outline that are not the current one, where the outline sets no color.
#let default-other = luma(140)
// The space between the edge of a text box and its text: what PowerPoint leaves.
#let text-inset = (x: 7.2pt, y: 3.6pt)
// The bullets of the first three levels; deeper levels start again.
#let bullets = ([•], [–], [◦])

// ---------------------------------------------------------------------------------------
// Fonts
// ---------------------------------------------------------------------------------------

// Whether a font is Fira Sans, the font of new presentations, which has its own habits below.
// A font of another computer comes as a list: its name, then the one that stands in for it.
#let is-fira(font) = type(font) == str and lower(font) == "fira sans"

// The fonts of the formulas beside a font of text, in the order they are tried. Beside Fira
// Sans the thin serif letters of New Computer Modern look like those of another slide: Fira
// Math is drawn to go with it. It lacks some letters (script, Fraktur, rare relations),
// which come from New Computer Modern, one by one. So does the Greek nu, on purpose: in Fira
// Math nobody tells it from a v, and a viscosity is not a speed.
#let math-faces(font) = if is-fira(font) {
  ((name: "Fira Math", covers: regex("[^ν𝛎𝜈𝝂]")), decker.formulas)
} else {
  (decker.formulas,)
}

// The space above the capitals of a line in Fira Sans. With the capitals it makes 1.2 times the size of the
// letters, the distance between lines that the font wants, and that PowerPoint gives.
#let usual-leading = 0.511em

// Content in a font (`none` leaves the one around), with the formulas that go with it. `leading` is the
// space above the capitals of a line that this font wants, `none` for that of the text around. Two paragraphs are
// as far apart as two lines.
#let in-font(font, leading: usual-leading, body) = if font == none { body } else {
  show math.equation: set text(font: math-faces(font))
  set par(leading: leading, spacing: leading) if leading != none
  text(font: font, body)
}

// ---------------------------------------------------------------------------------------
// The presentation and its slides
// ---------------------------------------------------------------------------------------

// The margins of a handout on paper, and the space between its slides.
#let sheet-margin = 42pt
#let sheet-gap = 20pt

// The page of a handout with `count` slides a page: on its side for four slides, which are
// larger so, unless there are lines beside them.
#let paper-of(sheets) = {
  let (short, long) = (595.28pt, 841.89pt)
  if sheets.count == 4 and not sheets.lines { (width: long, height: short) } else { (width: short, height: long) }
}

// Sets up the pages (the size of a slide, no margins), the text, and what the functions
// of `decker.typ` look up while texts are printed (the acronyms).
#let presentation(width: 960pt, height: 540pt, meta: (:), acronyms: (:), fonts: (), leading: usual-leading, sheets: none, body) = {
  // `decker.typ` reads the numerals of notes and the acronyms from here.
  decker.setup.update((layout: (notes: (numeral: "1")), meta: meta, acronyms: acronyms))
  set std.document(title: meta.at("title", default: none), author: meta.at("authors", default: ()))
  set page(width: width, height: height, margin: 0pt)
  // The handout on paper: A4, with the title and the number of the page at the foot.
  set page(
    ..paper-of(sheets),
    margin: sheet-margin,
    footer: text(size: 9pt, fill: luma(90), meta.at("title", default: none) + h(1fr) + context counter(page).display()),
  ) if sheets != none
  set text(size: text-size, lang: meta.at("language", default: "en"), region: meta.at("region", default: none))
  show math.equation: set text(font: decker.formulas)
  // The fonts of a drawing in a document: those of its text.
  set text(font: fonts) if fonts.len() > 0
  set par(justify: false, leading: leading, spacing: leading)
  // Typst lets a formula in a line use most of the space around the line: two tall ones, one above the
  // other, would touch. In a box, whose lines have less space for it to use, a tall one keeps the rest
  // clear. A long one stays as it is, since a box is never broken at the end of a line.
  show math.equation.where(block: false): it => context {
    let size = measure(it)
    if size.height > 1.2em.to-absolute() and size.width < 20em.to-absolute() {
      let tight(before) = {
        set par(leading: 0.25em)
        before
        it
      }
      // How far it goes below the line: what it adds to something high that stands on the line.
      let post = 100em.to-absolute()
      box(baseline: measure(tight(box(height: post))).height - post, tight(none))
    } else { it }
  }
  // Sections and titles are headings so that the PDF has bookmarks; they print nothing.
  show heading: none
  show link: set text(fill: rgb("#0b57d0"))
  // Notes at the foot of a slide, which has no margin: kept off its edges.
  set footnote.entry(indent: 16pt)
  show footnote.entry: it => pad(right: 16pt, bottom: 8pt, text(size: 12pt, it))
  body
}

// One page: a slide, or a slide at one click. `marks` are the headings that give the PDF
// its bookmarks: `(level:, title:)`, the section, the subsection, the title of the slide.
// `font` is the font of its layout: what tables, formulas, outlines and captions are set in,
// and texts that choose none.
#let slide(background: none, font: none, leading: usual-leading, marks: (), body) = page(fill: background, in-font(font, leading: leading, {
  for mark in marks { heading(level: mark.level, mark.title) }
  body
}))

// A slide made smaller to fit in a room, with a line around it.
#let smaller(room, width, height, background, font, leading, body) = {
  let factor = calc.min(room.width / width, room.height / height)
  box(
    width: width * factor,
    height: height * factor,
    stroke: 0.5pt + luma(160),
    clip: true,
    align(top + left, scale(factor * 100%, origin: top + left, box(
      width: width,
      height: height,
      fill: background,
      in-font(font, leading: leading, body),
    ))),
  )
}

// A page of paper for the speaker: the slide (its size is `width` by `height`) made smaller to
// the width of the text, the section and the number of the slide above it, the notes under
// it, in the font of the slide. Long notes go on to the next page.
#let notes-page(width: 960pt, height: 540pt, section: "", number: "", notes: none, background: none, font: none, leading: usual-leading, marks: (), body) = {
  let margin = 56pt
  set text(font: font) if font != none
  page(
    paper: "a4",
    margin: margin,
    header: text(size: 10pt, fill: luma(90), section + h(1fr) + number),
    {
      for mark in marks { heading(level: mark.level, mark.title) }
      align(center, smaller((width: 595.28pt - 2 * margin, height: 380pt), width, height, background, font, leading, body))
      v(18pt)
      set text(size: 12pt)
      set par(leading: 0.7em, spacing: 1.3em)
      notes
    },
  )
}

// Lines to write on, as many as a height has room for.
#let writing-lines(height) = for rank in range(1, calc.min(calc.floor(height / 22pt), 60) + 1) {
  place(top + left, dy: rank * 22pt, line(length: 100%, stroke: 0.5pt + luma(170)))
}

// A note of a slide of a handout on paper: at the foot of its slide, since the foot of the page
// would be that of several (see `with-notes`).
#let note-on-sheet(number, printed, body) = {
  super(str(number))
  if printed [#metadata((number, body))<slide-note>]
}

// A slide with its notes at its foot.
#let with-notes(body) = context {
  let start = here()
  body
  context {
    let notes = query(selector(<slide-note>).after(start).before(here())).map(note => note.value)
    if notes.len() > 0 {
      place(bottom + left, pad(x: 16pt, bottom: 8pt, {
        line(length: 30%, stroke: 0.5pt)
        set text(size: 12pt)
        for (number, words) in notes { par(super(str(number)) + words) }
      }))
    }
  }
}

// A slide of a handout on paper, the `rank`-th of all from 0. With lines, those are beside
// the slide, or under it when there are two on a page: it is then as wide as the page.
#let on-sheet(sheets: (:), rank: 0, width: 960pt, height: 540pt, background: none, font: none, leading: usual-leading, marks: (), body) = {
  let paper = paper-of(sheets)
  let columns = if sheets.lines or sheets.count == 2 { 1 } else { 2 }
  let rows = calc.quo(sheets.count, columns)
  let cell = (
    width: (paper.width - 2 * sheet-margin - (columns - 1) * sheet-gap) / columns,
    height: (paper.height - 2 * sheet-margin - (rows - 1) * sheet-gap) / rows,
  )
  let at = calc.rem(rank, sheets.count)
  if at == 0 and rank > 0 { pagebreak() }
  let shown(room) = smaller(room, width, height, background, font, leading, with-notes(body))
  place(
    top + left,
    dx: calc.rem(at, columns) * (cell.width + sheet-gap),
    dy: calc.quo(at, columns) * (cell.height + sheet-gap),
    block(..cell, {
      for mark in marks { heading(level: mark.level, mark.title) }
      if not sheets.lines {
        align(center + horizon, shown(cell))
      } else if sheets.count == 2 {
        // Three lines at least.
        let room = (width: cell.width, height: cell.height - 72pt)
        let used = height * calc.min(room.width / width, room.height / height)
        align(center, shown(room))
        place(top + left, dy: used, block(width: 100%, writing-lines(cell.height - used)))
      } else {
        let room = (width: cell.width * 55%, height: cell.height)
        let used = width * calc.min(room.width / width, room.height / height)
        shown(room)
        place(top + left, dx: used + sheet-gap, block(width: cell.width - used - sheet-gap, writing-lines(cell.height - 8pt)))
      }
    }),
  )
}

// A note at the foot of a slide, with its number. decker counts the notes, not Typst: a
// slide is printed once a click, and its notes keep their numbers on each of its pages.
// `printed: false` writes the mark alone: the note is printed by another page (a layer),
// or belongs to a part not revealed yet.
#let note(number, printed, body) = if printed {
  counter(footnote).update(number - 1)
  footnote(body)
} else { super(str(number)) }

// One layer of a slide played click by click: a picture with nothing behind it, laid by
// the window over those before.
#let layer(width: 0pt, height: 0pt, font: none, leading: usual-leading, body) = page(
  width: width,
  height: height,
  fill: none,
  in-font(font, leading: leading, body),
)

// An element at its place: its left and top edges, its size, rotated clockwise about its
// center by `rotation` degrees. What it is goes inside a box of its size.
#let element(x: 0pt, y: 0pt, width: 0pt, height: 0pt, rotation: 0, body) = place(
  top + left,
  dx: x,
  dy: y,
  rotate(rotation * 1deg, reflow: false, box(width: width, height: height, body)),
)

// The box of what an element holds, as large as the element. decker labels it with the
// element (`<decker-e-7>`) when the element has text: the box is then found on the page,
// and the places of its letters are read as if the element were not rotated.
#let own(body) = box(width: 100%, height: 100%, body)

// Something on a page that is not seen and takes no room: the list of entries, which
// Typst wants somewhere when an entry is cited.
#let unseen(body) = place(hide(box(height: 0pt, clip: true, body)))

// An element Typst refused, with what it said, in its place.
#let broken(message) = block(
  width: 100%,
  height: 100%,
  stroke: 0.5pt + decker.problem-color,
  inset: 6pt,
  text(fill: decker.problem-color, size: 12pt, message),
)

// ---------------------------------------------------------------------------------------
// Fitting
// ---------------------------------------------------------------------------------------

// The sizes a text takes when it is taller than its box, each with how much closer its lines are: the
// steps of PowerPoint ("shrink text on overflow").
#let steps-down = ((0.925, 0.1),) + (0.85, 0.775, 0.7, 0.625, 0.55, 0.475, 0.4, 0.325, 0.25).map(size => (size, 0.2))

// Text drawn smaller when it is taller than its box, at the first of the steps that fits. `make` gives the
// text with its lines closer by a share of 1.2 times the size of the letters. It is set as if the box were wider,
// then the whole is scaled down, so that lines break as they will once shrunk.
#let shrunk(make) = layout(box-size => {
  let set-out(size, closer) = block(width: box-size.width / size, make(closer * 1.2em))
  let height(size, closer) = measure(set-out(size, closer)).height * size
  let natural = height(1, 0)
  if natural <= box-size.height or natural == 0pt { return make(0em) }
  let fits = steps-down.find(step => height(..step) <= box-size.height)
  let (size, closer) = if fits != none { fits } else {
    let (least, closer) = steps-down.last()
    (least * box-size.height / height(least, closer), closer)
  }
  scale(size * 100%, origin: top + left, reflow: true, set-out(size, closer))
})

// Text whose lines end only where the writer ended them. When the longest is wider than the box, all are set
// in its width, and go past the box on the side they are not aligned to.
#let unwrapped(place, body) = layout(size => {
  let width = measure(body).width
  if width <= size.width { return body }
  // A little more, or the longest line would be cut by a rounding.
  let width = width + 0.1pt
  let share = if place == right { 1 } else if place == center { 0.5 } else { 0 }
  move(dx: (size.width - width) * share, box(width: width, body))
})

// The width of the widest thing in a content that cannot be broken into lines: a drawing, a table.
// Words count for nothing, through what only holds them (a paragraph, an alignment, set rules).
#let widest(it) = {
  let kind = repr(it.func())
  if it.has("children") and kind == "sequence" { calc.max(0pt, ..it.children.map(widest)) }
  else if it.has("child") { widest(it.child) }
  else if kind in ("align", "par", "strong", "emph") { widest(it.body) }
  else if kind in ("text", "space", "parbreak", "linebreak", "symbol", "h", "v") { 0pt }
  else { measure(it).width }
}

// Something scaled down, never up, to fit in its box: a formula, a Typst drawing. Its words take
// lines in the width of the box: the long title of a chart, measured on one line, would make the
// whole chart tiny.
#let fitted(body) = layout(size => {
  let natural = measure(body)
  if natural.width > size.width { natural = measure(width: calc.max(size.width, widest(body)), body) }
  if natural.width == 0pt or natural.height == 0pt { return body }
  let factor = calc.min(1, size.width / natural.width, size.height / natural.height)
  if factor >= 1 { body } else { scale(factor * 100%, reflow: true, block(width: natural.width, body)) }
})

// ---------------------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------------------

// A gradient: `stops` are its colors, each with its place, as `(red, 0%)`. It goes right at an `angle` of 0
// degrees and down at 90, or in circles from the point `around` to the farthest corner. Its colors are
// mixed as PowerPoint mixes them, so that a slide looks the same in both.
#let blend(..stops, angle: 0, around: none) = {
  let stops = stops.pos()
  // Typst wants a color at both ends.
  if stops.first().at(1) > 0% { stops.insert(0, (stops.first().at(0), 0%)) }
  if stops.last().at(1) < 100% { stops.push((stops.last().at(0), 100%)) }
  if around == none { return gradient.linear(..stops, angle: angle * 1deg, space: rgb) }
  let far = around.map(place => calc.max(calc.abs(place / 100%), calc.abs(1 - place / 100%)))
  let radius = calc.norm(..far) * 100%
  gradient.radial(..stops, center: around, radius: radius, space: rgb)
}

// The height of a line written from the right, above its letters.
#let right-top-edge = 0.75em

// The number of a point of a list, in a room as wide for 1 as for 9, so that the texts of its
// points start under one another.
#let point-number(number) = context box(width: calc.max(measure(number).width, 1.1em.to-absolute()), number)

// One paragraph of a text box: its alignment, its bullet level (`none` for none), the sign or
// the number before it (`mark`, `none` for the usual sign of the level; `numbered` for a number),
// and the size, font and color it sets for itself (`none` for those of the box). `lines` is how far
// its lines are from one another, 1 for the usual distance; `above` and `below` the space to the
// paragraphs around it besides that between two lines, `none` for the usual one. `displayed` is for a
// paragraph that is one large formula. `farther` is how much more space its font wants above the capitals of a line
// than the font of the box: the difference, so that the lines of a text that shrinks come closer in any font.
#let paragraph(
  align: left,
  bullet: none,
  mark: none,
  numbered: false,
  size: none,
  font: none,
  farther: 0em,
  color: none,
  rtl: false,
  lines: none,
  above: none,
  below: none,
  displayed: false,
  body,
) = {
  // A formula on a line of its own has the room it needs; in a line of words, Typst lets a tall one go over
  // the lines around it.
  show math.equation.where(block: false): it => if displayed { math.equation(block: true, it.body) } else { it }
  show math.equation.where(block: true): set std.align(align) if displayed
  show math.equation.where(block: true): set block(spacing: 0.6em)
  // All the letters of a line from the right are said to be as high: those of Arabic are higher than the sign of
  // a list, which would stand above its line.
  set text(dir: std.rtl, top-edge: right-top-edge) if rtl
  set text(size: size) if size != none
  set text(fill: color) if color != none
  let shown = if bullet == none { body } else {
    let sign = if mark == none { bullets.at(calc.rem(bullet, bullets.len())) } else { mark }
    let marker = if numbered { point-number(sign) } else { [#sign] }
    let indent = bullet * 1.2em
    // The sign of a point that is one large formula is at the height of its middle, not above it.
    if displayed {
      pad(left: indent, grid(columns: (auto, 1fr), align: horizon, column-gutter: 0.5em, marker, body))
    } else { list(marker: marker, indent: indent, body) }
  }
  // From one line to the next there are the capitals, and the space above them.
  let apart(usual) = if lines == none { usual } else {
    let capitals = measure([H]).height
    (usual + capitals) * lines - capitals
  }
  let set-out = std.align(align, in-font(font, leading: none, if lines == none { shown } else {
    context {
      set par(leading: apart(par.leading), spacing: apart(par.leading))
      shown
    }
  }))
  let set-out = if farther == 0em { set-out } else {
    context {
      set par(leading: par.leading + farther, spacing: par.spacing + farther)
      set-out
    }
  }
  // Without `return`, which would lose the size and the color set above.
  if above == none and below == none { set-out } else {
    context {
      let gap(space) = apart(par.leading) + if space == none { 0pt } else { space }
      block(width: 100%, above: gap(above), below: gap(below), set-out)
    }
  }
}

// A box of text. `paragraphs` are contents (see `paragraph`); `vertical` is where they sit
// (`top`, `horizon`, `bottom`); `size`, `font`, `color` and `bold` are what the
// placeholder and the theme give the text. `past` is for a text whose lines do not go on under
// themselves: where its first line is aligned.
#let text-box(
  paragraphs,
  fill: none,
  stroke: none,
  vertical: top,
  shrink: false,
  past: none,
  size: text-size,
  font: none,
  leading: usual-leading,
  color: black,
  bold: false,
) = block(width: 100%, height: 100%, fill: fill, stroke: stroke, inset: text-inset, {
  // The bold of Fira Sans is very black in the size of a title: its semibold is enough.
  let heavy = if font != none and is-fira(font) { "semibold" } else { "bold" }
  set text(size: size, fill: color, weight: if bold { heavy } else { "regular" })
  let make(closer) = {
    let body = if font != none { in-font(font, leading: leading - closer, paragraphs.join(parbreak())) } else if closer == 0em { paragraphs.join(parbreak()) } else {
      context {
        set par(leading: par.leading - closer, spacing: par.spacing - closer)
        paragraphs.join(parbreak())
      }
    }
    if past == none { body } else { unwrapped(past, body) }
  }
  align(vertical, if shrink { shrunk(make) } else { make(0em) })
})

// ---------------------------------------------------------------------------------------
// Shapes
// ---------------------------------------------------------------------------------------

// A curve through nodes, each `(point:, before:, after:)` in points of the box, `before`
// and `after` the control points of the curve around it (`none` for a corner).
#let path-curve(nodes, closed: false, ..look) = {
  let piece(from, to) = if from.after == none and to.before == none { curve.line(to.point) } else {
    curve.cubic(
      if from.after == none { from.point } else { from.after },
      if to.before == none { to.point } else { to.before },
      to.point,
    )
  }
  let pieces = (curve.move(nodes.first().point),)
  for index in range(1, nodes.len()) { pieces.push(piece(nodes.at(index - 1), nodes.at(index))) }
  if closed {
    pieces.push(piece(nodes.last(), nodes.first()))
    pieces.push(curve.close(mode: "straight"))
  }
  curve(..look, ..pieces)
}

// A path that stops `length` before its end, where the base of an arrowhead is: its nodes, and the
// place of that base. Of a curve, the last piece is cut in two (by the construction of de Casteljau).
#let cut-short(nodes, length) = {
  let (from, to) = (nodes.at(-2), nodes.at(-1))
  let between(a, b, at) = (a.at(0) + (b.at(0) - a.at(0)) * at, a.at(1) + (b.at(1) - a.at(1)) * at)
  let far(a) = calc.sqrt(calc.pow((to.point.at(0) - a.at(0)).pt(), 2) + calc.pow((to.point.at(1) - a.at(1)).pt(), 2)) * 1pt
  let straight = from.after == none and to.before == none
  let (one, two) = (
    if from.after == none { from.point } else { from.after },
    if to.before == none { to.point } else { to.before },
  )
  let halves(at) = {
    if straight { return (none, none, between(from.point, to.point, at)) }
    let (a, b, c) = (between(from.point, one, at), between(one, two, at), between(two, to.point, at))
    let (d, e) = (between(a, b, at), between(b, c, at))
    (a, d, between(d, e, at))
  }
  // The place on the piece that is `length` from its end, by halves.
  let (low, high) = (0.0, 1.0)
  for _ in range(24) {
    let middle = (low + high) / 2
    if far(halves(middle).at(2)) > length { low = middle } else { high = middle }
  }
  let (after, before, base) = halves(low)
  (nodes.slice(0, -2) + ((..from, after: after), (point: base, before: before, after: none)), base)
}

// A path (see `path-curve`): filled when it is closed, else with an arrowhead at its `heads`
// ("end", "start", "both"): a triangle four strokes long and three wide, where the line stops.
#let path-shape(nodes, closed: false, fill: none, stroke: none, heads: "none") = {
  if nodes.len() == 0 { return }
  let stroke = if stroke == none and fill == none { 1pt + black } else { stroke }
  if closed or heads == "none" or stroke == none or nodes.len() < 2 {
    return place(path-curve(nodes, closed: closed, fill: if closed { fill } else { none }, stroke: stroke))
  }
  let thickness = if type(stroke) == dictionary { stroke.at("thickness", default: 1pt) } else {
    std.stroke(stroke).thickness
  }
  let paint = std.stroke(stroke).paint
  let backwards(nodes) = nodes.rev().map(node => (point: node.point, before: node.after, after: node.before))
  let distance(a, b) = calc.sqrt(calc.pow((b.at(0) - a.at(0)).pt(), 2) + calc.pow((b.at(1) - a.at(1)).pt(), 2)) * 1pt
  let triangle(tip, base, length) = {
    let long = calc.max(0.01pt, distance(base, tip))
    let (ux, uy) = ((tip.at(0) - base.at(0)) / long, (tip.at(1) - base.at(1)) / long)
    let half = length * 0.375
    place(polygon(
      fill: if paint == auto { black } else { paint },
      tip,
      (base.at(0) - uy * half, base.at(1) + ux * half),
      (base.at(0) + uy * half, base.at(1) - ux * half),
    ))
  }
  // A piece shorter than a head has one of its own length; one with a head at each end, of half of it.
  let shared = if heads == "both" and nodes.len() == 2 { 2 } else { 1 }
  let head(nodes) = calc.min(calc.max(thickness * 4, 8pt), distance(nodes.at(-2).point, nodes.at(-1).point) / shared)
  let (tips, line) = ((), nodes)
  if heads in ("end", "both") {
    let (tip, length) = (nodes.last().point, head(nodes))
    let (kept, base) = cut-short(line, length)
    line = kept
    tips.push(triangle(tip, base, length))
  }
  if heads in ("start", "both") {
    let (tip, length) = (nodes.first().point, head(backwards(nodes)))
    let (kept, base) = cut-short(backwards(line), length)
    line = backwards(kept)
    tips.push(triangle(tip, base, length))
  }
  place(path-curve(line, stroke: stroke))
  tips.join()
}

// A straight line across the box, from the top-left corner to the bottom-right one
// (bottom-left to top-right when `flip`), with a head at its end for an arrow (at its
// start when `reverse`).
#let line-shape(width, height, stroke: none, arrow: false, flip: false, reverse: false, heads: "none") = {
  let stroke = if stroke == none { 1pt + black } else { stroke }
  let (start, end) = if flip { ((0pt, height), (width, 0pt)) } else { ((0pt, 0pt), (width, height)) }
  if reverse { (start, end) = (end, start) }
  if arrow {
    let node(point) = (point: point, before: none, after: none)
    return path-shape((node(start), node(end)), stroke: stroke, heads: if heads == "both" { heads } else { "end" })
  }
  place(line(start: start, end: end, stroke: stroke))
}

// A shape filling its box: `kind` is "rectangle", "ellipse", "line", "arrow" or "path".
// Its text, if any, is a text box drawn over it.
#let shape(kind, width: 0pt, height: 0pt, fill: none, stroke: none, flip: false, reverse: false, nodes: (), closed: false, heads: "none") = {
  if kind == "rectangle" { place(rect(width: width, height: height, fill: fill, stroke: stroke)) } else if (
    kind == "ellipse"
  ) { place(ellipse(width: width, height: height, fill: fill, stroke: stroke)) } else if kind == "path" {
    path-shape(nodes, closed: closed, fill: fill, stroke: stroke, heads: heads)
  } else {
    line-shape(width, height, stroke: stroke, arrow: kind == "arrow", flip: flip, reverse: reverse, heads: heads)
  }
}

// The text of a shape in a part of its box: the inside of a triangle or of an arrow.
#let in-area(x: 0pt, y: 0pt, width: 0pt, height: 0pt, body) = place(dx: x, dy: y, box(width: width, height: height, body))

// ---------------------------------------------------------------------------------------
// Pictures and videos
// ---------------------------------------------------------------------------------------

// A picture of which only a part is seen, `opacity` from 0 to 1. Typst draws pictures in full: it is put in an SVG
// that draws it so. A page of a PDF cannot go in one, and is drawn in full.
#let seen-through(source, opacity, ..size) = {
  let natural = measure(image(source))
  let (width, height) = (str(natural.width.pt()), str(natural.height.pt()))
  let end = lower(source.split(".").last())
  let drawn = if end == "pdf" { return image(source, ..size) } else if end == "svg" {
    let text = read(source)
    "<g opacity='" + str(opacity) + "'>" + text.slice(text.position("<svg")) + "</g>"
  } else {
    let file = source.replace("&", "&amp;").replace("<", "&lt;").replace("'", "&#39;")
    "<image href='" + file + "' opacity='" + str(opacity) + "' preserveAspectRatio='none' width='" + width + "' height='" + height + "'/>"
  }
  let page = "<svg xmlns='http://www.w3.org/2000/svg' width='" + width + "' height='" + height + "'>" + drawn + "</svg>"
  image(bytes(page), format: "svg", ..size)
}

// A picture filling its box. `crop` is what is cut off its edges (left, bottom, right,
// top, in points of its natural size); what is left is stretched to the box, as
// PowerPoint does. `radius` rounds the corners, `ellipse` cuts to an ellipse;
// `flip-x` and `flip-y` flip it; `opacity` is how much of it is seen, from 0 to 1.
#let picture(source, crop: none, radius: 0pt, ellipse: false, nodes: none, plate: false, flip-x: false, flip-y: false, opacity: 1, alt: none) = {
  // The file is read here, before `layout`: a missing file is then reported at the call
  // of `picture`, in the element it belongs to. Inside `layout`, Typst no longer knows
  // where the call came from.
  let file = image(source)
  let crop = if crop == none { (left: 0pt, bottom: 0pt, right: 0pt, top: 0pt) } else { crop }
  layout(size => {
    let natural = measure(file)
    let kept-width = calc.max(1pt, natural.width - crop.left - crop.right)
    let kept-height = calc.max(1pt, natural.height - crop.top - crop.bottom)
    let (across, down) = (size.width / kept-width, size.height / kept-height)
    // All of it, which is larger than the box when some of it is cut off.
    let all = (width: natural.width * across, height: natural.height * down, fit: "stretch", alt: alt)
    let whole = if opacity < 1 { seen-through(source, opacity, ..all) } else { image(source, ..all) }
    let shown = move(dx: -crop.left * across, dy: -crop.top * down, whole)
    // Under a figure made for a white page, on a dark slide.
    let paper = if plate { white }
    // Typst clips to a rectangle only, its corners rounded by circles: an ellipse or a path is one
    // filled with the picture, a tile of the size of the box.
    let tile = box(width: size.width, height: size.height, clip: true, fill: paper, shown)
    let window = if nodes != none and nodes.len() > 0 {
      box(width: size.width, height: size.height, place(path-curve(nodes, closed: true, stroke: none, fill: tiling(
        size: (size.width, size.height),
        relative: "parent",
        tile,
      ))))
    } else if ellipse {
      std.ellipse(width: size.width, height: size.height, stroke: none, fill: tiling(
        size: (size.width, size.height),
        relative: "self",
        tile,
      ))
    } else {
      box(width: size.width, height: size.height, clip: true, radius: radius, fill: paper, shown)
    }
    if flip-x or flip-y {
      scale(x: if flip-x { -100% } else { 100% }, y: if flip-y { -100% } else { 100% }, window)
    } else { window }
  })
}

// A picture (or a table) with its caption under it, when it has one, and its credit, smaller, in the
// `color` of the layout's text.
#let captioned(body, caption: none, credit: none, color: none) = {
  if caption == none and credit == none { return body }
  set text(fill: color) if color != none
  // Lines as high as their letters, tails included, and clear of the edge of the box, where the frame of
  // what is selected and its handles are drawn.
  let line(side, size, words) = align(side, text(size: size, top-edge: "ascender", bottom-edge: "descender", {
    set par(leading: 0.1em)
    words
  }))
  // `aside` is what the picture leaves free at each side, once it is smaller.
  let words(aside) = {
    let under = ()
    if credit != none { under.push(pad(right: 3pt + aside, line(right, 0.5em, credit))) }
    if caption != none { under.push(line(center, 0.7em, caption)) }
    // As wide as the box: the caption is then under the middle of its picture.
    grid(columns: 1fr, row-gutter: 4pt, ..under)
  }
  layout(size => {
    // The picture is made smaller to leave room for the words, never flatter: its box has the proportions it was
    // given, locked or not.
    let share(aside) = {
      let room = size.height - 10pt - measure(words(aside), width: size.width).height
      calc.max(0.1, room / calc.max(1pt, size.height))
    }
    let aside(share) = (1 - share) / 2 * size.width
    let kept = share(aside(share(0pt)))
    align(center, block(width: kept * size.width, height: kept * size.height, spacing: 0pt, body))
    v(4pt, weak: false)
    words(aside(kept))
  })
}

// The credits printed on a slide away from their pictures: `corner` at the very edge, at the right,
// `footer` in the middle of the foot. What is behind them may be a picture: they stand on a
// veil of the `background` of the slide. `over` is how high above the lower edge those of the corner start, to
// be over a slide number.
#let foot-credits(corner: (), footer: (), over: 0pt, size: 10pt, color: black, background: white) = {
  let line(place-of, credits, up: 0.4em) = if credits.len() > 0 {
    place(place-of, dx: if place-of == bottom + right { -0.4em } else { 0pt }, dy: -up, box(
      fill: background.transparentize(25%),
      inset: (x: 0.4em, y: 0.25em),
      radius: 0.2em,
      text(fill: color, credits.join([ · ])),
    ))
  }
  set text(size: size)
  line(bottom + right, corner, up: calc.max(0.4 * size, over))
  line(bottom + center, footer)
}

// A video, which a page cannot play: its still picture (`poster`, content made by
// `picture`) when it has one, else a gray box with the name of its file.
#let video(source, poster: none) = if poster != none { poster } else {
  block(width: 100%, height: 100%, fill: luma(80), align(center + horizon, text(
    fill: white,
    size: 14pt,
  )[▶ #source]))
}

// ---------------------------------------------------------------------------------------
// Tables, formulas, Typst, outlines
// ---------------------------------------------------------------------------------------

// The lines of a cell that has points of a list: each `(before, body, ltr)`, `before` the sign and the spaces
// its text starts with, under which its other lines do not go (`none` for a line outside a list),
// and the side it is written from.
#let lines(..items) = {
  let line((before, body, written-from)) = context {
    set text(dir: written-from)
    let hanging = if before == none { 0pt } else { measure(before).width }
    par(hanging-indent: hanging, spacing: par.leading, if body == [] { sym.zws } else { body })
  }
  items.pos().map(line).join()
}

// The heights of the rows of a table: `natural` is what the text of each needs, `total` the height of
// the box, `wanted` the share of it each row has (as high as one another where none is said). One whose
// text needs more takes it, and the others share what is left in the same proportions. A table that needs more than its box goes past its foot, as in
// PowerPoint: a text that is seen is better than one cell written over another.
#let row-heights(natural, total, wanted: ()) = {
  let wanted = if wanted.len() == natural.len() { wanted.map(share => calc.max(share, 0.0001)) } else { natural.map(_ => 1) }
  let rows = natural.zip(wanted)
  // `left` is what the rows not looked at yet have, `others` their shares: those that need the most for their
  // share come first.
  let (left, others) = (total, wanted.sum(default: 0))
  for (height, share) in rows.sorted(key: ((height, share)) => -height / share / 1pt) {
    if height / share * others <= left { break }
    (left, others) = (left - height, others - share)
  }
  let one = if others > 0.00001 { calc.max(0pt, left) / others } else { 0pt }
  rows.map(((height, share)) => calc.max(height, one * share))
}

// A table filling its box. `cells` are in reading order, each `(row:, column:, colspan:, rowspan:,
// fill:, body:, there:)` (a cell not `there` keeps its room, unseen); `widths` and `aligns` are per column; the first `header` rows take the
// accent and bold text of the color `head`, unless a cell has a color of its own. `heights` is the share of
// the height each row has (`()` for rows as high as one another).
// `rtl`: the first column is at the right.
#let table-box(
  cells,
  columns: 1,
  rows: 1,
  widths: (),
  aligns: (),
  heights: (),
  header: 0,
  stroke: none,
  size: none,
  color: none,
  accent: none,
  head: white,
  rtl: false,
  caption: none,
) = {
  set text(size: size) if size != none
  set text(fill: color) if color != none
  let accent = if accent == none { default-accent } else { accent }
  let cell-of(cell, rowspan: 1, ..place) = {
    let is-head = cell.row < header
    let fill = if cell.fill != none { cell.fill } else if is-head { accent } else { none }
    let body = if is-head { text(fill: head, weight: "bold", cell.body) } else { cell.body }
    // Between two filled cells that touch, screens show a pale hair: a line of the same
    // color covers it, where the table has no lines of its own.
    let edge = if stroke == none and fill != none { (stroke: 0.5pt + fill) } else { (:) }
    let look = if cell.there { (fill: fill, ..edge) } else { (fill: none, stroke: none) }
    // The text of a cell says by itself where it is written from.
    let body = if rtl { text(dir: std.ltr, body) } else { body }
    table.cell(colspan: cell.colspan, rowspan: rowspan, ..place, ..look, if cell.there { body } else { hide(body) })
  }
  let made(rows, cells) = text(dir: if rtl { std.rtl } else { std.ltr }, table(
    columns: if widths.len() == columns { widths } else { (1fr,) * columns },
    rows: rows,
    align: (if aligns.len() == columns { aligns } else { (left,) * columns }).map(align => align + horizon),
    stroke: stroke,
    inset: (x: 7pt, y: 4pt),
    ..cells,
  ))
  let filling = layout(size => {
    // What a cell needs, or several beside one another, in the width of their columns.
    let needed(cells) = if cells.len() == 0 { 0pt } else {
      measure(made(auto, cells.map(cell => cell-of(cell, x: cell.column, y: 0))), width: size.width).height
    }
    let natural = range(rows).map(row => needed(cells.filter(cell => cell.row == row and cell.rowspan == 1)))
    let tall = cells.filter(cell => cell.rowspan > 1).map(cell => (cell, needed((cell,))))
    let heights = row-heights(natural, size.height, wanted: heights)
    // Where the text of a cell over several rows needs more than they have, the last of them gives it.
    for (cell, height) in tall {
      let last = calc.min(cell.row + cell.rowspan, rows) - 1
      let missing = height - heights.slice(cell.row, last + 1).sum()
      if missing > 0pt { heights.at(last) += missing }
    }
    let alike = heights.all(height => height == heights.first())
    made(if alike and heights.sum() <= size.height + 0.01pt { (1fr,) * rows } else { heights }, cells.map(cell => {
      cell-of(cell, rowspan: cell.rowspan)
    }))
  })
  captioned(block(width: 100%, height: 100%, filling), caption: caption)
}

// A displayed formula, centered in its box and made smaller if it does not fit. `alt` says it
// in words, for a screen reader.
#let formula(size: none, color: none, alt: none, body) = {
  set math.equation(alt: alt) if alt != none
  set text(size: size) if size != none
  set text(fill: color) if color != none
  align(center + horizon, fitted(body))
}

// Typst markup written by the person, in its box from the top left, made smaller if it
// does not fit.
#let typst-box(color: none, body) = {
  set text(fill: color) if color != none
  fitted(body)
}

// The list of the entries cited, in its box, smaller if it does not fit. `list` is the
// call of Typst's `bibliography`, or none when another element shows it already or the
// presentation has no bibliography.
#let references(size: 18pt, color: none, list) = block(width: 100%, height: 100%, inset: text-inset, {
  set text(size: size)
  set text(fill: color) if color != none
  if list == none {
    text(fill: default-other, style: "italic", [The list of references is shown once, where the presentation's bibliography is.])
  } else {
    fitted(list)
  }
})

// The credits of the pictures of the presentation, in their box, smaller if they do not fit. `entries`
// are lines, one a credit.
#let picture-credits(entries, size: 18pt, color: none) = block(width: 100%, height: 100%, inset: text-inset, {
  set text(size: size)
  set text(fill: color) if color != none
  set par(hanging-indent: 1.5em, first-line-indent: 0pt, spacing: 0.9em)
  fitted(entries.map(par).join())
})

// The notations the slides use, in their box, smaller if they do not fit. `list` is the call that lists
// them, or none when the slides use none; `explained` says so on the page of the editor.
#let symbols(size: 18pt, color: none, explained: false, list) = block(width: 100%, height: 100%, inset: text-inset, {
  set text(size: size)
  set text(fill: color) if color != none
  if list != none { fitted(list) } else if explained {
    text(fill: default-other, style: "italic", [The notations used in the formulas of the slides are listed here.])
  }
})

// The sections of the presentation, the current one stressed. `entries` are `(level:,
// title:, current:)`; subsections are indented under their section. On a slide before the first section none
// is current, and none is another one than it either: all are in the color of the text. Before the first section
// is named there is nothing to print: the canvas of Stage says what fills it (EmptyPlaceholders.svelte).
#let outline(entries, size: none, color: none, highlight: none, accent: none) = {
  set text(size: size) if size != none
  let other = if color == none { default-other } else { color }
  let stressed = if highlight != none { highlight } else if accent != none { accent } else { default-accent }
  let plain = color == none and not entries.any(entry => entry.current)
  block(width: 100%, height: 100%, inset: text-inset, {
    for entry in entries {
      let shown = if entry.current { text(fill: stressed, weight: "bold", entry.title) } else if plain {
        entry.title
      } else { text(fill: other, entry.title) }
      pad(left: (entry.level - 1) * 1.5em, if entry.level > 1 { text(size: 0.85em, shown) } else { shown })
    }
  })
}
