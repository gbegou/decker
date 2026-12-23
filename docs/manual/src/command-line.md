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

See [Your bibliography library](library/bibliography.md).

## When something is wrong

```text
decker doctor                                 checks the installation
decker diagnose -o problem.zip                a file to send with your question
```

See [When something goes wrong](trouble.md).
