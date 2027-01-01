# The command line

The `decker` command does the apps' work without opening a window. Use it when you have many files, or in a
Makefile. You can give it a `.dkw` or `.dks` file, or a folder.

`decker help` lists the commands. To see what one of them can do, add `--help`, as in `decker typeset --help`.

The messages are in [the interface language](files.md#interface-language); the help is in English. If a script reads
what a command prints, set the variable `DECKER_LANGUAGE` to `en`, so that it reads the same thing on every computer.

## Open an app

```text
decker write report.dkw
decker stage
decker talk talk.dks
decker library bibliography
decker library pictures
```

You can leave the file out. You can also leave the app out: `decker report.dkw` opens decker Write.

## PDF

```text
decker typeset paper.dkw                      paper.pdf
decker typeset paper.dkw -o out/final.pdf     saved somewhere else
decker typeset talk.dks                       the handout, one page per slide
decker typeset talk.dks --per-click           one page per click, for the talk
decker typeset talk.dks --with-notes          each slide with your notes
decker typeset talk.dks --per-page 4 --lines  4 slides on each A4 page, with lines for notes
```

If something in the document is wrong, such as a formula decker can't read, you still get the PDF, with the message in
the terminal. The exit code is then 1, so your script can stop there.

decker uses the PDF options saved in the document. To change some for this file only, add:

```text
decker typeset paper.dkw --pages 1-3,7        only these pages
decker typeset paper.dkw --standard a-2b      PDF/A, for an archive or a thesis deposit
decker typeset paper.dkw --title "Tides" --author "Ana Le Gall" --keyword waves
decker typeset paper.dkw --date none          no date in the metadata
```

If your thesis has its [chapters in files](write/chapters.md), you can typeset one chapter. It keeps the numbers it has
in the thesis:

```text
decker typeset thesis --chapter tank          the chapter in chapters/tank.md
decker typeset thesis/chapters/tank.md        the same
```

The first time, decker lays out the whole thesis to know where the chapter starts. After that, as long as you only
change that chapter, it lays out the chapter alone, which is quicker. It goes back to the whole thesis by itself when
something else has changed, or when you ask for another edition.

For a blind review, use these two options together:

```text
decker typeset paper.dkw --anonymous --hide-authors
```

- `--anonymous` leaves the title, author, subject, keywords and date out of the metadata. It also removes what cameras
  store in pictures: the owner, the place and the time.
- `--hide-authors` leaves the authors, their institutions and their addresses out of the title block and the headers.

decker doesn't change names in your text, so check the acknowledgments and phrases such as "our earlier work". An anonymous
PDF/A is dated 1 January 2000, because the standard requires a date. PDF/UA requires a title, so it can't be anonymous.

To print the [named values](write/values.md#make-a-variant) from another file, add `--values values-B.toml`.

To print another [edition](editions.md), add `--edition` and its name. `all` leaves nothing out, so it prints the solutions
in an [exam](write/exams.md) too:

```text
decker typeset exam.dkw --edition all -o key.pdf
```

To write them all at once, use `--all-editions`. Each file is named after its edition: here, `exam-questions.pdf`, `exam-booklet.pdf`
and so on. With `-o out/midterm.pdf`, they start with `midterm` and go in `out`.

```text
decker typeset exam.dkw --all-editions
```

If you've made editions of your own, the one with everything in it is left out. It's left out of a presentation too. Ask for it with `--edition all`.

## Copy slides

```text
decker copy other.dks talk.dks                add all the slides from other.dks at the end of talk.dks
decker copy other.dks talk.dks --slides 2,5-7 --after 3
decker copy talk.pptx talk.dks --keep-formatting
decker copy lab.dkl talk.dks --layouts        only the layouts and themes
```

The first file stays as it is, and the second one gets the slides. This does the same as
[Reuse slides…](stage/reuse.md) in decker Stage: pictures, notations and cited entries come too, and the slides take the
layouts with the same names, unless you add `--keep-formatting`. If `talk.dks` has no layout
with that name, the slide keeps its own, and decker tells you.

If `talk.dks` has unsaved work in decker Stage, save it there first. decker won't change it otherwise.

## A file or a folder

```text
decker unpack paper.dkw                       the folder paper
decker pack paper                             paper.dkw
decker pack paper -o sent/paper.dkw --replace
```

Use a [folder](files.md#a-folder-instead-of-a-file) with git, and a file when you want to send something. `pack` only
replaces an existing file if you add `--replace`, and never one that's open in an app. If it can't read the folder, it stops.

## Recover a damaged file

```text
decker recover paper.dkw                      paper (recovered).dkw
```

An interrupted download or a failing disk can damage a `.dkw` or `.dks` file. `recover` saves all the text and pictures it can
still read in a new file, and lists what's lost. The apps do the same when you open a damaged file.

## Checking

```text
decker check paper.dkw
decker info talk.dks
```

`check` lists missing pictures, formulas that don't work, and citations and cross-references that point to nothing. If there
are errors, it ends with exit code 1, so your script can stop there.

For a folder, each problem comes with its file and line, such as `chapters/tank.md, line 42`. If you cite a missing
entry in several places, you get one message that lists them all.

`info` prints a document's outline or a presentation's slides, then the [editions](editions.md) you can give to `--edition`.

## Versions and co-authors

```text
decker versions report.dkw                    list the versions
decker versions report.dkw --save "Sent to the group"
decker versions report.dkw --restore 3fa91c20
decker compare report.dkw                     what changed since the latest version
decker compare report.dkw --since 3fa91c20 -o changes.pdf
```

`compare` lists the changes. With `-o`, it also saves a PDF with the changes marked.

To [work with others](write/versions.md#working-with-others):

```text
decker share report.dkw /shared/report        a folder, or an address that starts with https://
decker send report.dkw
decker receive report.dkw
decker join /shared/report my-copy.dkw
decker merge report.dkw report-ben.docx       a Word file somebody sent back
```

`receive` and `merge` tell you how many changes are waiting, and whether you both changed the same words. `review` lists them and lets you
decide:

```text
decker review report.dkw                      changes, choices and open comments
decker review report.dkw --accept             or --reject: all the tracked changes
decker review report.dkw --keep theirs --choice 2
```

A *choice* is something you both changed outside the text, such as a bibliography entry. Keep `mine`, `theirs` or `both`; without
`--choice`, your answer applies to all of them. To decide on changes one by one, open the document in decker Write.

If the repository asks you to sign in, add `--user` with your user name, and put your access token in the environment variable
`DECKER_TOKEN`. Add `--author` to say who you are. Without it, decker takes the name from the
environment variable `DECKER_AUTHOR`, or else your login name.

## Other formats

```text
decker export paper.dkw --to latex            a folder paper-latex
decker export paper.dkw --to word             paper.docx
decker export paper.dkw --to pandoc
decker export paper.dkw --to typst
decker export exam.dkw --to word --edition all       with the solutions
decker export exam.dkw --to word --edition booklet   the answer booklet
decker export talk.dks --to powerpoint        talk.pptx, with the slides you present
decker export talk.dks --to powerpoint --edition all   the others too, as hidden slides
decker export talk.dks --to png               one picture per slide
decker export talk.dks --to powerpoint --edition short
decker import thesis.tex                      thesis.dkw
decker import thesis.docx -o thesis.dkw
decker import old-talk.pptx                   old-talk.dks
```

If slide numbers and footers were typed on every slide of an old talk, add `--automatic-numbers`. decker then puts one of each
in the layout, so they follow when you move slides.

## Your libraries

```text
decker bibliography                           open your bibliography library
decker bibliography other.bib                 open another file
decker notations                              open your notation library
```

For what you can do there, see [Your bibliography library](library/bibliography.md) and
[Your notation library](library/notations.md).

`decker notations` can also export your symbols and acronyms, or import them from a LaTeX preamble, without opening a window.
If you don't name a file, it uses your library.

```text
decker notations paper.dkw --to latex         paper-notations.tex, a \newcommand for each symbol
decker notations paper.dkw --to typst         paper-notations.typ
decker notations --to latex-table --group waves -o waves.tex
decker notations paper.dkw --import macros.tex
```

`--to` also accepts `typst-table`, and `decker` for a notation file. `--import` lists the commands it can't turn into notations.
If you already use a name for something else, decker keeps yours, unless you add `--replace`.

## When something is wrong

```text
decker doctor                                 check the installation
decker diagnose -o problem.zip                make a file to send with your question
```

`doctor` also lists documents with unsaved work, for example after a crash. Open one in its app, and decker offers to recover
the work.

See [When something goes wrong](trouble.md).
