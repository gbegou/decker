# What other programs say of decker's files

decker's own tests read its exports with decker's own eyes. `run.sh` gives them to the programs they are for: the
validator of Office's schemas, pandoc, Typst, veraPDF, LaTeX with the journals' classes, the MCP SDK. The [audit of
December 2026](../../../docs/dev/audits/2026-12-tests-2.md) says what this found the first time.

- `paper/` and `talk/` hold a bit of everything decker writes: formulas, merged tables, sub-figures, an SVG, an index,
  notations, tracked changes, Japanese and Arabic; a video, a formula in the notes, animations.
- `thesis/` has its chapters in files of their own, which Typst (`#include`) and LaTeX (`\include`) get as files too.
- `alike/` is a paper whose PDF, LaTeX and Word file `alike.py` compares: an export differs from the PDF only where the
  other format forces it. When one differed for no such reason, add what differed.
- `papers/` are LaTeX papers written for this, one for each shape that stopped decker, or stopped LaTeX on what decker
  exported, in a paper of [the arXiv set](../arxiv/README.md). Those belong to their authors and are not here: when one
  of them fails, write the few lines that fail the same way as a new `papers/<shape>.tex`, with the reason at its top.
- `run.sh` says at its top what each check needs. In CI they run on Linux.

When you add something that an export writes, add it to `paper/` or `talk/`.
