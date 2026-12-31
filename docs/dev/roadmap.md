# Roadmap: what is left

This page lists what is still to do, in the order it is planned. A line leaves
it when its work is merged. [Progress](progress.md) says what works today.

## In progress

- **The second audit of [use](audits/2026-12-use-2.md)**: what it did not correct is listed there.
- **The third audit of [use](audits/2026-12-use-3.md#left)**: what it left.
- **Windows, what CI cannot do**: a real French keyboard with dead keys and
  input methods; screens scaled above 100%; dragging and docking the manager
  windows.

## Next

### Long documents

A thesis of 300 pages was [measured](audits/2026-12-long-documents.md#a-thesis-of-300-pages-in-ten-chapters), whole and
by its [chapter files](architecture/chapters.md). Left, if somebody misses it: a new section or a new citation in one
chapter has the others typeset again (2 to 3 s, behind the person's back); and the PDF of one chapter has not the lists
(symbols, credits, references) that start pages of their own. To do: have the
[limits](speed.md#on-windows-and-macos) hold on Windows and macOS too, once a few more runs of the CI have been under them.
A [note for Typst](audits/2026-12-long-documents.md#a-note-for-a-report-to-typst) on the memory it keeps once a document is closed
is written, for the owner to send or not.

### Stage

- Presentations follow a change of citation keys, as documents do, once Stage's undo covers the bibliography file.

### Working with an AI agent: what is left

- Try `decker mcp` with the assistants' programs themselves (Claude Code,
  opencode, Cursor, VS Code…), and on a real Windows (its named pipe).
- Proposing a change of the title block of a document, which is still made at once
  ([why](architecture/design-proposals.md#limits)).

### Formats

- Leftovers of the importers. In Word: shapes in the older format of Word 2007 (VML; their text is read), maps of regions
  (read as pictures: their outlines are not in the file), the words of a sideways section on upright pages (decker
  turns a block, not a section: its figures and tables are turned, and it is said). In EMF and WMF pictures: files with the newer calls only (EMF+), and Chinese and
  Japanese words of WMF, both said. In PowerPoint: pattern fills drawn as coarse checks, the texture of a theme's background (a picture in
  two colors) and its capitals (`cap="all"`) missing; the
  other heads of a line than a triangle, and their sizes; words of two sizes in one paragraph (see below). A connector holds to its shapes in the exported file, not in decker. To check in PowerPoint: the size of
  the circles of a gradient, which the Open XML text does not say (ours reach the farthest corner).
- What still sets a deck from PowerPoint apart, after a course of 145 slides (7 look wrong with fonts as wide as its own, 16 without):
  - *Two sizes in one paragraph* (3 of the 7). A small remark after a formula takes the size of the formula and goes
    past the slide; small words under a name, in the same paragraph, no longer fit in their box.
    To do: a size in `CharStyle`, as the color is, with its box in the panel, a new number of the slide format, the
    writers (Typst, PowerPoint) and the reader. The distance between lines then follows the largest letter of each line.
  - *A label over a formula.* The writer put a word above a term by eye, and our formulas are not as wide or as high as
    those in Cambria Math. To do, one of: import the word as part of the formula (`overbrace`, `attach`), when it stands
    on its term; or typeset an imported formula in a font as wide as Cambria Math, for which there is no free one yet.
  - *Text over a formula that is lower than in PowerPoint*, the same cause: what is under a tall formula comes a little higher.
  - *Texts stand a little higher than in PowerPoint*, by a quarter of the size of their letters: it puts the first line
    at its ascender, decker at its capitals. To do: that room of a font above the first line and under the last, worked
    out as the distance between lines is (`leadings.rs`), and taken from the insets of an import.
- Papers with a drawing in TikZ: the pages of decker show it after the first export to LaTeX, which asks and makes its PDF. MNRAS prints no footnote of a title (said at the export).
- Arabic: none of decker's fonts for reading has it (Hebrew is in Libertinus Serif). It is printed with a font of the computer,
  and where there is none with the letters of code, which is said. To have the same pages everywhere one could come with
  decker, **for the owner to decide**; both are under the SIL Open Font License 1.1, as Fira Sans is. Noto Naskh Arabic: 357 kB for the
  regular and the bold (85 kB each once compressed), drawn for screens, good on slides. Amiri: 1.2 MB for the two (257 kB each
  compressed), 2.5 MB with its italics, in the manner of printed books, better in a paper.
- Figures at the top of a column, in a document where another spans the columns: they stay where
  they are written, since Typst 0.14 prints a float higher than such a shortened column past the foot.
- `eplbib`, the BibTeX style of EPL, was not at hand: the class `epl2` was tried, the list of references of a paper
  that uses it was not.
- After a merge in decker Library, an open document that holds both entries in its own copy keeps the two, and the window says so. It should be
  asked to merge them too, as one step of undo, its citations following.

### Trials by users, and the manual made from them

Asked by the owner. Agents that have only the manual and the installed program do a real piece of work, and say where they had to guess: exam papers from a bank of questions, a thesis, a course of slides brought from PowerPoint, a report written by two engineers through a git repository, a paper with its talk, a meeting report. The findings are fixed first, then the same trial is run again.

- **Each trial becomes a worked example of the manual**, once it passes without a guess: "Writing a thesis", "A course of slides", "A report by two people", "Exam papers", "A paper and its talk", "Minutes of a meeting". The example's files live in the repository and are built by the checks, so the page cannot go out of date.
- The examples hold invented material only. What the owner lent for the trials (their thesis, their course) is never put in the repository.
- A second round drives the real windows, with [the harness for it](trials.md).

### Two people on one document

Found by the trial of a report by two engineers. [How two copies are made one](architecture/sharing.md#receive-two-copies-made-one)
is written, and done for a document and every file beside it, a Word file that comes back, folders that git manages, and
the same calls from the command line, Python and assistants. Left: the trial again, from the manual alone.

### Extensions, and the Exams extension

Decided by the owner on 31 December: decker itself keeps the general mechanisms (editions and tags, named and computed values, answer
spaces, exercises and solutions), and what is about exams is made from now on as an [extension](architecture/extensions.md) written with the
public Python package alone. A teacher can change it, and it shows what the package lacks.

- Done: extensions (a folder with `extension.toml`, that comes with decker, with the person or with a document), with macros and templates; a
  switch for each; `decker.ask`; the Exams extension (`kit/python/decker/extensions/exams`): an exam and a first page to start from, questions
  picked or drawn from a bank, first page, a variant or several drawn ones, totals, marking grid with the questions that have no
  solution, comparison of the copies, every copy exported.
- Left for exams: the first page of the owner's school, which is a file to put beside a copy of the macro; the last bank and the last limits
  kept from one run to the next; the questions the macros ask in the language of the interface; picking questions for assistants.
- To decide by the owner: whether the four pieces built in decker (New exam, Questions from bank, New variant, the totals with the check in
  Problems) go, now that the extension has them. [What each still has that the other has not](architecture/extensions.md#the-exams-extension-and-what-is-built-in).
- Later kinds of things an extension can bring, all plain data: layouts and themes, layouts of journals, citation styles, Typst definitions,
  translations of the interface, question banks, pictures. And [installing one](architecture/extensions.md#installing-and-a-catalog) from a
  folder, a zip or a git address, then a catalog.
- Next extensions, when somebody needs them: lab reports, minutes of a meeting.

### Exam papers

Asked by the owner. The [trial](#trials-by-users-and-the-manual-made-from-them) made its papers with 671 lines of Python; these would replace most of them.

- **Editions**: done ([Editions](../manual/src/editions.md), [Exercises and exams](../manual/src/write/exams.md),
  [for slides](../manual/src/editions.md#slides)). A block or a slide has tags, an edition shows some of
  them, solutions are the tag `solution`, and the talk and the handout are editions too. Not planned until somebody asks: tags on words inside a paragraph. Decided against: tags on the elements of a slide ([why](architecture/editions.md#the-model)).
- **Named values**: done ([Named values](../manual/src/write/values.md)). A variant of a paper is the same document with another file of
  values. Left: a list of them in Stage, where slides already print them.
- **Answer spaces and booklets**: done ([Exercises and exams](../manual/src/write/exams.md#leave-room-for-the-answers)). A question has a
  space for its answer (lines, blank, a box, squared paper, none) and points; an edition prints the spaces under the questions, in a
  booklet of their own, or not at all, with the same numbers everywhere. The first page is a macro of the [Exams extension](#extensions-and-the-exams-extension).
- **New exam, bank of questions, variants**: done ([Exercises and exams](../manual/src/write/exams.md)). Questions are picked from any
  document, with what they need; a variant has its own numbers and its letter, and computed values give its answers; Python draws from a
  seed ([its example](../manual/src/python.md#make-an-exam-from-a-bank) is run by the checks). The points are added up
  (`$val.points$`, `$val.exercisePoints$`), and Problems says where the paper and its key disagree. What was left is in the [Exams extension](#extensions-and-the-exams-extension).

### Python that comes with decker

Asked by the owner (31 December): Python is decker's macro language, so macros must run on a computer where nobody
installed Python. Today a macro needs a Python 3.10 or newer that decker finds on the computer.

- **A Python of decker's own in the installer**, used unless the person chooses another one in the Macros panel (their
  conda environment, with their own packages). First estimate, to be measured on a real build for each system: 12 to
  25 MB more in an installer of 34 MB (Linux), 45 MB (Windows) and 54 MB (macOS), with the standard library trimmed of
  its tests, IDLE and Tk. Candidates: the embeddable package of python.org on Windows, the builds of
  `python-build-standalone` on the three systems. To settle: their licences in the notices, signing on macOS, updates
  when a Python release closes a security fault.
- **Choosing the Python, as the interpreter picker of VS Code does** (asked by the owner): one list of what decker
  found, each line with its name, version and path — decker's own first and marked as recommended, then the Pythons of
  the system, conda environments, virtual environments beside the document, pyenv — a line **Enter a path…** with a
  file box, and the one in use shown in the Macros panel and the status bar, where a click opens the list. The choice
  is kept for the person, and may be kept for a document. Today the panel shows the Python found and lets one browse
  for another.
- **Packages from outside** (numpy, pandas, matplotlib…). To design before building: a macro says what it needs at its
  top (the standard inline metadata of a script, PEP 723); decker installs it on a yes, into a folder of packages of its
  own under the settings folder, never into the person's Python; a macro that came with somebody else's document asks
  for its packages in the same question as for running it; what happens without a network; how a shipped pack says
  what it needs. The person's own Python stays the way to use an environment they already have.
- Once this is in, the built-in exam commands can give way to the [Exams pack](#exam-papers) if the owner wishes.

### Later, by decision

- [Pictures of layouts, and themes](architecture/themes.md) for Stage: a proposal that waits for the owner.
- The French interface.
- **A library of pictures**, optional, like the libraries of entries and notations: a picture that is used
  often keeps its caption and its credit from one document to the next. Most pictures will never be in it, so
  nothing may depend on it: a picture works the same without. To be designed once the caption and credit of
  a picture are in use.

## When the lists above are empty: the audit cycle

Run one audit after the other, fix what each finds, then start again. Each
audit writes its findings to `docs/dev/audits/<date>-<subject>.md` (what was
looked at, what was found, what was fixed, what was left and why).

1. **Docs** (first done in [December 2026](audits/2026-12-docs.md), with a
   [second time](audits/2026-12-docs-2.md)): every page of `docs/dev` against the code as it is; a user
   manual for the apps and the Python package, with pictures taken from
   the running apps; the README.
2. **Tests** (first done in [December 2026](audits/2026-12-tests.md), with a
   [second time](audits/2026-12-tests-2.md) for what other programs say of decker's files, and a
   [third](audits/2026-12-tests-3.md) for what was checked by hand, unsteady tests and the time it all takes): what no test covers (by crate and by window), tests that pass
   for the wrong reason, slow or unsteady tests, the Windows and macOS jobs.
3. **Ergonomics** (first done in [December 2026](audits/2026-12-ergonomics.md), with a
   [second time](audits/2026-12-use-2.md) for whole pieces of work, whose corrections are under way): each task of a scientist writing a paper and giving a talk,
   done by keyboard and by mouse in the running apps: steps too many, words
   unclear, things hard to find, errors that do not say what to do.
4. **Looks** (first done in [December 2026](audits/2026-12-looks.md), a [second time](audits/2026-12-looks-2.md) with
   measures, whose corrections are under way): each window, panel and menu seen in light and dark, small and
   large: alignment, spacing, type, color, icons; the typeset defaults of
   documents and slides.

5. **Files from anybody** (first done in [December 2026](audits/2026-12-files-from-anybody.md)): what a hostile file can run, read, send or
   stop; the fuzzing of every reader again, for longer.

## The switch (stage 9, only on the owner's word)

- The old code and its workflows are deleted from `rebuild` (23 December 2026,
  on the owner's word); `main` still holds them. Left: move `kit/` to the
  root (keep the root `.cargo/config.toml`), and bring `rebuild` to `main`.
- [A release](installer.md#how-a-release-is-made): signed installers; release builds in public CI with checksums; the channels
  (winget, Homebrew, Flathub, PyPI, conda-forge).
- macOS and Windows used by a person: CI starts and drives the programs, and sees neither an ugly page nor an
  awkward gesture.
