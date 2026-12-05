# Written documents

decker is growing a word processor for papers and technical reports, beside the slide editor.
A document is typeset by Typst for the screen and the PDF, and exported to **LaTeX** with the
class a journal or an institution asks for.

> **In progress.** What is described here works today from the
> [command line](converter.md): the file format, the PDF, the LaTeX export and the layouts. The
> editor (a page view to type in) is the next step; see the [roadmap](roadmap.md).

## A document is a folder

```text
report/
  paper.md          the text
  assets/           pictures
  figures/          drawings and Typst figures
  typst/            the bibliography (.bib), Typst modules, a template
  notations.toml    notations and acronyms, as in a deck
```

`examples/report` in the repository is a small one to try:

```sh
deck-convert paper-pdf examples/report -o report.pdf
deck-convert paper-latex examples/report -o report-latex
```

## The text: `paper.md`

The file is readable and made to be compared between versions: one paragraph is one line. It
looks like Markdown, but it is decker's own format, with maths in **Typst** syntax.

```markdown
+++
title = "Waves in a tank"
date = "May 2026"
language = "en"
keywords = ["surface waves", "dispersion"]
affiliations = ["Department of Waves, University of Somewhere"]
abstract = "We measure how fast waves travel in a tank."

[[authors]]
name = "Ada Lovelace"
affiliations = [0]
email = "ada@example.org"
corresponding = true
+++

# Introduction {#sec:intro}

In shallow water the speed is $c = sqrt(g h)$. **Long waves** feel the bottom *first*.

- a wavemaker at one end;
- probes every metre.

$$ omega^2 = g k tanh(k h) $$ {#eq:dispersion}

![The tank.](assets/tank.png){#fig:tank width=60%}

| Depth (cm) | Speed (m/s) |
|------------|-------------|
| 2          | 0.44        |
Table: Measured speeds. {#tab:speeds}

See @eq:dispersion, @fig:tank and @tab:speeds, as in @sec:intro.
```

**The title block** is TOML between two `+++` lines: `title`, `date`, `language`, `keywords`,
`affiliations`, `abstract`, `math_preamble` (Typst code every formula starts with), then the
`[[authors]]` (`name`, `affiliations` as positions in the list, counted from 0, `email`,
`corresponding`), `[layout]` (only what differs from the default layout), `[bibliography]`
(`file`, `style`) and `[notations]` (`language`, `tags`).

**Blocks** are separated by an empty line:

| Block | Written as |
|---|---|
| Heading | `# Title`, `## Title`…; `{-}` for no number, `{#sec:name}` for a label |
| Paragraph | one line of text; `{align=center}` on the line before it for another alignment |
| List item | `- text` or `1. text`, two spaces deeper per level |
| Equation | `$$ source $$ {#eq:name}`; several lines between two `$$` lines; `{-}` for no number |
| Figure | `![caption](file){#fig:name width=60%}` |
| Table | a table with `|`, then `Table: caption {#tab:name}` on the next line |
| Raw Typst | a fenced block ` ```typst `, optionally followed by a ` ```latex ` block: its LaTeX counterpart |

**In the text**: `**bold**`, `*italic*`, `[text]{color=#FF0000 size=14 font="Fira Sans"}` for
other styles, `$…$` for inline maths in Typst syntax. `@name` refers to a labelled block
(Section 1, Figure 2, Table 3, an equation's number), cites a key of the bibliography, or
prints an acronym of the notations, as on slides. A backslash makes the next character plain
(`\*`, `\$`, `\#` at the start of a line).

Figures are files: a picture (PNG, JPEG, PDF, SVG) or a Typst source (`figures/plot.typ`).
decker drawings (`.fig.json`) are planned.

## Layouts

A layout is the look of a document: page, margins, columns, fonts, sizes, line and paragraph
spacing, heading numbers and sizes, running header and footer. Five are built in:

```sh
deck-convert paper-layout
```

`A4 article`, `US Letter article`, `Two-column article`, `Technical report` and `JFM`.

Layouts travel **to and from LaTeX and Typst**, for technical reports as well as journals:

```sh
# Use a built-in layout in a document
deck-convert paper-layout "Technical report" --into report/

# Read the layout of a LaTeX document or template (its class and preamble)
deck-convert paper-layout thesis.tex --into report/

# Read the layout of a Typst template
deck-convert paper-layout template.typ --into report/

# Write a document's layout as a LaTeX preamble, or as a Typst template
deck-convert paper-layout report/ -o layout.tex
deck-convert paper-layout report/ -o template.typ
```

What a format cannot say is listed as notes when reading. From LaTeX, decker reads the class
and its options, `geometry`, the usual lengths, line spacing (`setspace`, `\linespread`), font
packages, heading definitions (`titlesec`, KOMA, memoir) and page styles; from Typst, the
`set` and `show` rules of the template (page, text, par, heading, columns).

**A journal's or an institution's class** (anything but `article`, `report`, `book`, KOMA or
memoir) is kept as it is: the layout remembers the class, its options and the preamble, and the
LaTeX export uses them untouched, without overriding the page or the fonts. On screen, the
look is only approximated.

A written Typst template (`-o template.typ`) is usable outside decker:

```typst
#import "template.typ": template
#show: template.with(title: [A title], authors: ("A. Author",), abstract: [Text.])
```

## LaTeX export

`deck-convert paper-latex report/ -o report-latex` writes `main.tex`, the bibliography, the
notations (`notations.tex`) and the figures. Compile it with `pdflatex main`, `bibtex main`,
then `pdflatex main` twice.

- **Formulas** are converted from Typst to LaTeX (amsmath, amssymb, bm): fractions, roots,
  scripts, matrices, cases, aligned lines, accents, the symbols of Typst. Notations become the
  commands of `notations.tex` (`velocity` → `\velocity`, `blq.thickness` → `\blqthickness`).
  A formula that cannot be converted is reported and written as its source.
- **References** are `\ref` with their name (`Section~\ref{…}`), `\eqref` for equations;
  citations are `\cite`, or natbib's `\citep` where the class or the style wants it.
- **Figures**: pictures are copied; SVG and Typst figures are converted to PDF.
- **Classes**: `article` and the standard classes; `jfm` as an example of a journal class
  (title block with `\aff`, natbib). Other class names are written like `article` under their
  name: tell us which ones you use.

A few things to know: Typst writes `epsilon` and `phi` as ε and φ, so they become
`\varepsilon` and `\varphi`; headers and footers of a layout are not exported to LaTeX yet.
