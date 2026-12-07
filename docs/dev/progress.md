# Progress of the rebuild

The design is `docs/design/design.md`; its section 16 gives the stages. Work is on the
branch `rebuild`, under `kit/`.

**Paused on 7 December 2026 at the user's request. Do not resume until they ask.**

## Stage 1: skeleton and rules (in progress)

Done:

- `kit/Cargo.toml`: the workspace, with the lints of section 2 (docs on every item, no
  `unsafe`, functions of 60 lines at most, no `unwrap` outside tests).
- The eleven crates as documented skeletons, with their one-way dependencies.
- `decker-corpus`: reads the cases kept as files (`tests/corpus/**.case`) and runs a check
  over a folder of them. An addition to the design's list of crates: to add to section 3.
- `kit/tests/corpus/formulas/typst-to-latex`: 147 cases converted from the old tests.

Next:

- Corpus: LaTeX formulas to Typst (from the old tests and a sample of the arXiv sources,
  with the old converter's output as reference), LaTeX snippets to documents, Typst to
  Word math, the list of arXiv papers.
- A test that reads every case of the corpus (well-formed, described).
- `kit/check.sh` (format, clippy, tests, docs) and a `kit` job in CI.
- The developer guide's frame in `docs/dev/`: architecture tour, style, building and
  testing, recipes, glossary.
- Section 3 of the design: add `decker-corpus`.
