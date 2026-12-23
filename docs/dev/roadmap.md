# Roadmap: what is left

This page lists what is still to do, in the order it is planned. A line leaves
it when its work is merged. [Progress](progress.md) says what works today.

## In progress

- **The words of the interface**, rewritten by [the wording rules](wording.md),
  with a check.
- **The bugs the audits left**: files over the size rule, commands that no browser test
  runs.
- **One `decker` program with modes** ([how](installer.md#one-program)): in place on the three systems. Left: a
  double-click on a `.dkw` or `.dks` file on a Mac.
- **Windows, what CI cannot do**: a real French keyboard with dead keys and
  input methods; screens scaled above 100%; dragging and docking the manager
  windows.

## Next

### Long documents: what settles after a key

A key shows at once ([speed](speed.md)), but the whole document is typeset again
behind it, and a new heading or numbered formula takes 2.7 to 2.9 s to settle in 225
pages, with 3.2 GB of memory. Two levers, asked for by the owner. **First an
experiment** measuring both at 225 pages, before building either.

- **Building by chapter.** Each chapter is a part that starts on a new page, so
  nothing crosses its edge. Only the chapter being written is typeset; the
  counters, labels and page numbers of the others come from the last whole build,
  which runs on a longer pause and before any export. Two layers:
  1. by itself, in one document and one file, with nothing to learn;
  2. by choice, a main document that includes chapter files, each of which opens
     and builds alone, with "build this chapter only" as LaTeX's `\includeonly`
     (also where a LaTeX thesis using `\include` should land on import).
  Limits to keep in view: it serves theses and books, not the sections of a paper;
  numbers from other chapters and numbered citations are those of the last whole
  build until the next one.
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
- Comparing a presentation with an earlier version, as changes in the review
  panel; proposing changes of the design; a mark on the canvas where a comment is.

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
   manual for the three apps and the Python package, with pictures taken from
   the running apps; the README.
2. **Tests** (first done in [December 2026](audits/2026-12-tests.md)): what no test covers (by crate and by window), tests that pass
   for the wrong reason, slow or unsteady tests, the Windows and macOS jobs.
3. **Ergonomics**: each task of a scientist writing a paper and giving a talk,
   done by keyboard and by mouse in the running apps: steps too many, words
   unclear, things hard to find, errors that do not say what to do.
4. **Looks** (first done in [December 2026](audits/2026-12-looks.md)): each window, panel and menu seen in light and dark, small and
   large: alignment, spacing, type, colour, icons; the typeset defaults of
   documents and slides.

## The switch (stage 9, only on the owner's word)

- The old code and its workflows are deleted from `rebuild` (23 December 2026,
  on the owner's word); `main` still holds them. Left: move `kit/` to the
  root (keep the root `.cargo/config.toml`), and bring `rebuild` to `main`.
- Continuous integration on Windows, macOS and Linux for every push.
- Notices of bundled material in the installers.
- Signed installers; release builds in public CI with checksums; the channels
  (winget, Homebrew, Flathub, PyPI, conda-forge).
- macOS: the installer has never been run; opening a file by double click.
- README and user documentation for the new apps.
