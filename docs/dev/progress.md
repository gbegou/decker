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

- `decker-doc::format`: the file `document.md`, written and read. One file per kind of
  block under `src/format/`, writing and reading side by side; a TOML header for the
  title block and the comments. The few cases that come back different are listed in the
  module's documentation. A property test writes and reads random documents (300 000
  were run when it was written).

- `decker-doc::edit`: the editing commands, as methods of `Editor` that apply a
  transaction and give back its undo and the caret: typing and deleting (tracked when the
  document tracks changes), character styles, splitting and joining blocks, changing
  their kind, lists, adding, removing and moving blocks, tables (rows, columns, merged
  cells), accepting and rejecting changes, comments. A property test runs random
  commands, undoes and redoes each, and saves the document after every one.

- `decker-doc::diff`: two documents compared, the difference shown as tracked changes
  (blocks lined up, then the words of the blocks that were edited). Accepting the
  changes gives the new document, rejecting them the old text; a property test checks
  both.

Next:

- `decker-science`: notations, acronyms, bibliography (carried over from the old
  `deck-core`, cleaned), with the completion queries.
- The recipes of stage 2 in `docs/dev/recipes.md`.
- For stage 3: `decker-layout` comes below `decker-doc` (the design and the architecture
  page say so now); `Document` gets a `layout` field and a `SetLayout` operation, and the
  header of `document.md` a `[layout]` table.
- To decide in stage 8: tables and figures are in `decker-doc`; slides need the same
  structures, so they may move down to `decker-text`.
