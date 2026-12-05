# The converter command line

`deck-convert` does without the editor what the application does: convert, render, export,
copy. The application calls the same code.

```bash
cargo build --release -p deck-convert --features typst
```

| Command | Does |
| --- | --- |
| `deck-convert import talk.pptx [-o talk.deck]` | PowerPoint to a deck folder (see [Importing](import.md)) |
| `deck-convert export talk.deck [-o talk.pptx]` | A deck to PowerPoint (see [Exporting](export.md)) |
| `deck-convert pdf talk.deck [-o talk.pdf] [--steps \| --notes]` | A deck to PDF, per slide, per build step or as a handout |
| `deck-convert typst talk.deck [-o talk-typst]` | A deck to a Typst project: `main.typ`, images, fonts, notations |
| `deck-convert notations notations.toml [-o notations.typ\|.tex] [--glossaries] [--language fr] [--tag t]` | Check a notation file; write it for Typst or LaTeX |
| `deck-convert notations-import preamble.tex [-o notations.toml] [--into f.toml] [--style vect] [--group g]` | Import the commands, nomenclature and acronyms of a LaTeX file |
| `deck-convert paper-pdf report/ [-o report.pdf]` | A [written document](papers.md) (a folder with `paper.md`) to PDF |
| `deck-convert paper-latex report/ [-o report-latex]` | A written document to a LaTeX project: `main.tex`, bibliography, notations, figures |
| `deck-convert paper-layout [source] [-o x.tex\|x.typ] [--into report/]` | A layout from a built-in name, a LaTeX file, a Typst template or a document, written as LaTeX, as a Typst template or into a document |
| `deck-convert render talk.deck [-o dir]` | Each slide to an SVG file (`talk.deck/svg/` by default) |
| `deck-convert info talk.deck` | A summary: size, slides, sections |
| `deck-convert layouts talk.deck` | The layouts and their placeholders |
| `deck-convert copy other.deck 2,5-7 talk.deck [--at N]` | Slides from one deck into another (see [Reusing work](reuse.md)) |
| `deck-convert pack talk.deck` / `unpack talk.deckz` | Between a deck folder and a single `.deckz` file |

Built without the `typst` feature, `pdf` is not available and exports write formula sources
instead of pictures. Python macros run on a deck folder with `python -m decker run`; see
[Python](python.md).
