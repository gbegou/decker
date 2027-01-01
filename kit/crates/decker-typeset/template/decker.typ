// The Typst side of decker: the functions the source of a document calls.
//
// decker writes a document as calls of these functions with plain values (lengths,
// strings, content). How things look is decided here, in Typst, so that it can be read
// and changed without touching Rust.
//
// The source of a document starts with
//
//   #import "decker.typ"
//   #show: decker.document.with(layout: (…), meta: (…))
//
// and goes on with its blocks. `layout` is the resolved layout (see the crate
// `decker-layout`): lengths in points, patterns as strings, running heads as pieces.
//
// Written for Typst 0.14.

// ---------------------------------------------------------------------------------------
// Colors and small things
// ---------------------------------------------------------------------------------------

// What was added and what was removed, while changes are tracked.
#let inserted-color = rgb("#1a7f37")
#let deleted-color = rgb("#cf222e")
// A passage someone commented.
#let comment-color = rgb("#fff3b0")
// Something decker could not print: a name it does not know, a formula with a mistake.
#let problem-color = rgb("#cf222e")

// The font of formulas, but for the letters of Hindi: it has them, for the few signs formulas take
// from them, and not all that joins them into words.
#let formulas = (name: "New Computer Modern Math", covers: regex("[^\u{900}-\u{97f}]"))
// The font of code.
#let mono = ("DejaVu Sans Mono",)

// What the document was set up with, for the functions below that need to know.
#let setup = state("decker-setup", (:))
// What a chapter typeset alone is told of the others (see `document`).
#let among() = setup.get().at("among", default: (:))

// The word that a thing has where it is printed: `own` in the language of the document, another where the text is
// in one of the other languages of the document ("Table 4.1" in an English chapter of a thesis in French). `name` is its
// name in the words of a language. Without such languages it is `own` itself, with nothing to look for.
#let word-here(layout, name, own) = {
  let others = layout.at("other-words", default: (:))
  if others.len() == 0 { return own }
  context others.at(text.lang, default: (:)).at(name, default: own)
}

// ---------------------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------------------

// Characters in the style of code. Not `raw`: the text stays ordinary text, which is what
// lets a click find its characters.
#let code(body) = {
  // Code has the straight quotation marks that were typed: `a = "b"`.
  set smartquote(enabled: false)
  text(font: mono, size: 0.9em, body)
}

// The function a document's own definitions give to a style: one of that name (spaces
// written as `-`, as `key-point` for "Key point"), or `none`. `defs` is the module of the
// definitions file, or `none` when the document has none.
#let style-function(defs, name) = {
  if defs == none { return none }
  let known = dictionary(defs)
  for candidate in (name, lower(name).replace(" ", "-")) {
    if candidate in known and type(known.at(candidate)) == function { return known.at(candidate) }
  }
  none
}

// A character style of the document's own: the function of the definitions of that name,
// or else the text as it is.
#let styled-text(name, body, defs: none) = {
  let style = style-function(defs, name)
  if style == none { body } else { style(body) }
}

// Text someone added, and text someone removed, still to accept or reject.
#let inserted(body) = text(fill: inserted-color, underline(body))
#let deleted(body) = text(fill: deleted-color, strike(body))

// A passage someone commented.
#let commented(body) = highlight(fill: comment-color, body)

// Where an empty text is: a box without width, as tall as a letter, in which the caret
// can be put.
#let anchor() = box(width: 0pt, hide[I])

// A name decker does not know: a label, an entry of the bibliography, an acronym.
#let missing(name) = text(fill: problem-color, "[" + name + "?]")

// A citation without the brackets its style puts around it: they are written around the words
// that come with it, "(see Roe, 2001)".
#let bare(cited) = {
  show regex("^\u{a0}?[(\\[]|[)\\]]$"): none
  cited
}

// A citation in the sentence, in a style that joins two authors by "&" everywhere: APA wants that sign between
// brackets only, and the word in the sentence, "Roe and Doe (2001)".
#let joined-by(word, cited) = {
  show regex("\\s&\\s"): [ #word ]
  cited
}

// A formula Typst cannot read, shown as it was written.
#let broken-math(source) = text(fill: problem-color, font: mono, size: 0.9em, source)

// A number of a formula with a decimal comma, "0,2". Typst takes the comma alone for the one of a
// list, and puts a space after it.
#let decimal(number) = {
  let (whole, part) = number.split(",")
  math.class("normal", whole + math.class("normal", ",") + part)
}

// What a kind is called in the options of captions, from the kind of its figure.
#let key-of(kind) = {
  if kind == image { "figure" } else if kind == table { "table" } else if kind == raw { "listing" } else {
    let name = if type(kind) == str { kind } else { "figure" }
    if name.starts-with("decker-") { name.slice(7) } else { "figure" }
  }
}

// How the captions of a kind are printed, in the language of the place (`CaptionLook` in the layout of decker). Called
// where the place is known, in a `context`. Typst asks for a number before it has read the setup, and again after: the
// first time, nothing is added to it.
#let look-of(key) = {
  let layout = setup.get().at("layout", default: none)
  if layout == none { return (word: "", number: true, separator: "", line-break: false, style: none, size: 1, align: none) }
  let looks = layout.at("other-words", default: (:)).at(text.lang, default: layout).captions
  looks.at(key, default: looks.other)
}

// The name and the number at the start of a caption, as they are to look.
#let in-style(style, body) = {
  if style == "bold" { strong(body) } else if style == "italic" { emph(body) } else if style == "small-caps" { smallcaps(body) } else if style == "capitals" { upper(body) } else { body }
}

// What is before the words of a caption: "Figure 1. ". `own` is what the thing is called, when its look does not say
// another word; `name` is what stands between brackets after the number of a theorem.
#let caption-head(look, own, number, name: none) = {
  let word = if look.word == auto { own } else if look.word == "" { none } else { look.word }
  let parts = (word, if look.number { number }).filter(part => part != none)
  // A theorem without a word and a number has its name, and then no brackets.
  let head = parts.join(sym.space.nobreak)
  if name != none { head = if head == none { name } else [#head (#name)] }
  if head == none { return none }
  in-style(look.style, head + look.separator.trim(" ", at: end))
  if look.line-break { linebreak() } else { [ ] }
}

// The lines of a caption. One of one line is centered by the figure it is in; a longer one is a paragraph, not a pile of
// centered lines, unless the layout says so.
#let caption-lines(look, shown) = {
  let paragraph(to, justify) = block(width: 100%, align(to, {
    set par(justify: justify, first-line-indent: 0pt)
    shown
  }))
  if look.align == "centered" { return paragraph(center, false) }
  if look.align == "left" { return paragraph(start, false) }
  if look.align == "justified" { return paragraph(start, true) }
  std.layout(room => if measure(shown).width <= room.width { shown } else { paragraph(start, true) })
}

// The number of what has a label between parentheses, "(2.3)", as a sentence names an equation.
#let in-parens(target) = [(#ref(target, supplement: none))]

// The same of an equation, whose number has the parentheses already.
#let equation-alone(target) = ref(target, supplement: [])

// The title of the heading that has a label. Its notes stay with it.
#let title-of(target) = context {
  let found = query(target)
  if found.len() == 0 { return missing(str(target)) }
  // A copy, marked as one (see `listing`): its letters come from the heading, which is not on this page.
  let title = [#box({ show footnote: none; found.first().body })<decker-copy>]
  if setup.get().layout.references.links { link(found.first().location(), title) } else { title }
}

// What pushes in the first paragraph after a heading: Typst does it for those that follow another.
#let indent() = context h(setup.get().layout.text.indent)

// A mark in what floats, for `printed-at`. It prints nothing.
#let float-mark = [#metadata(none)<decker-float>]

// Where a thing is printed. Typst says of a figure that floats where it is written, which can be a page
// or two before: the mark inside went with it.
#let printed-at(it) = {
  if it.func() != figure or it.placement == none { return it.location() }
  let marks = query(selector(<decker-float>).after(it.location()))
  if marks.len() == 0 { it.location() } else { marks.first().location() }
}

// The page a label is on.
#let page-of(target) = context {
  let found = query(target)
  if found.len() == 0 { missing(str(target)) } else {
    let place = printed-at(found.first())
    let number = numbering("1", ..counter(page).at(place))
    if setup.get().layout.references.links { link(place, number) } else { number }
  }
}

// The notations a formula is the first to use: marks for the list of symbols. They print nothing.
#let first-use(..names) = for name in names.pos() { [#metadata(name)#label("decker-use-" + name)] }

// The page where a notation is first used, for the list of symbols; nothing when no formula of the text does.
#let first-page(name) = context {
  let found = query(label("decker-use-" + name))
  if found.len() == 0 { return }
  let place = found.first().location()
  let pattern = place.page-numbering()
  link(place, numbering(if pattern == none { "1" } else { pattern }, ..counter(page).at(place)))
}

// A mark that sends this place to the index. It prints nothing.
#let index(..entry) = [#metadata(entry.pos())<decker-index>]

// The acronyms printed so far: the first use of one spells it out.
#let acronym-used = state("decker-acronyms", ())

// What an acronym prints, in pieces between which a line can end. To be asked in a `context`.
#let acronym-pieces(key, form) = {
  let known = setup.get().at("acronyms", default: (:))
  if key not in known { return (missing(key),) }
  // The forms of the language where the acronym is printed, when the notations have
  // other forms for it; else those of the document's language.
  let entry = known.at(key)
  let others = entry.at("languages", default: (:))
  let language = lower(text.lang)
  let tag = if text.region == none { language } else { language + "-" + lower(text.region) }
  let forms = others.at(tag, default: others.at(language, default: entry))
  let (short, long) = (forms.short, forms.long)
  // An abbreviation has no long form: it is never spelled out.
  if form == "short" or long == "" { return (short,) }
  if form == "long" { return long.split(" ") }
  let plural = if form == "plural" { "s" } else { "" }
  if key in acronym-used.get() { return (short + plural,) }
  (long + plural).split(" ") + ("(" + short + plural + ")",)
}

// Says that an acronym was printed, so that the next is short.
#let acronym-printed(key, form) = if form == "auto" or form == "plural" {
  acronym-used.update(used => used + (key,))
}

// An acronym. `form` is "auto" (long form at its first use, short after), "short",
// "long" or "plural". The mark tells `acronym-box` which it is.
#let acronym(key, form: "auto") = [#metadata((key, form))<decker-acronym>#context {
  acronym-pieces(key, form).join(" ")
  acronym-printed(key, form)
}]

// decker prints an acronym in a box, by whose label it finds it again on the page. A box is never cut at the end
// of a line, and the long form can be half a line: it is given a box for each word, the last with the label, the
// others with that label and a number. In the source that is exported, the box has no label.
#let acronym-box(it) = {
  if it.body == none or not it.body.has("children") { return it }
  let mark = it.body.children.at(0, default: none)
  if mark == none or mark.func() != metadata or mark.at("label", default: none) != <decker-acronym> { return it }
  let (key, form) = mark.value
  context {
    let pieces = acronym-pieces(key, form)
    if pieces.len() == 1 { return it }
    let last = pieces.pop()
    if it.has("label") {
      for (rank, piece) in pieces.enumerate() { [#box(piece)#label(str(it.label) + "." + str(rank)) ] }
      [#box(last)#it.label]
    } else {
      for piece in pieces { [#box(piece) ] }
      box(last)
    }
    acronym-printed(key, form)
  }
}

// A note printed with the others at the end rather than at the foot of the page. `apart` is the number of a
// note in a solution, which is not counted with the others.
#let endnote-count = counter("decker-endnote")
#let endnote(body, apart: none) = {
  if apart == none {
    endnote-count.step()
    context super(endnote-count.display(setup.get().layout.notes.numeral))
  } else { super(apart) }
  [#metadata((body: body, apart: apart))<decker-endnote>]
}

// The mark of a note alone, given its number, or its number as text for a note in a solution: what is printed while a paragraph is typed in,
// before the document is typeset again.
#let note-mark(number) = {
  h(0pt, weak: true)
  if type(number) == str { super(number) } else {
    context super(numbering(setup.get().layout.notes.numeral, number))
  }
}

// The notes kept for the end, printed where this is called.
#let endnotes() = context {
  let notes = query(<decker-endnote>)
  if notes.len() == 0 { return }
  let numeral = setup.get().layout.notes.numeral
  let count = among().at("notes", default: 0)
  heading(level: 1, numbering: none, setup.get().layout.words.notes)
  for note in notes {
    let mark = note.value.apart
    if mark == none { count += 1 }
    let printed = if mark == none { numbering(numeral, count) } else { mark }
    par(hanging-indent: 1.5em, first-line-indent: 0pt)[#super(printed) #note.value.body]
  }
}

// ---------------------------------------------------------------------------------------
// Blocks
// ---------------------------------------------------------------------------------------

// A block someone added or removed, while changes are tracked: a bar in the margin.
#let changed-block(color, body) = block(
  width: 100%,
  stroke: (left: 1.5pt + color),
  inset: (left: 6pt),
  outset: (left: 0pt),
  body,
)
#let inserted-block(body) = changed-block(inserted-color, body)
#let deleted-block(body) = changed-block(deleted-color, text(fill: deleted-color, strike(body)))

// A block Typst could not typeset, with what it said.
#let broken-block(message) = block(
  width: 100%,
  stroke: 0.5pt + problem-color,
  inset: 6pt,
  text(fill: problem-color, size: 0.9em, message),
)

// A number that is written, not counted: the numbers of the document wait to be updated
// (`write/held.rs`). `over` is what is printed over a heading, where it differs.
#let held(number, over: auto) = (..count) => if over != auto and count.pos().len() == 0 { over } else { number }

// Numbers written as the document says (`Pattern` in `decker-layout`): a pattern of Typst as it is, or
// one taken apart where Typst would read it otherwise, as the i of "Exercise 1". `trimmed` leaves out what
// is printed around the numbers, which a reference does not say.
#let numbers-by(pattern, trimmed: false, ..count) = {
  if type(pattern) != dictionary { return numbering(pattern, ..count) }
  let levels = pattern.levels
  let written = count.pos().enumerate().map(((depth, number)) => {
    let (before, numeral) = levels.at(depth, default: levels.last())
    let before = if depth >= levels.len() { pattern.joint } else if depth == 0 { "" } else { before }
    before + numbering(numeral, number)
  }).join()
  if trimmed { written } else { levels.first().first() + written + pattern.suffix }
}

// The same for an item of a list, whose number is printed without those above it.
#let item-number-by(pattern) = (..count) => {
  let depth = count.pos().len() - 1
  let numeral = pattern.levels.at(depth, default: pattern.levels.last()).last()
  pattern.levels.first().first() + numbering(numeral, count.pos().last()) + pattern.suffix
}

// The argument that gives a figure such a number; nothing when Typst counts. `false` is for one that a
// tracked change removes: it has no number.
#let held-number(number) = if number == none { (:) } else if number == false { (numbering: none) } else { (numbering: held(number)) }

// The number in the margin of an equation, as the layout has it: "(1)", "Eq. (1)".
#let equation-number(number) = {
  let look = look-of("equation")
  if look.word == "" and look.style == none and look.size == 1 { return number }
  let word = if look.word == auto { setup.get().layout.words.equation } else { look.word }
  let shown = (word, number).filter(part => part != "").join(sym.space.nobreak)
  text(size: look.size * 1em, in-style(look.style, shown))
}

// A displayed formula. `alt` says it in words, for a screen reader; `number` is its number
// when it is not counted.
#let equation(numbered: true, alt: none, number: none, name: none, body) = {
  // Made again with its number, and not under a rule: a label after it is then on the formula, and can be referred to.
  if type(number) == str {
    let said = if alt != none { (alt: alt) }
    let made = math.equation(block: true, numbering: (..count) => equation-number("(" + number + ")"), ..said, body.body)
    return if name == none { made } else [#made#name]
  }
  set math.equation(alt: alt) if alt != none
  set math.equation(numbering: none) if not numbered or number == false
  if name == none { body } else [#body#name]
}

// The signs at which the equations of a row are lined up, when none has an `&`.
#let relations = ("=", "≠", "≔", "≡", "≈", "≃", "≅", "∼", "∝", "<", ">", "≤", "≥", "≪", "≫", "→", "∈")

// How far a formula goes on both sides of its `=`, over all of its lines. One without any is taken by its middle.
#let sides(formula) = {
  let width(pieces) = measure(math.equation(block: true, numbering: none, pieces.join())).width
  let pieces = formula.body.fields().at("children", default: (formula.body,))
  let (left, right) = (0pt, 0pt)
  for line in pieces.split(linebreak()) {
    let at = line.position(piece => piece == $&$.body)
    if at == none { at = line.position(piece => piece.fields().at("text", default: none) in relations) }
    if line.len() == 0 { continue }
    let whole = width(line)
    // The room before the `=` is counted on its left.
    let after = if at == none { whole / 2 } else { width(line.slice(at)) }
    (left, right) = (calc.max(left, whole - after), calc.max(right, after))
  }
  (left: left, right: right)
}

// A displayed formula lined up with those of the same `row`. `letter` is the one it has when the row shares a
// number, which the first took: `again` for the others. `name` is its label.
#let row-equation(
  row, first: true, last: true, letter: none, again: false,
  numbered: true, alt: none, number: none, name: none, body,
) = block(width: 100%, above: if first { 1.2em } else { 0.7em }, below: if last { 1em } else { 0.7em }, layout(room => {
  let own = sides(body)
  // Each says how wide it is, and all look at the widest.
  let mark = label("decker-row-" + row)
  [#metadata(own)#mark]
  let all = query(mark).map(one => one.value)
  let left = calc.max(own.left, ..all.map(one => one.left))
  let right = calc.max(own.right, ..all.map(one => one.right))
  // In the middle, but for the room of the numbers.
  let free = calc.max(0pt, room.width - left - right)
  let numbers = calc.min(4em.to-absolute(), free)
  let at-left = math.equation.number-align.x == std.left
  let start = calc.max(if at-left { numbers } else { 0pt }, calc.min(free / 2, free - if at-left { 0pt } else { numbers }))
  let counted = math.equation.numbering
  set math.equation(numbering: (..n) => {
    let whole = counted(..n)
    if letter == none { whole } else { whole.slice(0, -1) + letter + ")" }
  }) if type(counted) == function
  if again and numbered and number == none { counter(math.equation).update(n => n - 1) }
  let shown = [#equation(numbered: numbered, alt: alt, number: number, name: name, body)]
  // Typst puts a formula in the middle whatever is around it, unless a rule says otherwise.
  show math.equation.where(block: true): set align(if at-left { std.right } else { std.left })
  if at-left {
    pad(right: calc.max(0pt, room.width - start - left - own.right), shown)
  } else {
    pad(left: start + left - own.left, shown)
  }
}))

// How wide a piece of a formula is at the most, in sizes of its letters, counted from its signs and never
// measured: laying a formula out to know it takes a hundred times longer. Infinite for what may
// print anything, such as a `context`.
#let at-most(piece) = {
  let kind = type(piece)
  if kind == str { return piece.len() * 1.0 }
  if kind == array { return piece.map(at-most).sum(default: 0.0) }
  if kind == length { return piece.em + piece.abs / 8pt }
  if kind != content { return 0.0 }
  if piece == [ ] { return 0.3 }
  let fields = piece.fields()
  // A sign has room on both sides; a word has none.
  if "text" in fields and type(fields.text) == str { return calc.max(1.4, at-most(fields.text)) }
  if "num" in fields and "denom" in fields { return 0.5 + calc.max(at-most(fields.num), at-most(fields.denom)) }
  if fields.len() == 0 { return if piece in ($&$.body, linebreak()) { 0.0 } else { calc.inf } }
  0.5 + at-most(fields.values())
}

// Prints a numbered formula `it` so that nothing of it is over its number, in a text `room` wide.
// Typst centers the formula whatever its width. As in LaTeX, one too wide for that leaves the center,
// and one with no room beside its number at all has it on a line of its own, below.
#let clear-of-number(it, room) = {
  let formula = math.equation(block: true, numbering: none, alt: it.alt, it.body)
  let width = measure(formula).width
  // Most formulas are far from their number, which is then not worked out.
  if width < room - 10em.to-absolute() { return it }
  let number = counter(math.equation).display(it.numbering)
  // The room Typst leaves between the two.
  let taken = measure(number).width + 0.5em.to-absolute()
  if width <= room - 2 * taken { return it }
  let at-left = it.number-align.x == left
  if width <= room - taken {
    // One that is not in the middle stays where it was put.
    if align.alignment.x in (left, right) { return it }
    // As far from the edge as from the number.
    let shift = (room - taken - width) / 2
    return if at-left { pad(right: shift, align(right, it)) } else { pad(left: shift, align(left, it)) }
  }
  formula
  block(width: 100%, above: 0.65em, align(if at-left { left } else { right }, number))
}

// A picture, with what is cut off its edges (`crop`: left, bottom, right, top, in points
// of the picture's natural size).
#let picture(source, width: auto, alt: none, crop: none) = {
  if crop == none { return image(source, width: width, alt: alt) }
  // The natural size is measured, then the picture is moved behind a window of what is
  // left of it.
  layout(available => {
    let natural = measure(image(source))
    let kept-width = natural.width - crop.left - crop.right
    let kept-height = natural.height - crop.top - crop.bottom
    if kept-width <= 0pt or kept-height <= 0pt { return image(source, width: width, alt: alt) }
    let shown = if width == auto { calc.min(kept-width, available.width) } else if type(width) == ratio {
      width * available.width
    } else { width }
    let scale = shown / kept-width
    box(width: shown, height: kept-height * scale, clip: true, move(
      dx: -crop.left * scale,
      dy: -crop.top * scale,
      image(source, width: natural.width * scale, alt: alt),
    ))
  })
}

// The number of a panel in a reference: that of its figure, and its letter (`2b`).
#let panel-number(index) = {
  let figures = figure.where(kind: image)
  let whole = query(figures.before(here())).last()
  numbering(whole.numbering, ..counter(figures).get()) + numbering("a", index + 1)
}

// The credit of a picture: a line that leads to `address` when there is one, in the color of the
// text around it.
#let credit-line(words, address: none) = if address == none { words } else {
  context { let own = text.fill; link(address, text(fill: own, words)) }
}

// A picture with its credit under it, small, at its right end.
#let credited(picture, credit) = grid(row-gutter: 3pt, picture, align(right, text(
  size: 0.7em,
  top-edge: "ascender",
  bottom-edge: "descender",
  {
    set par(leading: 0.1em)
    credit
  },
)))

// The list of the credits of the pictures: `entries` are lines, one a credit.
#let picture-credits(entries) = context {
  heading(level: 1, numbering: none, setup.get().layout.words.credits)
  for entry in entries { par(hanging-indent: 1.5em, first-line-indent: 0pt, entry) }
}

// What is printed under a panel: its letter and its caption. A panel that has a label is a figure of its own kind,
// so that `@fig:tank-a` can refer to it.
#let panel-caption(index, panel) = {
  let mark = numbering("(a)", index + 1)
  let label-of = panel.at("label", default: none)
  let captioned = context {
    let look = look-of("panel")
    let shown = {
      set text(size: look.size * 1em)
      let own = { let layout = setup.get().layout; word-here(layout, "figure", layout.words.figure) }
      caption-head(look, own, mark)
      panel.at("caption", default: [])
    }
    // Centered, it is so by the row of pictures it is in.
    if look.align == "centered" { shown } else { caption-lines(look, shown) }
  }
  if label-of == none { return captioned }
  // Its words again as `alt`: PDF/UA wants a description of every figure, and it is one.
  let words = mark + " " + panel.at("words", default: "")
  [#figure(
    kind: "decker-panel",
    supplement: context { let layout = setup.get().layout; word-here(layout, "figure", layout.words.figure) },
    numbering: _ => panel-number(index),
    outlined: false,
    alt: words,
    captioned,
  )#label-of]
}

// Pictures side by side, their captions under them. Without `widths` they are alike, in one row. With `widths`, one
// list of shares for each row, a row narrower than the figure is in its middle.
#let panel-grid(pictures, panels, widths) = {
  let captions = panels.enumerate().map(((index, panel)) => panel-caption(index, panel))
  let gap = 1em
  let row(columns, first, count) = grid(
    columns: columns,
    column-gutter: gap,
    row-gutter: 0.5em,
    align: center + bottom,
    ..pictures.slice(first, first + count),
    ..captions.slice(first, first + count),
  )
  if widths == () { return row(pictures.len(), 0, pictures.len()) }
  let (first, rows) = (0, ())
  for shares in widths {
    // The gaps are taken from the panels, so that 40% and 60% fill the width.
    let columns = shares.map(share => share * (100% + gap) - gap)
    rows.push(align(center, row(columns, first, shares.len())))
    first += shares.len()
  }
  stack(spacing: 1em, ..rows)
}

// The place Typst floats something to, from the name decker gives it; `none` is where it is written. Only what
// floats can span the columns of a page: when it must and has no place, it is at the top.
#let float-place(place, spans) = {
  let named = (top: top, bottom: bottom, nearest: auto)
  if place != none { named.at(place) } else if spans { top }
}

// A figure on a page of its own. It floats, and is as high as the page: the text goes on before and after it.
#let own-page(body) = place(
  top + center,
  scope: "parent",
  float: true,
  clearance: 0pt,
  block(width: 100%, height: 100%, align(center + horizon, body)),
)

// A figure. `pictures` are contents (see `picture`); several are set side by side as
// panels (a), (b)… with their own captions and labels, `widths` wide. It spans the columns when `wide`, but
// stays in the text on a page of `one-column`, where it would float above the title. `place` is
// where it floats, see `float-place`.
#let figure-block(
  pictures,
  caption: none,
  width: auto,
  panels: (),
  widths: (),
  wide: false,
  one-column: false,
  place: none,
  number: none,
) = {
  let several = pictures.len() > 1
  let body = block(width: width, if several { panel-grid(pictures, panels, widths) } else { pictures.first() })
  let floats = float-place(place, wide and not one-column)
  figure(
    if floats == none { body } else { float-mark + body },
    caption: caption,
    kind: image,
    placement: floats,
    scope: if wide and not one-column { "parent" } else { "column" },
    ..held-number(number),
  )
}

// The cells of a table, each with its row: decker gives them so. An export gives them row by
// row, each cell a content or, merged, `(colspan: 2, body: [text])`.
#let cells-of(cells) = {
  if cells.all(cell => type(cell) == dictionary) { return cells }
  cells.enumerate().map(((row, line)) => line.map(cell => {
    (row: row, colspan: 1, rowspan: 1) + if type(cell) == dictionary { cell } else { (body: cell) }
  })).flatten()
}

// What no page may cut unless it is long. It stays with the caption under it, too.
#let whole-unless(long, body) = if long { body } else { block(breakable: false, sticky: true, body) }

// The smallest the text of a table is made to have it fit in the page.
#let smallest-in-table = 0.7

// The widths of the columns of a table that may be wider than the text (`room`), and the share of
// the size of the text it is printed in. Typst alone gives a column less than its longest word, which
// is then printed over the next column. `words` are the longest words of each column, `gaps` what is
// left at the sides of a cell. The titles in the first `header` rows stay on one line where the rest leaves
// them the room. The widths are `none` when the table fits as it is. Last comes what is left at the sides of a cell:
// less than `gaps` when this alone makes the table fit, each cell on one line.
#let fitting(cells, words, columns, header, gaps, room) = {
  // How wide each column would be on one line, and the least that holds its words.
  let (wanted, least) = ((0pt,) * columns, words.map(of => gaps + calc.max(0pt, ..of.map(word => measure(word).width))))
  // The column of a cell is the next one that no merged cell of the rows above goes down into: `free`
  // has the first row each column is free in.
  let (row, column, free) = (0, 0, (0,) * columns)
  let titled = least
  for cell in cells {
    if cell.row != row { (row, column) = (cell.row, 0) }
    while column < columns and free.at(column) > row { column += 1 }
    if column + cell.colspan > columns { continue }
    if cell.colspan == 1 {
      let width = gaps + measure(cell.body).width
      wanted.at(column) = calc.max(wanted.at(column), width)
      if row < header { titled.at(column) = calc.max(titled.at(column), width) }
    }
    for covered in range(column, column + cell.colspan) { free.at(covered) = row + cell.rowspan }
    column += cell.colspan
  }
  let all = wanted.sum()
  if all <= room { return (none, 1, gaps) }
  // A little more than what is missing: a sum rounded down would cut a line.
  let closer = (all - room) / columns + 0.05pt
  if closer <= gaps / 2 { return (wanted.map(width => width - closer), 1, gaps - closer) }
  if titled.sum() <= room { least = titled }
  let needed = least.sum()
  if needed <= room {
    // Each has its words, and what is left goes to those that would take more.
    let share = (room - needed) / calc.max(all - needed, 1pt)
    return (least.zip(wanted).map(((low, high)) => low + calc.max(high - low, 0pt) * share), 1, gaps)
  }
  (least.map(width => width / needed * 100%), calc.max(smallest-in-table, room / needed), gaps)
}

// The words of cells whose columns were made wide enough for them (`fitting`): none is cut, but for the
// long ones, whose half only was counted (`UNCUT` in `tables.rs`).
#let whole-words(body) = {
  let cut = text.hyphenate
  set text(hyphenate: false)
  show regex("\\p{L}{13,}"): set text(hyphenate: cut)
  body
}

// A table. `cells` are the cells in reading order, each `(body:, colspan:, rowspan:)`;
// `aligns` and `widths` are per column (a width is a share of the text's width, or
// `auto`); the first `header` rows are repeated when the table breaks. `words` are given for one that
// may be wider than the text: see `fitting`.
#let table-block(
  cells,
  columns: 1,
  aligns: (),
  widths: (),
  header: 0,
  caption: none,
  wide: false,
  one-column: false,
  place: none,
  captioned: true,
  grid-lines: false,
  long: false,
  words: (),
  number: none,
) = {
  let cells = cells-of(cells)
  let cell-of(cell) = table.cell(colspan: cell.colspan, rowspan: cell.rowspan, cell.body)
  let head = cells.filter(cell => cell.row < header).map(cell-of)
  let rest = cells.filter(cell => cell.row >= header).map(cell-of)
  let printed(widths, side: 0.7em) = table(
    inset: (x: side, y: 0.45em),
    columns: if widths.len() == columns { widths } else { columns },
    align: if aligns.len() == columns { aligns } else { left },
    stroke: if grid-lines { 0.5pt } else { none },
    // Without a grid, three rules: above, below the header, below.
    ..if grid-lines { () } else { (table.hline(stroke: 0.8pt),) },
    ..if head.len() > 0 { (table.header(..head),) } else { () },
    ..if grid-lines or head.len() == 0 { () } else { (table.hline(stroke: 0.5pt),) },
    ..rest,
    ..if grid-lines { () } else { (table.hline(stroke: 0.8pt),) },
  )
  let made = if words.len() != columns { printed(widths) } else {
    std.layout(room => {
      let (fitted, size, gaps) = fitting(cells, words, columns, header, 1.4em.to-absolute(), room.width)
      set text(size: size * 1em)
      // A smaller text has its sides smaller too: they are a share of its size.
      let side = if size < 1 { 0.7em } else { gaps / 2 }
      if fitted == none { printed(widths) } else { whole-words(printed(fitted, side: side)) }
    })
  }
  // The line of a cell is not filled up to its end: in so little room, that would leave holes.
  let made = whole-unless(long, { set par(justify: false); made })
  if not captioned { return made }
  // What floats is never cut.
  let floats = if long { none } else { float-place(place, wide and not one-column) }
  figure(
    if floats == none { made } else { float-mark + made },
    caption: caption,
    kind: table,
    placement: floats,
    scope: if wide and not one-column and not long { "parent" } else { "column" },
    ..held-number(number),
  )
}

// A listing of code, with its caption when it has one.
#let code-block(source, language: none, caption: none, captioned: false, long: false, number: none) = {
  let made = raw(source, block: true, lang: language)
  if not captioned { return made }
  // In a figure, things are centered: code keeps its left edge.
  let made = whole-unless(long, block(width: 100%, align(left, made)))
  figure(made, caption: caption, kind: raw, ..held-number(number))
}

// A theorem, a lemma, a definition… or a proof. `title` is the word printed ("Theorem"),
// `name` what follows its number in brackets.
#let theorem-block(kind: "theorem", title: "Theorem", name: none, number: none, body) = {
  if kind == "proof" {
    return block(width: 100%, {
      context caption-head(look-of(kind), title, none)
      body
      h(1fr)
      // Few fonts of text have this sign: the one of formulas is named, or the sign would be of
      // whatever font each machine finds first.
      text(font: "New Computer Modern Math", sym.qed)
    })
  }
  // For the teacher: upright, since a solution is long and full of formulas.
  if kind == "solution" {
    // The bar on its left says where it ends.
    let bar = (left: 1.5pt + luma(190))
    return block(width: 100%, breakable: true, stroke: bar, inset: (left: 0.8em, y: 0.2em), {
      context caption-head(look-of(kind), title, none, name: name)
      body
    })
  }
  let numbered = kind not in ("remark", "example")
  // Counted by Typst, its number is as the rule on figures in `document` says.
  let how = if type(number) == str { (numbering: held(number)) } else if number == none and numbered { (:) } else { (numbering: none) }
  figure(
    kind: "decker-" + kind,
    supplement: title,
    ..how,
    outlined: false,
    // The name travels as the caption; the rule in `document` lays all of it out.
    caption: name,
    body,
  )
}

// How a theorem is printed (called by the rule on figures in `document`).
#let theorem-shown(it) = {
  let words-of-text = setup.get().layout.text
  let usual = words-of-text.paragraph-spacing
  // As around a list: see `apart` in `document`.
  set par(spacing: calc.max(usual, words-of-text.leading + 0.4) * 1em)
  block(width: 100%, breakable: true, {
    set par(spacing: usual * 1em)
    set align(start)
    let number = if it.numbering != none { it.counter.display(it.numbering) }
    caption-head(look-of(key-of(it.kind)), it.supplement, number, name: if it.caption != none { it.caption.body })
    emph(it.body)
  })
}

// A quotation set off from the text.
#let quote-block(body) = quote(block: true, body)

// The parts of a letter, by the names of their styles, with the space above and below each. The room above a
// signature is to sign in.
#let letter-parts = (
  sender: (0em, 2em),
  recipient: (2em, 2em),
  place-date: (2em, 2em),
  signature: (4.5em, 2em),
  enclosures: (2em, 1em),
)

// A part of a letter. In French the recipient, the date and the signature are on the right half of the page.
#let letter-part(name, body) = {
  let words = setup.get().layout.words
  let (above, below) = letter-parts.at(name)
  // A paragraph is a line of the address: they are as close as its lines.
  set par(justify: false, first-line-indent: 0pt, spacing: par.leading)
  let on-the-right = words.at-right and name in ("recipient", "place-date", "signature")
  let shown = if name == "enclosures" { text(size: 0.9em, words.enclosures + body) } else { body }
  block(width: 100%, above: above, below: below, breakable: false, pad(left: if on-the-right { 50% } else { 0% }, shown))
}

// A paragraph in a style of the document's own: the function of the definitions of that
// name, or else a paragraph set off by a rule on its left.
#let styled-block(name, body, defs: none) = {
  let style = style-function(defs, name)
  if style != none { return style(body) }
  let usual = block(
    width: 100%,
    stroke: (left: 2pt + luma(180)),
    inset: (left: 8pt, y: 4pt),
    body,
  )
  if name in letter-parts.keys() { context if setup.get().layout.page.letter { letter-part(name, body) } else { usual } } else { usual }
}

// The subject line of a letter: the title of the document, as large as the text.
#let subject() = context {
  let (layout, meta) = setup.get()
  if meta.title != none { block(above: 2em, below: 2em, par(first-line-indent: 0pt, strong(layout.words.subject + meta.title))) }
}

// A question with the space for its answer, on one page. Only what is longer than a page, `most`, is cut.
#let keep(most, body) = std.layout(room => {
  block(width: 100%, inset: (bottom: 1em), breakable: measure(width: room.width, body).height > most, body)
})

// Words that stay on the page of what follows them: the space for an answer, a figure, the list they introduce.
#let with-next(body) = context block(width: 100%, sticky: true, above: par.spacing, below: par.spacing, body)

// The space for an answer: ruled lines (`rows` of them, `pitch` apart), squared paper, a frame, or white paper of a
// height. `points` are those of the question, in words, or `none`; `long` says that the space is longer than a page.
// `beside`: they go on the empty line above, that of the number of the question. `name` is the label that tells
// the block on the pages.
#let answer-space(form, height: 0pt, rows: 0, pitch: 0pt, points: none, beside: false, long: false, name: none) = {
  let named(body) = if name == none { body } else [#body#name]
  let ink = 0.4pt + luma(150)
  let space = if form == "lines" {
    for row in range(rows) { place(top + left, dy: (row + 1) * pitch, line(length: 100%, stroke: ink)) }
  } else if form == "squares" {
    std.layout(room => {
      let across = calc.max(1, calc.floor(room.width / pitch))
      for row in range(rows + 1) { place(top + left, dy: row * pitch, line(length: across * pitch, stroke: ink)) }
      for column in range(across + 1) { place(top + left, dx: column * pitch, line(angle: 90deg, length: height, stroke: ink)) }
    })
  }
  let said = if points == none { none } else if beside {
    context block(width: 100%, sticky: true, above: par.spacing, below: 0.2em, place(end + top, dy: -par.spacing - 0.66em, named(box(points))))
  } else { block(width: 100%, sticky: true, above: 0.65em, below: 0.6em, align(end, named(box(points)))) }
  if form == "none" { return said }
  said
  // Longer than a page, it is cut between two lines.
  if long and form == "lines" {
    for row in range(rows) { named(block(width: 100%, height: pitch, spacing: 0pt, stroke: (bottom: ink))) }
  } else {
    let drawn = pdf.artifact(space)
    let edge = if form == "box" { 0.6pt + luma(90) }
    named(block(width: 100%, height: height, breakable: false, stroke: edge, drawn))
  }
}

// A page turned sideways for a wide table or figure.
#let landscape(body) = page(flipped: true, body)

// An entry of a list of figures or tables, with the page the figure is printed on (`printed-at`).
#let entry-shown(it) = {
  let place = printed-at(it.element)
  if place == it.element.location() { return it }
  let pattern = place.page-numbering()
  let page = numbering(if pattern == none { "1" } else { pattern }, ..counter(page).at(place))
  link(place, it.indented(it.prefix(), [#it.body() #box(width: 1fr, it.fill) #sym.wj#page]))
}

// The lists a document builds from itself.
#let listing(kind) = context {
  let words = setup.get().layout.words
  // What a list shows of a heading or a caption is a copy of it: it is marked as one,
  // so that a click on it is not taken for a click in the text copied.
  // The chapters stand out in the contents. The entry itself is only styled: put in anything more
  // (`strong(it)`), it is no entry any more for PDF/UA, which then refuses the document.
  let chapters = kind == "contents" and setup.get().layout.headings.chapters
  show outline.entry: it => [#block(..if chapters and it.level == 1 { (above: 1.1em) }, entry-shown(it))<decker-copy>]
  if kind == "contents" {
    show outline.entry.where(level: 1): set text(weight: "bold") if chapters
    outline(title: words.contents)
  }
  else if kind == "figures" { outline(title: words.figures, target: figure.where(kind: image)) }
  else if kind == "tables" { outline(title: words.tables, target: figure.where(kind: table)) }
  else if kind == "listings" { outline(title: words.listings, target: figure.where(kind: raw)) }
  else if kind == "notes" { endnotes() }
  else if kind == "index" {
    let marks = query(<decker-index>)
    if marks.len() == 0 { return }
    heading(level: 1, numbering: none, words.index)
    // The pages of each entry, entries in alphabetical order.
    let entries = (:)
    for mark in marks {
      let key = mark.value.join(", ")
      let at = str(counter(page).at(mark.location()).first())
      let pages = entries.at(key, default: ())
      if at not in pages { entries.insert(key, pages + (at,)) }
    }
    for key in entries.keys().sorted(key: lower) {
      par(hanging-indent: 1.5em, first-line-indent: 0pt)[#key, #entries.at(key).join(", ")]
    }
  }
}

// Whether the place is in the appendices, for the numbers that name their section.
#let in-appendix = state("decker-appendix", false)

// How the headings look among the appendices. A chapter typeset apart (`parts/cut.rs`) is given
// this rule and `in-main-matter`: what the rules below count was counted already.
// `pattern` ends with a dot when the numbers of the sections do.
#let among-appendices(body, pattern: "A.1") = {
  set heading(numbering: pattern, supplement: context { let layout = setup.get().layout; word-here(layout, "appendix", layout.words.appendix) })
  body
}

// The appendices start here: sections are lettered from A.
#let appendices(body, pattern: "A.1") = {
  counter(heading).update(0)
  in-appendix.update(true)
  among-appendices(body, pattern: pattern)
}

// How the pages of the main matter are numbered.
#let in-main-matter(body) = {
  set page(numbering: "1")
  body
}

// The page a chapter starts on. In a document printed on both sides (`odd`) it is a page on
// the right, after a blank one when needed: nothing at all is printed on that one.
#let chapter-page(odd: false) = {
  if not odd { return pagebreak(weak: true) }
  set page(header: none, footer: none, background: none)
  pagebreak(weak: true, to: "odd")
}

// The main matter starts here, after front matter with pages numbered i, ii, iii: a new
// page, numbered 1.
#let main-matter(odd: false, body) = {
  if odd { chapter-page(odd: true) }
  show: in-main-matter
  counter(page).update(1)
  body
}

// ---------------------------------------------------------------------------------------
// The page: running heads, the title block
// ---------------------------------------------------------------------------------------

// Names as a sentence, with the word of the document's language before the last: "A",
// "A and B", "A, B and C".
#let name-list(names, and-word) = {
  if names.len() <= 1 { return names.join() }
  names.slice(0, -1).join(", ") + " " + and-word + " " + names.last()
}

// The title of the heading of a level that a page is in: the last one before the end of the page. A page of
// a chapter that has no section yet has the title of the chapter.
#let head-title(level, numbered, words) = {
  // The headings of a level up to this page, after a place.
  let until-here(level, after: none) = {
    let found = heading.where(level: level)
    query(if after == none { found } else { found.after(after) }).filter(found => found.location().page() <= here().page())
  }
  let title = none
  for level in range(1, level + 1) {
    // Under this one only: the section of a chapter before is not this page's.
    let found = until-here(level, after: if title != none { title.location() })
    if found.len() > 0 { title = found.last() }
  }
  if title == none { return }
  // A copy of the title, marked as one (see `listing`).
  [#box({
    if numbered and title.numbering != none {
      if title.level == 1 and setup.get().layout.headings.chapters {
        let others = setup.get().layout.at("other-words", default: (:))
        // Said in the language of the chapter, which it notes on its first page.
        let language = if others.len() == 0 { none } else { query(selector(<decker-chapter-language>).after(title.location())).at(0, default: none) }
        let words = if language == none { words } else { others.at(language.value, default: words) }
        [#if in-appendix.at(title.location()) { words.appendix } else { words.chapter } ]
      }
      let number = numbering(title.numbering, ..counter(heading).at(title.location()))
      // One dot after it, whether its pattern has one or not.
      if type(number) == str { number.trim(".", at: end) } else { number }
      [. ]
    }
    title.body
  })<decker-copy>]
}

// One piece of a running head: words, or a field (`(field: "page")`).
#let head-piece(piece, meta, words) = {
  if type(piece) == str { return piece }
  // In a comparison: what the head was, and what it is.
  for (name, mark) in (deleted: deleted, inserted: inserted) {
    if name in piece { return mark(piece.at(name).map(one => head-piece(one, meta, words)).join()) }
  }
  let field = piece.field
  if field == "title" { meta.title }
  else if field == "authors" { name-list(meta.authors.map(author => author.name), words.and) }
  else if field == "page" { context counter(page).display() }
  else if field == "pages" { context str(among().at("pages", default: counter(page).final().first())) }
  else if field == "date" { meta.date }
  else if field == "heading" { context head-title(piece.level, piece.numbered, words) }
}

// A running head or foot: what is at the left, in the center and at the right.
#let running(heads, meta, words) = {
  if heads.left.len() + heads.center.len() + heads.right.len() == 0 { return none }
  let side(pieces) = pieces.map(piece => head-piece(piece, meta, words)).join()
  // With nothing in the center, a long title has the room that a page number, or nothing, leaves it.
  let is-short(pieces) = pieces.all(piece => type(piece) == str or piece.field in ("page", "pages"))
  set text(size: 0.85em, hyphenate: false)
  set par(justify: false)
  let (left-side, right-side) = (side(heads.left), side(heads.right))
  std.layout(room => {
    let columns = if heads.center.len() > 0 { (1fr, auto, 1fr) } else if is-short(heads.left) != is-short(heads.right) {
      if is-short(heads.left) { (auto, auto, 1fr) } else { (1fr, auto, auto) }
    } else {
      // Two titles: the shorter has the room it needs when that is less than half, the other all the rest.
      let (left-width, right-width) = (measure(left-side).width, measure(right-side).width)
      if calc.min(left-width, right-width) > room.width / 2 { (1fr, auto, 1fr) }
      else if left-width < right-width { (auto, auto, 1fr) } else { (1fr, auto, auto) }
    }
    grid(
      columns: columns,
      column-gutter: 0.8em,
      align: (left, center, right),
      left-side, side(heads.center), right-side,
    )
  })
}

// The head of a page: that of the pages on the left is another, printed on both sides of the sheet.
#let running-head(layout, meta, words) = {
  let on-left = layout.page.two-sided and calc.even(here().page())
  let head = running(if on-left { layout.left-header } else { layout.header }, meta, words)
  if head == none { return }
  if layout.header-italic { head = emph(head) }
  if layout.header-rule { block(width: 100%, inset: (bottom: 0.35em), stroke: (bottom: 0.4pt), head) } else { head }
}

// The foot of a page. Printed on both sides of the sheet, left and right change over on even pages, which are on
// the left of the open book: what is at the outer edge stays there.
#let running-foot(layout, meta, words) = {
  let foot = layout.footer
  if layout.page.two-sided and calc.even(here().page()) { foot = (left: foot.right, center: foot.center, right: foot.left) }
  running(foot, meta, words)
}

// A centered title of several lines, in lines about as long as one another: no word is alone on the last one.
#let balanced(title) = std.layout(room => {
  let height(width) = measure(width: width, title).height
  let most = height(room.width)
  if measure(title).width <= room.width { return title }
  // The narrowest width in which it takes no more lines.
  let (narrow, wide) = (room.width / 2, room.width)
  for _ in range(7) {
    let middle = (narrow + wide) / 2
    if height(middle) > most { narrow = middle } else { wide = middle }
  }
  block(width: wide, title)
})

// Whether there is something to print as a title block.
#let has-title-block(meta) = meta.title != none or meta.authors.len() > 0 or meta.abstract != none

// The title block: title, authors with their institutions, date, abstract, keywords.
#let title-block(meta, layout) = {
  let words = layout.words
  let has-title = meta.title != none
  // That of a letter is further down, under the sender and the recipient (`subject`).
  if not has-title-block(meta) or layout.page.letter { return }
  // Alone on its page, it is a third of the way down, as on the cover of a report.
  let alone = layout.page.title-page and layout.page.columns == 1
  if alone { v(1fr) }
  // In columns, the title block goes across all of them. Where figures move to the top of the page, it
  // floats there before them: a figure of the first page would be above it.
  let floats = layout.page.columns > 1 or layout.at("floating", default: false) and not layout.page.title-page
  let across(body) = if floats { place(top + center, scope: "parent", float: true, clearance: if layout.page.columns > 1 { 1.5em } else { 2em }, body)
  } else { body }
  across(block(width: 100%, below: 2em, {
    set align(center)
    set par(first-line-indent: 0pt, justify: false)
    if has-title {
      // A title is never cut at the end of a line.
      block(below: 1.4em, text(size: if alone { 2.2em } else { 1.7em }, weight: "bold", hyphenate: false, balanced(par(leading: 0.5em, meta.title))))
    }
    // Of a comparison: the names alone, those that came and those that went marked.
    if "shown-authors" in meta { block(below: 0.8em, meta.shown-authors.join(", ")) } else if meta.authors.len() > 0 {
      // Institutions are numbered only when there are several.
      let numbered = meta.affiliations.len() > 1
      block(below: 0.8em, meta.authors.map(author => {
        author.name
        if numbered and author.affiliations.len() > 0 { super(author.affiliations.map(str).join(",")) }
        if author.corresponding and author.email != "" {
          footnote(numbering: "*", link("mailto:" + author.email, author.email))
          // A star is not a number: the first note of the text is still 1.
          counter(footnote).update(number => number - 1)
        }
      }).join(", "))
      if meta.affiliations.len() > 0 {
        block(below: 0.8em, text(size: 0.9em, style: "italic", meta.affiliations.enumerate().map(((index, name)) => {
          if numbered { super(str(index + 1)) }
          name
        }).join(linebreak())))
      }
    }
    if meta.date != "" { block(below: 0.8em, meta.date) }
    if meta.abstract != none {
      block(width: 85%, above: 1.6em, {
        set align(start)
        set par(justify: true)
        set text(size: 0.95em)
        [*#words.abstract.* ]
        meta.abstract
        if meta.at("shown-keywords", default: meta.keywords).len() > 0 {
          parbreak()
          // French has a space before a colon.
          let colon = if lower(meta.language).starts-with("fr") { [~:] } else { [:] }
          set par(spacing: calc.max(layout.text.paragraph-spacing, 0.9) * 1em)
          [*#words.keywords#colon* #meta.at("shown-keywords", default: meta.keywords).join(", ")]
        }
      })
    }
  }))
  if alone { v(2fr) }
  if layout.page.title-page { pagebreak() }
}

// ---------------------------------------------------------------------------------------
// The document
// ---------------------------------------------------------------------------------------

// Sets up the page, the text and the numbering, prints the title block, then the body.
// `among` is what a chapter typeset alone is told of the others: how many `notes` come before it,
// how many `lines` with a number, the `acronyms` they spell out, the number of the last of the `pages`.
#let document(layout: (:), meta: (:), acronyms: (:), own-template: false, among: (:), body) = {
  setup.update((layout: layout, meta: meta, acronyms: acronyms, among: among))
  if "acronyms" in among { acronym-used.update(among.acronyms) }
  show box: it => if acronyms.len() == 0 { it } else { acronym-box(it) }
  let (page: sheet, text: words-of-text, headings, numbering: numbers, words) = layout

  set std.document(
    title: meta.title,
    author: meta.authors.map(author => author.name),
    keywords: meta.keywords,
  )
  set page(
    width: sheet.width,
    height: sheet.height,
    margin: (
      top: sheet.top,
      bottom: sheet.bottom,
      ..if sheet.two-sided { (inside: sheet.left, outside: sheet.right) } else { (left: sheet.left, right: sheet.right) },
    ),
    columns: sheet.columns,
    numbering: if layout.numbering.roman-front-matter { "i" } else { "1" },
    // The first page has no running head unless it is asked for, nor has the one a chapter starts on: the title is there.
    header: context {
      let opens(title) = title.location().page() == here().page()
      if (layout.header-on-first or counter(page).get().first() > 1) and not (headings.chapters and query(heading.where(level: 1)).any(opens)) {
        running-head(layout, meta, words)
      }
    },
    // The page of the title alone has no number.
    footer: context if not (sheet.title-page and not own-template and has-title-block(meta) and here().page() == 1) {
      running-foot(layout, meta, words)
    },
    background: if sheet.watermark != "" {
      rotate(-45deg, text(size: 72pt, fill: luma(225), weight: "bold", sheet.watermark))
    },
  )
  set columns(gutter: sheet.gutter)

  set text(size: words-of-text.size, lang: meta.language, region: meta.at("region", default: none), hyphenate: words-of-text.hyphenate)
  set text(font: words-of-text.fonts) if words-of-text.fonts.len() > 0
  // All the letters of a line are said to be as high in a language written from the right: those of Arabic are higher
  // than the sign or the number of a point of a list, which would stand above its line.
  set text(top-edge: 0.75em) if lower(meta.language).split("-").first() in ("ar", "ckb", "dv", "fa", "he", "ps", "ug", "ur", "yi")
  set par(
    justify: words-of-text.justify,
    leading: words-of-text.leading * 1em,
    spacing: words-of-text.paragraph-spacing * 1em,
    first-line-indent: words-of-text.indent,
  )
  // Typst has no counter of the lines to start from another number.
  let lines-before = among.at("lines", default: 0)
  set par.line(numbering: if lines-before == 0 { "1" } else { number => str(lines-before + number) }) if words-of-text.line-numbers

  let word(name) = word-here(layout, name, words.at(name))
  // The language of a chapter, for the word of its number at the head of its pages (`head-title`).
  let in-language = if layout.at("other-words", default: (:)).len() == 0 { [] } else { context [#metadata(text.lang)<decker-chapter-language>] }
  // Headings. A reference to one says what it is with the words of the Word file.
  let counted = if type(headings.numbering) == dictionary { (..count) => numbers-by(headings.numbering, ..count) } else { headings.numbering }
  set heading(
    numbering: counted,
    // `heading(level: 1)` has its level here already, `= Theory` its depth only. The titles of
    // lists, which nothing refers to, may have neither yet.
    supplement: it => {
      let level = it.at("level", default: auto)
      if level == auto { level = it.at("depth", default: 0) }
      if headings.word != none { headings.word } else if headings.chapters and level == 1 { word("chapter") } else { word("section") }
    },
  )
  // The number over a heading: all its levels, or its own only (`A.` in section II).
  let heading-number(it) = if type(it.numbering) == function and it.numbering != counted { (it.numbering)() } else if headings.own-numbers.len() > 0 and not in-appendix.get() {
    numbers-by(headings.own-numbers.at(it.level - 1, default: headings.own-numbers.last()), counter(heading).get().last())
  } else { counter(heading).display(it.numbering) }
  show heading: it => {
    let size = headings.sizes.at(calc.min(it.level, headings.sizes.len()) - 1)
    set text(size: size, weight: if headings.bold { "bold" } else { "regular" })
    set text(font: headings.fonts) if headings.fonts.len() > 0
    // The title of a chapter is alone at the top of its page: the text starts further down.
    set block(above: headings.above, below: headings.below * if headings.chapters and it.level == 1 { 3 } else { 1 })
    // The page a chapter starts on is asked for in the source, before the chapter
    // (`write/mod.rs`): Typst refuses a page that starts inside a box.
    if headings.chapters and it.level == 1 and it.numbering != none {
      block(below: 0.8em, text(size: size * 0.7, [#if in-appendix.get() [#word("appendix") ] else if headings.word == none [#word("chapter") ]#heading-number(it)#in-language]))
      block(it.body)
    } else if it.numbering != none {
      // The number stands clear of the title, whose next lines start under its first.
      let number = [#heading-number(it)#h(0.6em)]
      block(par(justify: false, first-line-indent: 0pt, hanging-indent: measure(number).width, number + it.body))
    } else { it }
  }

  // A reference says the number alone, which Typst can only do with a pattern of its own.
  show ref: it => {
    let section = it.element
    if type(counted) != function or section == none or section.func() != heading or section.numbering != counted or it.form == "page" { return it }
    let place = section.location()
    let number = numbers-by(headings.numbering, trimmed: true, ..counter(heading).at(place))
    let word = if it.supplement == auto { section.supplement } else if type(it.supplement) == function { (it.supplement)(section) } else { it.supplement }
    link(place, if word == none or word == [] { number } else [#word~#number])
  }

  // Numbers that start again in each section: `1.3` is the third of section 1, `A.3` that of
  // appendix A. `before` is what is printed before the section.
  let by-section(pattern, before: "") = (..numbers) => {
    let section = numbering(if in-appendix.get() { "A" } else { "1" }, counter(heading).get().first())
    before + section + "." + numbering(pattern, ..numbers)
  }
  show heading.where(level: 1): it => {
    // A heading without a number starts no section: the numbers go on, or two formulas
    // would have the same.
    if it.numbering == none { return it }
    if numbers.equations-by-section { counter(math.equation).update(0) }
    if numbers.figures-by-section {
      counter(figure.where(kind: image)).update(0)
      counter(figure.where(kind: table)).update(0)
      counter(figure.where(kind: raw)).update(0)
      for kind in numbers.theorems { counter(figure.where(kind: "decker-" + kind)).update(0) }
    }
    it
  }
  // A function in both cases: of a pattern, a reference drops the brackets, and the text would
  // say Equation 3 of what the page numbers (3).
  let plain-number = if numbers.equations-by-section { by-section("1)", before: "(") } else { number => "(" + str(number) + ")" }
  let margin = layout.captions.equation
  let as-it-is = margin.word == "" and margin.style == none and margin.size == 1
  set math.equation(
    numbering: if as-it-is { plain-number } else { (..count) => equation-number(plain-number(..count)) },
    number-align: if numbers.equations-left { left } else { right },
    supplement: word("equation"),
  )
  // The number alone has no brackets: the text around it writes its own, as with `\ref` in LaTeX.
  show ref.where(supplement: none): it => {
    let formula = it.element
    if formula == none or formula.func() != math.equation or formula.numbering == none { return it }
    show regex("[()]"): none
    it
  }
  // `at`: a file exported before this option has no such fonts.
  show math.equation: set text(font: (..layout.text.at("math-fonts", default: ()), formulas))
  // A displayed formula keeps its distance from the text, as LaTeX's
  // `\abovedisplayskip` (one size of the text) does. Typst measures from the baseline
  // of the line above, LaTeX from the bottom of its letters: a fifth more above.
  show math.equation.where(block: true): set block(above: 1.2em, below: 1em)
  // Only a formula that may come near its number is measured. A column is some ten sizes narrower in a
  // list or a quotation, and the numbers take some.
  let column = (sheet.width - sheet.left - sheet.right - (sheet.columns - 1) * sheet.gutter) / sheet.columns
  let far = column / words-of-text.size - 12
  show math.equation.where(block: true): it => if it.numbering == none or at-most(it.body) < far { it } else {
    std.layout(room => clear-of-number(it, room.width))
  }

  // Figures, tables and listings.
  let table-pattern = if numbers.roman-tables { "I" } else { "1" }
  set figure(numbering: if numbers.figures-by-section { by-section("1") } else { "1" })
  show figure.where(kind: image): set figure(supplement: word("figure"))
  show figure.where(kind: table): set figure(
    supplement: word("table"),
    numbering: if numbers.figures-by-section { by-section(table-pattern) } else { table-pattern },
  )
  show figure.where(kind: image): set figure.caption(position: if layout.captions.figure.above { top } else { bottom })
  show figure.where(kind: table): set figure.caption(position: if layout.captions.table.above { top } else { bottom })
  show figure.where(kind: raw): set figure.caption(position: if layout.captions.listing.above { top } else { bottom })
  show figure.where(kind: raw): set figure(supplement: word("listing"))
  show figure.where(kind: "decker-panel"): it => it.body
  // A figure or a table set in the text is apart from it, as LaTeX's `\intextsep`
  // (12 pt at 10 pt) sets it.
  show figure.where(kind: image): set block(spacing: 1.4em)
  show figure.where(kind: table): set block(spacing: 1.4em)
  show figure.where(kind: raw): set block(spacing: 1.4em)
  // Typst keeps a figure on one page, and prints what is too long for it over the foot.
  show figure.where(kind: table): set block(breakable: true)
  show figure.where(kind: raw): set block(breakable: true)
  // Where a figure spans the columns, it shortens them, and Typst cuts the frame of a block higher
  // than what is left instead of moving it: it would be printed over the foot. A block whose height
  // is said moves. Not a table of more than half a page, which is to break.
  show figure.where(placement: none): it => {
    if not layout.at("spanned", default: false) or it.kind not in (image, table, raw) { return it }
    set block(breakable: true)
    std.layout(room => {
      let height = measure(it, width: room.width).height
      if it.kind != image and height > (sheet.height - sheet.top - sheet.bottom) / 2 { return it }
      block(breakable: false, width: 100%, height: height, it)
    })
  }
  // Theorems are figures of a kind of their own, printed as paragraphs.
  show figure: it => if type(it.kind) == str and it.kind.starts-with("decker-") and it.kind != "decker-panel" {
    context theorem-shown(it)
  } else { it }

  set figure(gap: 0.8em)
  show figure.caption: it => block(sticky: it.position == top, context {
    let look = look-of(key-of(it.kind))
    let number = if it.numbering != none { it.counter.display(it.numbering) }
    caption-lines(look, {
      set text(size: look.size * 1em)
      caption-head(look, it.supplement, number)
      it.body
    })
  })
  // A quotation is seen to be one.
  show quote.where(block: true): set pad(x: 2em)
  show quote.where(block: true): set block(above: 1.2em, below: 1.2em)

  // Where paragraphs are told apart by their first line alone, what is not a paragraph still has some room around it.
  // Said of paragraphs and not of blocks: the distance under a heading stays that of the heading.
  let apart = words-of-text.leading + 0.4
  let is-tight = words-of-text.paragraph-spacing < apart
  show selector.or(list, enum): it => {
    if not is-tight { return it }
    // A list in another follows its item.
    show selector.or(list, enum): set par(spacing: words-of-text.paragraph-spacing * 1em)
    set par(spacing: apart * 1em)
    it
  }
  show raw.where(block: true): set par(spacing: apart * 1em) if is-tight

  set enum(numbering: layout.list-numbering) if type(layout.list-numbering) != dictionary
  set enum(numbering: item-number-by(layout.list-numbering), full: true) if type(layout.list-numbering) == dictionary
  set footnote(numbering: layout.notes.numeral)
  show raw: set text(font: mono)
  // Code stands on a pale ground, which holds its lines together.
  show raw.where(block: true): it => block(width: 100%, fill: luma(246), inset: (x: 0.9em, y: 0.8em), radius: 2pt, it)
  // An address is seen to be a link. What leads elsewhere in the document looks like the text around it, as the
  // references do.
  show link: it => { set text(fill: rgb("#0b57d0")) if type(it.dest) == str; it }

  // A template of the document's own sets the title block itself.
  if not own-template { title-block(meta, layout) }
  body
}
