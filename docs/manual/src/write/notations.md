# Notations and acronyms

A **notation** is a symbol with a name. You write `amplitude` in a formula and *θ₀* is printed. If a
referee asks for *A*, you change it in one place.

An **acronym** prints in full the first time, and short after that.

**View, Notations** opens the manager.

![The notations manager](../images/write-notations.png)

## Adding one

**New notation**, then:

- **Kind**: notation, acronym or abbreviation.
- **Name**: what you will type. Letters only, without spaces.
- **Symbol in Typst**: what is printed, written as [a formula](formulas.md). **Symbol in LaTeX** is used
  when you export.
- **Number of arguments**: for a notation such as a vector, `#1` stands for what is between the
  brackets: with the symbol `bold(#1)`, `vect(u)` prints a bold *u*.
- **Units**, **What it stands for**: for the list of symbols.

## Using them

In a formula, type the name. An acronym is put in the text by typing
**@** and its name, or with **Insert** in the manager.

**Insert, List of symbols** and **Insert, List of acronyms** print them all, with what they stand for.

## Changing one

**Rename** changes the name everywhere it is used, in the text and in formulas. Check the formulas
afterwards: a name with an index attached, such as `period_0`, is not renamed in this version, and the
formula then shows an error. Correct it there, or choose names that you use without an index.

## Several languages

A thesis in French and a paper in English can share their notations. **Languages** adds a language; each
notation then has a field for each: "Period" and "Période". The language of the document decides which is
printed. A text left empty takes that of the first language.

## From LaTeX

**Import from LaTeX…** reads the `\newcommand` and the `\newacronym` of a preamble. Paste them, click
**Read it**, tick what you want.

![Commands read from a LaTeX preamble](../images/write-notations-latex.png)

## Your library

As for the bibliography, a library of notations can be shared by all your documents: **Library**, then
choose a file. Notations you add from it are copied into the document. **Open library** shows it in
[its own window](../library/notations.md).
