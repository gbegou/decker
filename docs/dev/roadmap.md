# Roadmap: what is left

This page lists what is still to do, in the order it is planned. A line leaves
it when its work is merged. [Progress](progress.md) says what works today.

## In progress

- **Chapters in files of their own** (agreed by the owner on 24 Dec 2026):
  [what is built, and in what order the rest comes](architecture/chapters.md#in-what-order).
- **The second audit of [use](audits/2026-12-use-2.md)**: what it did not correct is listed there.
- **Windows, what CI cannot do**: a real French keyboard with dead keys and
  input methods; screens scaled above 100%; dragging and docking the manager
  windows.

## Next

### Long documents: what settles after a key

A key shows at once ([speed](speed.md)), but the whole document is typeset again
behind it. One document with chapters is [typeset by parts](architecture/typing.md#a-long-document-by-parts),
by itself, and the numbers can [wait until they are asked](architecture/typing.md#numbers-that-wait). Left, asked for by
the owner and [tried first](audits/2026-12-long-documents.md): to measure a real thesis of 300 pages, whole and by its
[chapter files](architecture/chapters.md), which are built.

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
- The LaTeX of the export in the [Source panel](architecture/labels.md#2-under-the-hood), which has the Markdown and
  the Typst: its writer does not say yet where each block goes.
- `epl2` was written from the journal's template, not tried with the class, which is not
  in TeX Live.

### Later, by decision

- [Pictures of layouts, and themes](architecture/themes.md) for Stage: a proposal that waits for the owner.
- The French interface.

## When the lists above are empty: the audit cycle

Run one audit after the other, fix what each finds, then start again. Each
audit writes its findings to `docs/dev/audits/<date>-<subject>.md` (what was
looked at, what was found, what was fixed, what was left and why).

1. **Docs** (first done in [December 2026](audits/2026-12-docs.md), with a
   [second time](audits/2026-12-docs-2.md)): every page of `docs/dev` against the code as it is; a user
   manual for the apps and the Python package, with pictures taken from
   the running apps; the README.
2. **Tests** (first done in [December 2026](audits/2026-12-tests.md), with a
   [second time](audits/2026-12-tests-2.md) for what other programs say of decker's files): what no test covers (by crate and by window), tests that pass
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
