# decker

<img src="docs/src/images/decker_lockup.svg" alt="decker" width="420">

**D**ecker is an **E**fficient, **C**ross-platform **K**eynote **E**ditor and **R**enderer.

A free, fast, modern alternative to PowerPoint, written in Rust, for Linux and Windows.

- **Edit** slides with text, formulas and figures typeset by Typst, shapes, pictures, videos
  and tables; themes and layouts; build steps.
- **Write science**: notations and acronyms defined once, citations from a BibTeX file.
- **Present** on a projector with a presenter view; `decker-viewer` does the same for any PDF.
- **Exchange** with PowerPoint both ways; export PDF and Typst.
- **Automate** with Python macros and a command-line converter.
- In progress: a word processor for papers and reports, in the same application: readable
  Markdown files, export to LaTeX (with a journal's class), Typst, Word and PDF, import of
  LaTeX and Word documents.

Status: first draft, no release yet; build from source.

Manual and API reference: https://gbegou.github.io/decker/ (built from `docs/` by mdBook and
rustdoc, see `docs/src/development.md`). The manual is the reference for everything below.

## Layout of the repository

| Path | Content |
| --- | --- |
| `crates/deck-core` | Document model (`Deck` → `Slide` → elements), native format, SVG renderer, notations, bibliography, written documents |
| `crates/deck-convert` | Library and command-line converter: PPTX import and export, PDF, Typst, SVG render, `.deckz`, LaTeX |
| `crates/deck-typst` | Typst embedded: text, formulas, figures, PDF (feature `typst`) |
| `crates/deck-spell` | Spell checking of written documents with Hunspell dictionaries (English and French bundled) |
| `crates/deck-present` | Show navigation and the audience and presenter windows, shared by the editor and the viewer |
| `apps/shared` | Front-end of the presentation windows, shared by both apps |
| `apps/deck-app` | Tauri application (Rust + Svelte): editor, audience window, presenter view |
| `apps/deck-viewer` | A small second application: the same audience and presenter windows for any PDF |
| `python/decker` | The Python package (`decker-slides`): build decks from data, write macros |
| `docs` | The manual (mdBook) |
| `examples` | A notation file, a LaTeX preamble to import, a written document |

## Native format

A deck is a folder `<name>.deck/`:

```text
talk.deck/
  deck.json     # the model, with a "version" field for migrations
  assets/       # images, referenced by deck-relative path
  typst/        # optional: Typst modules, the bibliography
  fonts/        # optional: fonts the deck carries
```

Coordinates are in points (1/72 inch), origin at the top-left of the slide; a 16:9 slide is
960 x 540 points. A `.deckz` file is the same folder zipped, to send a deck as one file.
See "The deck format" in the manual.

## Converter

```bash
cargo build --release -p deck-convert --features typst
```

```bash
target/release/deck-convert import talk.pptx          # → talk.deck/
```

```bash
target/release/deck-convert export talk.deck -o out.pptx
```

```bash
target/release/deck-convert pdf talk.deck             # → talk.pdf
```

```bash
target/release/deck-convert render talk.deck          # → talk.deck/svg/slideN.svg
```

```bash
target/release/deck-convert info talk.deck
```

The other commands (Typst export, slides copied between decks, `.deckz`, notations, written
documents) are in "The converter command line" in the manual, and what the PowerPoint import
and export carry in "Importing PowerPoint" and "Exporting". The old binary `.ppt` format is
not read; convert it with LibreOffice first (`soffice --headless --convert-to pptx old.ppt`).

## Application

Requires Rust, Node 22, and on Linux the WebKitGTK development packages
(`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev`).

```bash
cd apps/deck-app && npm install
```

```bash
npm run tauri dev
```

```bash
npm run tauri build      # installers in target/release/bundle, at the workspace root
```

Environment variables for scripts and tests: `DECKER_OPEN=<file.pptx, file.deckz or
folder.deck>` opens a deck at startup, `DECKER_PRESENT=1` starts the presentation at once
(`both` also opens the presenter window on a single monitor).

Keys during a presentation: arrows, Page Up/Down, Space, Enter, Backspace, Home, End, B (black
screen), W (white screen), Escape (end); in the presenter view, P (pointer), D (pen), C
(erase).

## Development

```bash
cargo fmt --all -- --check && cargo clippy --workspace --all-features --all-targets -- -D warnings && cargo test --workspace --all-features
```

The other checks (Python, front end, end-to-end tests) and how the manual is built are in
`docs/src/development.md`. Every change to the code comes with the matching change to the
manual.

## Roadmap

See `docs/src/roadmap.md`: the Python package on PyPI, and the word processor for written
documents.

## Building without admin rights

Per-user build environments from conda-forge are in `conda/`: `conda env create -f
conda/environment-windows.yml` (or `-linux`), then rustup per user; on Windows the GNU
toolchain, as the manual's "Windows without admin rights" section describes.

## License

decker is dual-licensed under the MIT license (`LICENSE-MIT`) and the Apache License 2.0
(`LICENSE-APACHE`), at your option. Unless you state otherwise, any contribution you submit is
licensed the same way, without additional terms. Bundled fonts carry their own licenses, listed
in `THIRD-PARTY.md`.
