# Progress of the rebuild

The design is `docs/design/design.md`; its section 16 gives the stages. Work is on the
branch `rebuild`, under `kit/`.

## Stage 1: skeleton and rules (done)

Done:

- `kit/Cargo.toml`: the workspace, with the lints of section 2 (docs on every item, no
  `unsafe`, functions of 60 lines at most, no `unwrap` outside tests).
- The eleven crates as documented skeletons, with their one-way dependencies.
- `decker-corpus`: reads the cases kept as files (`tests/corpus/**.case`) and runs a check
  over a folder of them.
- The corpus (`kit/tests/corpus/README.md`): 147 Typst-to-LaTeX formulas and 31 LaTeX
  snippets from the old tests; 464 LaTeX-to-Typst formulas from the old tests and from
  arXiv papers, with the old importer's output as the reference. A test checks that every
  case is well formed.
- `kit/check.sh` (format, lints, tests, documentation) and the `kit` job in CI.
- The developer guide's frame: building and testing, architecture, rules, recipes,
  glossary.

- `kit/tests/arxiv/`: the list of the 55 papers, how to fetch them, and the old converter's
  results as the baseline.

Left for the stage that builds the code they test: the old tests of the document file
format (stage 2), of the LaTeX and Word exports and of Word math (stage 7). Their inputs
are built in Rust, not data, so they are rewritten rather than converted.

## Stage 2: text, science, document model (in progress)

Done:

- `decker-text`: the text model (`Text`, inline elements, character styles), tracked
  changes, and inline Markdown read and written, one sentence per line. A link is a
  character style, not an element: the design's section 4 is to be updated to say so.

- `decker-doc`, so far: the model (blocks as named structures, shared attributes,
  figures, tables, metadata, comments) and the operations with their inverses and
  transactions. A property test undoes random sequences of operations.

Next:

- `decker-doc`: the file format `document.md` (each block kind read and written, the TOML
  header, one sentence per line); the editing commands that build transactions (typing,
  split, merge, styles, lists, tables), with tracked changes; `diff`.
- `decker-science`: notations, acronyms, bibliography (carried over from the old
  `deck-core`, cleaned), with the completion queries.
- The recipes of stage 2 in `docs/dev/recipes.md`.
- To decide in stage 8: tables and figures are in `decker-doc`; slides need the same
  structures, so they may move down to `decker-text`.
