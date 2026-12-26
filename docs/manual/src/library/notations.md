# Your notation library

**decker Notations** is the window of a file with all the symbols and acronyms you use, from which each document takes
its own. It needs no document.

![A notation library](../images/library-notations.png)

Open it like the [bibliography](bibliography.md#opening-it): **decker Notations** in the menu of the system,
**Insert, Notation library** in decker Write and decker Stage, or `decker notations` in a terminal.

What a notation is, its form and its languages are explained in
[Notations and acronyms](../write/notations.md): the form is the same here.

## What it does

- **Search** looks in the names, the symbols and the descriptions, in every language.
- **Groups** put together the symbols of a subject; the list and the exports follow their order.
- **Languages** adds a language to the whole library. A text left empty takes that of the first language.
- **Same symbol, different meanings** at the top names the entries printed alike. It is for you to judge: two of them
  may never meet in one paper.
- **Import from LaTeX…** reads the `\newcommand` and `\newacronym` of a preamble. Tick what you want.
- **Used in**, on an entry, shows that the open document uses it.

## With a document

**Insert** puts the symbol or the acronym where the cursor is in the document named at the top, and copies the entry
into it, with what it needs.

## Exporting

**Export…** writes all the entries, or a group:

| | |
|---|---|
| decker notations | another library, or the `notations.toml` of a document |
| LaTeX preamble | `\newcommand` for each symbol, `\newacronym` for each acronym |
| Typst definitions | a `#let` for each |
| LaTeX table, Typst table | symbol, description, unit: a nomenclature to put in a paper |

**Copy** puts the text on the clipboard instead of in a file. [The command line](../command-line.md#your-libraries) does the
same for many files.
