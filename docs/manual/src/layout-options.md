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
| `chapters` | starts a page at each heading of level 1, under "Chapter 1" |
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

`[layout.numbering]` has choices for equations, figures and tables:

| Option | What it does |
|---|---|
| `equations_by_section` | numbers equations (2.1), (2.2)… in section 2 |
| `figures_by_section` | does the same for figures and tables |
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

## Figures, tables and citations

```toml
[layout.captions]
figure_name = "Fig."
table_name = "Tab."
name_style = "bold"
panel_size = 0.9
table_above = true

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
| `figure_name`, `table_name` | the words in captions and references; empty for your language's usual ones |
| `table_above` | puts a table's caption above it |
| `name_style` | how "Figure 2.1" looks in a caption: `"plain"`, `"bold"` or `"small-caps"` |
| `panel_size` | how large the captions of pictures side by side are, compared with the text |
| `grid` | draws lines around every cell |
| `top` | moves figures and tables with a caption to the top of a page |
| `links` | makes the symbols in formulas clickable, if you print a list of symbols |
| `order` | how the lists of symbols and acronyms are sorted: `"listed"` (as in the notations manager), `"alphabetical"` or `"first-use"` |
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
