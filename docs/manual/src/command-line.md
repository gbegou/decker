# The command line

The `decker` command does without a window what the apps do: useful for many files, or in a Makefile. A document can
be given as a `.dkw` or `.dks` file, or as a folder. `decker help` lists the commands, and
`decker typeset --help` explains one.


## Open an app

```text
decker write report.dkw
decker stage
decker talk talk.dks
decker library bibliography
```

The file is optional. `decker report.dkw` alone opens the app of the file.

## PDF

```text
decker typeset paper.dkw                      paper.pdf
decker typeset paper.dkw -o out/final.pdf     another place
decker typeset talk.dks                       the handout, a page for each slide
decker typeset talk.dks --of talk             a page for each click
decker typeset talk.dks --of notes            each slide with your notes
```

The PDF is as the document says. These options change it for one file, and leave the document alone:

```text
decker typeset paper.dkw --pages 1-3,7        some pages
decker typeset paper.dkw --standard a-2b      PDF/A, for an archive or a thesis deposit
decker typeset paper.dkw --title "Tides" --author "Ana Le Gall" --keyword waves
decker typeset paper.dkw --date none          no date in the metadata
```

A thesis with its [chapters in files](write/chapters.md) can be typeset one chapter at a time, with the numbers of the
whole:

```text
decker typeset thesis --chapter tank          the chapter in chapters/tank.md
decker typeset thesis/chapters/tank.md        the same
```

For a blind review, two options go together:

```text
decker typeset paper.dkw --anonymous --hide-authors
```

`--anonymous` writes no title, author, subject, keyword or date in the metadata, and takes out what cameras wrote in
the pictures (the owner, the place, the time). `--hide-authors` leaves the authors, their institutions and addresses
out of the title block and the headers. Names in the text stay: check the acknowledgments and phrases such as "our
earlier work". PDF/A demands a date, so an anonymous PDF/A says 1 January 2000. PDF/UA demands a title, so it cannot
be anonymous.

## Copy slides

```text
decker copy other.dks talk.dks                all the slides of other.dks, at the end of talk.dks
decker copy other.dks talk.dks --slides 2,5-7 --after 3
decker copy talk.pptx talk.dks --keep-formatting
decker copy lab.dkl talk.dks --layouts        the layouts and themes only
```

The second presentation is changed, the first is only read. It is
[Reuse slides…](stage/reuse.md) of decker Stage: the pictures, the notations and the entries of the slides come too, and
the slides take the layouts of the same names unless you ask to keep theirs. Save the presentation in decker Stage first: decker
does not change a presentation that has unsaved work.

## A file or a folder

```text
decker unpack paper.dkw                       the folder paper
decker pack paper                             paper.dkw
decker pack paper -o sent/paper.dkw --replace
```

A [folder](files.md#a-folder-instead-of-a-file) is handy with git, a file to send. `pack` refuses a folder it cannot read, and
replaces a file only with `--replace`, never one that is open in an app.

## Recover a damaged file

```text
decker recover paper.dkw                      paper (recovered).dkw
```

A download that stopped or a bad disk can damage a `.dkw` or `.dks` file. `recover` writes another file with every
picture and text that can still be read, and lists what is lost. The apps do the same when you open a damaged file.

## Checking

```text
decker check paper.dkw
decker info talk.dks
```

`check` lists the citations and labels that lead nowhere, the missing pictures and the formulas that fail. It fails
(exit code 1) when a document has errors, so a script can stop there. `info` prints the outline, or the
list of slides.

## Other formats

```text
decker export paper.dkw --to latex            a folder paper-latex
decker export paper.dkw --to word             paper.docx
decker export paper.dkw --to pandoc
decker export paper.dkw --to typst
decker export talk.dks --to powerpoint        talk.pptx
decker export talk.dks --to png               a picture of each slide
decker import thesis.tex                      thesis.dkw
decker import thesis.docx -o thesis.dkw
decker import old-talk.pptx                   old-talk.dks
```

## Your libraries

```text
decker bibliography                           your bibliography library, in its window
decker bibliography other.bib                 another file
decker notations                              your notation library
```

`decker notations` also writes your symbols and acronyms for another program, or takes those of a LaTeX preamble, without
a window. Without a file, it does so with your library.

```text
decker notations paper.dkw --to latex         paper-notations.tex, a \newcommand for each symbol
decker notations paper.dkw --to typst         paper-notations.typ
decker notations --to latex-table --group waves -o waves.tex
decker notations paper.dkw --import macros.tex
```

`--to` also takes `typst-table` and `decker` (a file of notations). `--import` lists what cannot be a notation, and leaves a
name you have already for something else, unless you add `--replace`.

See [Your bibliography library](library/bibliography.md).

## When something is wrong

```text
decker doctor                                 checks the installation
decker diagnose -o problem.zip                a file to send with your question
```

`doctor` also lists the documents whose unsaved work decker keeps, after a crash for example. Open one, and decker offers
its work.

See [When something goes wrong](trouble.md).
