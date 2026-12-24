# The corpus

Test cases kept as data, one case per file. The format of a `.case` file (a description,
then parts opened by `=== name`) is documented in the crate `decker-corpus`, which reads
them; `docs/dev/building.md` shows how to add one.

| Folder | A case shows | Parts |
|---|---|---|
| `formulas/typst-to-latex` | A Typst formula and the LaTeX it is exported as | `typst`, then `latex` or `error`; `notations` (lines `name arity`) when the formula uses notations |
| `formulas/latex-to-typst` | A LaTeX formula, with its delimiters, and the Typst it is imported as | `latex`, `typst` |
| `latex-to-document` | A piece of LaTeX and the document it is read as | `latex` (a whole file when it has `\documentclass`, a body otherwise), `document` (without its header when the piece is a body), `problems` when the reader says something |

`../arxiv/` holds the list of real papers used as a regression run, which are downloaded,
not stored.

## Where the cases come from

They were converted in December 2026 from the tests of the code the Kit replaces, so that
what that code had learnt is not lost:

- `formulas/typst-to-latex`: the tables of the old exporter's tests, unchanged.
- `formulas/latex-to-typst`: the formulas of the old importer's tests, then formulas taken
  from arXiv papers, chosen so that each LaTeX command the old importer handled is shown at
  least twice. The `typst` part is **what the old importer gave**. It is a reference, not a
  truth: where the new reader gives something better, the case is corrected. A formula written
  otherwise passes when it is drawn the same.
- `latex-to-document`: the inputs of the old importer's tests, with the document the reader gives,
  read by a person before it was kept.

`crates/decker-convert/tests/corpus.rs` compares the three folders with the converters. When a
change of the LaTeX reader is meant to change many documents, `DECKER_CORPUS=write cargo test -p
decker-convert --test corpus` writes the new ones in the cases: read `git diff` before keeping
them, because the test then agrees with whatever the reader gave.

Until the code that a folder tests is built, the only test run on it checks that each case
is well formed (`decker-corpus`, `tests/well_formed.rs`).
