# The converter command line

`deck-convert` does without the editor what the application does: convert, render, export,
copy. The application calls the same code. It also holds, for now, everything about
[written documents](papers.md). `deck-convert --help` lists the commands, and
`deck-convert <command> --help` the options of one.

Build it with Typst, which the PDF and Typst commands need:

```bash
cargo build --release -p deck-convert --features typst
```

## Decks

| Command | Does |
| --- | --- |
| `deck-convert import talk.pptx [-o talk.deck]` | PowerPoint to a deck folder (see [Importing](import.md)); refuses to overwrite an existing folder |
| `deck-convert export talk.deck [-o talk.pptx]` | A deck to PowerPoint (see [Exporting](export.md#powerpoint)) |
| `deck-convert pdf talk.deck [-o talk.pdf] [--steps \| --notes]` | A deck to [PDF](export.md#pdf): per slide, per build step (`--steps`) or as a handout with the notes (`--notes`) |
| `deck-convert typst talk.deck [-o talk-typst]` | A deck to a [Typst project](export.md#typst): `main.typ`, images, fonts, notations |
| `deck-convert render talk.deck [-o dir]` | Each slide to an SVG file, `slide1.svg`… (in `talk.deck/svg/` by default) |
| `deck-convert info talk.deck` | A summary: size, slides with their title, sections, steps, notes and layout |
| `deck-convert layouts talk.deck` | The [themes and layouts](layouts.md), what each layout overrides, and their placeholders |
| `deck-convert copy other.deck 2,5-7 talk.deck [--at N]` | Slides from one deck into another (see [Reusing work](reuse.md)); `all` for every slide |
| `deck-convert pack talk.deck [-o talk.deckz]` | A deck folder to a single `.deckz` file |
| `deck-convert unpack talk.deckz [-o talk.deck]` | A `.deckz` file back to a deck folder |

## Notations

See [Notations and acronyms](notations.md).

| Command | Does |
| --- | --- |
| `deck-convert notations notations.toml` | Checks a notation file and counts its entries |
| `… -o notations.typ` | Also writes the Typst module |
| `… -o notations.tex` | Also writes the LaTeX file (`.sty` works too). `--glossaries`: the lists use glossaries-extra instead of nomencl and acro. `--definition providecommand`: the defining command (`newcommand` by default) |
| `… --language fr --tag thesis` | The language of descriptions and acronyms (the file's first by default); only the entries with this tag, repeatable, and the untagged ones |
| `deck-convert notations-import preamble.tex [-o notations.toml]` | Imports the commands, nomenclature and acronyms of a LaTeX file into a notation file (`notations.toml` next to the LaTeX file by default) |
| `… --into f.toml` | Adds to an existing notation file |
| `… --style vect` | A command of one argument to import as a style (repeatable) |
| `… --group g --acronym-group a --language fr` | The groups the imported notations and acronyms go to; the language of the file's descriptions |

## Written documents

See [Written documents](papers.md).

| Command | Does |
| --- | --- |
| `deck-convert paper-pdf report/ [-o report.pdf]` | A document (a folder with `paper.md`) to PDF |
| `deck-convert paper-latex report/ [-o report-latex]` | A document to a LaTeX project: `main.tex`, bibliography, notations, figures |
| `deck-convert paper-docx report/ [-o report.docx]` | A document to a Word file: styles, editable equations, cross-references, figures |
| `deck-convert paper-typst report/ [-o report-typst]` | A document to a Typst project: `main.typ` and the files it reads |
| `deck-convert paper-import article.tex [-o article/]` | A LaTeX document to a document folder: text, formulas converted to Typst, figures, tables, title block, bibliography; the commands of its formulas become notations (see [Coming from LaTeX](papers.md#coming-from-latex)) |
| `deck-convert paper-import report.docx [-o report/]` | A Word document to a document folder: equations converted to Typst, pictures, tables, cross-references, citations of Zotero, Mendeley, EndNote and Word (see [Coming from Word](papers.md#coming-from-word)) |
| `deck-convert paper-layout` | Lists the built-in layouts |
| `deck-convert paper-layout <source> [-o x.tex\|x.typ] [--into report/]` | Reads a layout from a built-in name, a LaTeX file, a Typst template (`.typ`) or a document folder; writes it as a LaTeX preamble or a Typst template (`-o`, by the extension), or into a document (`--into`) |

## Without Typst

Built without the `typst` feature, `pdf`, `typst`, `paper-pdf` and `paper-typst` are not available,
`paper-layout` neither reads nor writes Typst templates, `export` writes formula sources
instead of pictures, `render` draws formulas as their source, and `paper-latex` and
`paper-docx` cannot convert SVG and Typst figures.

Python macros run on a deck folder with `python -m decker run`; see [Python](python.md).
