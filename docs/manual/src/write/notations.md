# Notations and acronyms

A **[notation](../glossary.md#notation)** is a symbol with a name. You write `amplitude` in a formula and decker prints *θ₀*. If a
referee asks for *A* instead, you change it in one place.

An **acronym** prints in full the first time you use it, and short after that.

You'll find both in the manager, under **View, Notations**.

![The notations manager](../images/write-notations.png)

## Adding one

Click **New notation** and fill in:

- **Type**: notation, acronym or abbreviation.
- **Name**: what you'll type in your formulas. Use at least two letters from a to z, capitals or not, with no accents, digits or
  spaces, because the name also becomes a LaTeX command. You can put one prefix before a dot, as in
  `flow.speed`; it follows the same rule.
- **Typst symbol**: what prints, written like [a formula](formulas.md). decker uses the **LaTeX symbol** when you
  export to LaTeX.
  For `Re`, `Pr`, `Ma` or `Nu`, type the same two letters: they print upright, as they should.
- **Arguments**: how many things the notation takes in parentheses. In the symbol, `#1` stands for the first one. For
  a vector, write the symbol `bold(#1)`, and `vect(u)` prints a bold *u*.
- **Units**: type them as they come, like `kg m^-3`, `m^2/s` or `W/(m^2 K)`. decker raises the powers.
- **Meaning**: what the list of symbols says about it. A formula goes between dollar signs, as in `Work of $stress$`.
  LaTeX and Word get the formula too.

If decker can't read one of your notations, it leaves that one out, or prints its name, and keeps the others.
**View, Problems** tells you which one, and why. This happens when a symbol uses a name that doesn't exist, for example.

## Using them

In a formula, type the name. For an acronym, type **@** and its name in the text, or click **Insert** in the
manager.

To print them all with their meanings, choose **Insert, List of symbols** or **Insert, List of acronyms**. Entries
without a group come first, then each group. Inside a group, they come as you see them in the notations window:
move one with **Move up** and **Move down**.

You can also have them in alphabetical order, or in the order you first use them: change **Symbol list order** in the
[layout](layout.md#changing-the-layout). Alphabetical order goes by symbol, not by name. To place one elsewhere, give
it a `sort` text in the [notations file](../source.md#the-notations-file). The title is **Symbol list title**, in the
layout too.

With **Symbol links** checked in the [layout](layout.md#changing-the-layout), each symbol in your formulas links to its
line in the list, in the PDF and in LaTeX.

To give a name to a number rather than to a symbol, see [Named values](values.md).

## Renaming one

**Rename** changes the name everywhere, in your text and your formulas. It handles subscripts too: if you
rename `period` to `swing`, `period_0` becomes `swing_0`.

## Several languages

Say you're writing a thesis in French and a paper in English, with the same notations. Click **Languages** to add a
language, and each notation gets a field for each one: "Period" and "Période". decker prints the one that matches your
document's language. If you leave a field empty, it uses the first language's text.

## From LaTeX

If you already have a LaTeX preamble, click **Import from LaTeX…** and paste it in. **Read preamble** finds the
`\newcommand` and `\newacronym` lines, and you tick the ones you want.

![Commands read from a LaTeX preamble](../images/write-notations-latex.png)

## Your library

As with the bibliography, you can keep one notation library for all your documents: click **Library** and choose a
file. When you add a notation from it, decker copies it into the document. **Open library** opens it in
[its own window](../library/notations.md).

You can also go the other way. Notations that your library doesn't have, or has in another version, show **Send to library**:
click it to copy yours there. This replaces the library's version. To copy everything the library doesn't have yet, click
**Send missing to library** at the top.
