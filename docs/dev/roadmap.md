# Roadmap: what is left

This page lists what is still to do, in the order it is planned. A line leaves
it when its work is merged. [Progress](progress.md) says what works today.

## In progress

- **PDF options and metadata** (asked by the owner on 24 Dec 2026): options of the
  PDF export that say what they do, metadata edited in one place and kept in the
  document, and an anonymous file without any, for a review or a blind submission;
  the same for the other exports, the command line, Python and assistants.
- **Chapters in files of their own, and numbering on demand** (agreed by the owner
  on 24 Dec 2026, as proposed below): built after the PDF options.
- **The second round of audits**: [documentation](audits/2026-12-docs-2.md),
  use and looks, and the tests by outside programs; findings being corrected.
- **Windows, what CI cannot do**: a real French keyboard with dead keys and
  input methods; screens scaled above 100%; dragging and docking the manager
  windows.

## Next

### Long documents: what settles after a key

A key shows at once ([speed](speed.md)), but the whole document is typeset again
behind it. Two levers, asked for by the owner and
[tried first](audits/2026-12-long-documents.md). One document with chapters is now
[typeset by parts](architecture/typing.md#a-long-document-by-parts), by itself. Left:

- **Chapters in files of their own**: by choice, a main document that includes chapter
  files, each of which opens and builds alone (also where a LaTeX thesis using
  `\include` should land on import). Numbers from the other chapters are then those of
  the last build of the main document.
- **Numbering on demand.** A setting: numbers and references are updated by
  themselves (the default) or when asked, as Word updates a table of contents.
  When asked: existing numbers are held, a new item gets a provisional mark, the
  status bar says the numbers are out of date, and Update (F9) or any export
  renumbers. The pages must still follow the typing, so the numbers are given to
  Typst as fixed text; skipping the run would freeze the pages too. To verify:
  that a structural change then costs about what a letter does.

### Working with an AI agent: what is left

- Try `decker mcp` with the assistants' programs themselves (Claude Code,
  opencode, Cursor, VS Code…), and on a real Windows (its named pipe).
- Proposing changes of the design; a mark on the canvas where a comment is.

### Formats

- `decker copy` (slides from one presentation into another), `decker pack` and
  `unpack`, the notations' commands.
- Leftovers of the importers: Word's charts and SmartArt; PowerPoint's table styles
  and symbol fonts (Wingdings); LaTeX's formula macros as notations, a paper's own
  `.sty` files, `longtable` on export.
- Length of imported journal papers: figures stay where they are written (LaTeX floats
  them to the top of a column), which costs a page or two in two columns.
- `epl2` was written from the journal's template, not tried with the class, which is not
  in TeX Live.

### Later, by decision

- The French interface.

## When the lists above are empty: the audit cycle

Run one audit after the other, fix what each finds, then start again. Each
audit writes its findings to `docs/dev/audits/<date>-<subject>.md` (what was
looked at, what was found, what was fixed, what was left and why).

1. **Docs** (first done in [December 2026](audits/2026-12-docs.md), whose list of
   problems is the start of the next fixes): every page of `docs/dev` against the code as it is; a user
   manual for the apps and the Python package, with pictures taken from
   the running apps; the README.
2. **Tests** (first done in [December 2026](audits/2026-12-tests.md)): what no test covers (by crate and by window), tests that pass
   for the wrong reason, slow or unsteady tests, the Windows and macOS jobs.
3. **Ergonomics** (first done in [December 2026](audits/2026-12-ergonomics.md), with a
   [second time](audits/2026-12-use-2.md) for whole pieces of work, whose corrections are under way): each task of a scientist writing a paper and giving a talk,
   done by keyboard and by mouse in the running apps: steps too many, words
   unclear, things hard to find, errors that do not say what to do.
4. **Looks** (first done in [December 2026](audits/2026-12-looks.md)): each window, panel and menu seen in light and dark, small and
   large: alignment, spacing, type, color, icons; the typeset defaults of
   documents and slides.

## The switch (stage 9, only on the owner's word)

- The old code and its workflows are deleted from `rebuild` (23 December 2026,
  on the owner's word); `main` still holds them. Left: move `kit/` to the
  root (keep the root `.cargo/config.toml`), and bring `rebuild` to `main`.
- [A release](installer.md#how-a-release-is-made): signed installers; release builds in public CI with checksums; the channels
  (winget, Homebrew, Flathub, PyPI, conda-forge).
- macOS and Windows used by a person: CI starts and drives the programs, and sees neither an ugly page nor an
  awkward gesture.
