# The layout in the source

You can set every option in the [layout panel](write/layout.md) by hand too, in `document.md`'s
[header](files.md#the-document-header). Python uses the same names, in [`doc.set_layout`](python.md#layout-and-authors).

```toml
[layout]
base = "Technical report"

[layout.page]
margins = { left = "30mm", right = "20mm" }

[layout.headings]
numbering = "Problem 1"

[layout.running]
header = { left = "Fluid mechanics", right = "{section}" }
footer = { left = "Midterm", center = "{page} / {pages}" }
```

`base` is a name from **Base layout**. Below it, write only what you want to change: everything else stays as the
base layout has it. If you misspell an option, decker keeps it, ignores it and tells you in **View, Problems**.

Lengths need a unit: `"25mm"`, `"2.5cm"`, `"11pt"` or `"1in"`. A choice is `true` or `false`.

## Page

These go under `[layout.page]`.

| Option | What it does |
|---|---|
| `width`, `height` | the paper size: `"210mm"` and `"297mm"` for A4 |
| `margins` | `{ top = "25mm", bottom = "25mm", left = "25mm", right = "25mm" }`; you can give only some of them |
| `columns` | how many columns of text |
| `gutter` | the space between two columns |
| `two_sided` | for printing on both sides: `left` becomes the inside margin |
| `title_page` | puts the title on a page of its own, without a number |
| `letter` | lays the document out as a [letter](write/layout.md#writing-a-letter), with the title as the subject line |
| `watermark` | a word printed in gray across each page, such as `"DRAFT"` |

## Text

These go under `[layout.text]`.

| Option | What it does |
|---|---|
| `font` | the font's name; empty for decker's own |
| `fallback` | fonts to try next, as a list: `["TeX Gyre Termes", "Libertinus Serif"]` |
| `math_font` | the font for formulas; empty for the one that goes with your text font |
| `size` | the text size |
| `leading` | the space between lines, compared with the text size: `0.65` is single spacing, `1.3` leaves room for remarks |
| `justify` | lines up the text on the right too |
| `hyphenate` | cuts long words at the end of a line |
| `indent` | how far a paragraph's first line starts to the right |
| `indent_first` | whether the first paragraph after a heading is indented too: `"auto"` (yes in French and Spanish), `"always"` or `"never"` |
| `paragraph_spacing` | the space between paragraphs, compared with the text size, or `"auto"` |
| `line_numbers` | numbers the lines in the margin, for reviewers |

## Headings

These go under `[layout.headings]`.

| Option | What it does |
|---|---|
| `font` | the headings' font; empty for the same as the text |
| `sizes` | the size at each level: `["14pt", "12pt", "11pt"]` |
| `bold` | prints headings in bold |
| `above`, `below` | the space around a heading |
| `numbered` | numbers the headings |
| `numbering` | how, by example: `"1.1"`, `"I.A.1"`, `"Exercise 1"` ([more about this](write/layout.md#changing-the-layout)) |
| `own_number_only` | prints "A." instead of "II.A." over a subsection |
| `chapters` | starts a new page at each level 1 heading, under "Chapter 1" |
| `keep_figure` | keeps a heading, its first words and the figure or table after them on one page |

## Headers and footers

These go under `[layout.running]`.

| Option | What it does |
|---|---|
| `header`, `footer` | `{ left = "…", center = "…", right = "…" }`; leave out the ones you don't need |
| `left_header` | the header on left-hand pages, when you print on two sides; empty to mirror `header` |
| `header_italic` | prints the header in italics |
| `header_rule` | draws a thin line under the header |
| `first_page_header` | prints the header on the first page too; decker normally leaves it out, because the title is there |
| `page_numbers` | puts the page number in the footer's center |

In a header or a footer, decker replaces these words:

| You type | You get |
|---|---|
| `{page}` | the page number |
| `{pages}` | how many pages there are |
| `{title}`, `{authors}`, `{date}` | what you entered for the document |
| `{chapter}`, `{section}`, `{subsection}` | the current chapter or section title |
| `{numbered chapter}`, `{numbered section}`, `{numbered subsection}` | the same with its number: "Chapter 2. The tides" |

If you put `{page}` at the left or the right, the number moves there. Text of your own in the center replaces the
number, unless it contains `{page}`.

## Numbers and lists

`[layout.numbering]` has choices for what's counted:

| Option | What it does |
|---|---|
| `equations_by_section` | numbers equations (2.1), (2.2)… in section 2 |
| `figures_by_section` | does the same for figures, tables, listings and theorems |
| `roman_tables` | numbers tables I, II, III… |
| `equations_left` | puts equation numbers on the left |
| `roman_front_matter` | numbers the pages i, ii, iii… before the first numbered section |

Lists and notes each have a `numbering`, which you write by example. `"(a)(i)"` gives (a), (b), and (i), (ii) inside
them:

```toml
[layout.lists]
numbering = "(a)(i)"

[layout.notes]
numbering = "*"
endnotes = true
```

`endnotes` prints the notes together at the end.

## Captions and cross-references

Set these once for the whole document, then again under `kinds` for anything that should differ:

```toml
[layout.captions]
label = "short"
separator = "en-dash"
style = "bold"
size = 0.9
align = "left"

[layout.captions.kinds.table]
name = "Board"
short_name = "Bd."
plural_name = "Boards"
position = "above"

[layout.references]
form = "short"
page = "no"
capitals = "sentence-start"
no_break = true
links = true

[layout.references.kinds.equation]
form = "parens"
```

The kinds are `figure`, `panel` (one picture in a figure that has several), `table`, `listing`, `equation`, `section`, `chapter`,
`appendix`, `theorem`, `lemma`, `definition`, `proof` and so on, and any you make up yourself. Each takes the options that
make sense for it: an equation has a `label`, but no `separator`.

Where an option is a choice between words, `"auto"` is one of them. For a kind, it means the same as the rest of the document.
For the whole document, decker then does what's usual in your language.

| In `[layout.captions]` | What it does |
|---|---|
| `label` | what a caption starts with: `"word"` (Figure 1), `"short"` (Fig. 1), `"number"` (1) or `"none"` |
| `separator` | what comes next: `"period"`, `"colon"`, `"en-dash"`, `"em-dash"`, `"space"` or `"line-break"` |
| `style` | how "Figure 1" looks: `"plain"`, `"bold"`, `"italic"`, `"small-caps"` or `"capitals"` |
| `size` | how large captions are, compared with the text; for a kind, 0 means the same as the others |
| `position` | `"above"` or `"below"`; by itself, a table has its caption above and a figure below |
| `align` | `"one-line"` (centered, or justified if it takes several lines), `"centered"`, `"left"` or `"justified"` |
| `kinds` | what differs for some kinds |
| `name`, `short_name` | for a kind: your own word, and its short form |
| `plural_name`, `short_plural_name` | the same for several, as in "Boards 1 and 2"; without them, decker repeats your word |

| In `[layout.references]` | What it does |
|---|---|
| `form` | what a cross-reference prints: `"full"` (Figure 1), `"short"` (Fig. 1), `"number"` (1), `"parens"` ((1)) or `"title"` (a section's title) |
| `page` | adds the page, as in "Figure 1 on page 12": `"yes"` or `"no"` |
| `capitals` | `"always"` for "see Figure 1", `"sentence-start"` for "see figure 1" |
| `no_break` | keeps the word and its number on one line |
| `links` | makes cross-references clickable in the PDF |
| `kinds` | what differs for some kinds |

## Figures, tables and citations

```toml
[layout.tables]
grid = true

[layout.figures]
top = true

[layout.symbols]
links = true
order = "alphabetical"
title = "Nomenclature"

[layout.citations]
style = "apa"
```

| Option | What it does |
|---|---|
| `grid` | draws lines around every cell |
| `top`, `bottom` | moves figures and tables with a caption to the top of a page, or to its foot; with both, to the nearest |
| `links` | makes the symbols in formulas clickable, if you print a list of symbols |
| `order` | how the lists of symbols and acronyms are sorted: `"listed"` (as in the Notations window), `"alphabetical"` or `"first-use"` |
| `title` | the heading over the list of symbols |
| `style` | the citation style: a name such as `"ieee"` or `"apa"`, or a `.csl` file in the document folder |

## For one export only

These go under `[layout.output]`.

| Option | What it does |
|---|---|
| `pdf_standard` | the PDF standard, such as `"a-2b"`; see [PDF options](write/export.md#pdf-options) |
| `latex_class` | the journal's LaTeX class: `{ name = "jfm", options = ["lineno"], preamble = "" }`; the journals fill it in |
| `typst_template` | a Typst template in the document folder, such as `"template.typ"`, used instead of this layout |

`preamble` is for LaTeX lines of your own, printed before `\begin{document}`.
