# Notations and acronyms

Define each notation, acronym and abbreviation **once**, and use it in every formula and
text of the deck, in the language of the talk. A deck's notations live in its folder, in
`notations.toml`, a file you can share between decks and [written documents](papers.md).

A notation file holds:

- **notations**: a name, a symbol and units, a description per language;
- **acronyms** (long form at their first use, short afterwards) and **abbreviations**
  (always short), with a short and a long form per language;
- **styles**, templates applied to symbols: vectors in bold or with an arrow, changed in one
  place for every vector;
- **groups**, a tree of sections that heads the lists, and **tags** that select the entries
  a document uses.

This page is about notations with a description, kept in a file. For a few Typst definitions
typed straight into the deck (`#let`), see
[Formulas and figures](formulas.md#typst-definitions-of-your-own).

## In a deck

The **Slide** tab of the side panel has a **Notations** section. To start, either:

- click **Manage notations…** and, in the [notation manager](#the-notation-manager),
  **New notations** to start empty; or
- click **Import notations (.toml)…** to take an existing notation file: it becomes the
  deck's, saved with it as `notations.toml`.

The section then lists the entries, with a search field. Click one to insert it where you
are typing (or to copy it):

- a **notation** goes into formulas by its name: `$velocity = norm(x)$`; a notation with
  arguments is a function. Changing the symbol or a style in the file changes every slide;
- an **acronym** or abbreviation goes into texts as `@name`: `We use @cfd`. An acronym
  prints its long form with the short one at its **first use in the deck**, and the short
  form on the following slides. (Two boxes of one slide that both hold its first use both
  expand it.)

Under the list:

- **language** (shown when the file has several) sets the language of descriptions, list
  titles and acronyms for the deck; a missing translation falls back on the file's default
  language.
- **tags**, when some are checked, keep only the entries with one of them, the untagged
  ones, and what those use.
- **+ Nomenclature** and **+ Acronyms** add a figure listing the notations (symbol,
  description, units) or the acronyms by group. It is an ordinary figure whose source calls
  `#notation-nomenclature(title: none)` or `#notation-acronyms(title: none)`: move it, resize
  it, or give it a title (`title: [Symbols]`).
- **Replace…** takes another notation file in place of the deck's; **Drop** removes the
  notations from the deck.

A name that is both an acronym and a key of the [bibliography](citations.md) cites.

In `deck.json`, the deck keeps only how it uses the file:

```json
"notations": { "language": "fr", "tags": ["thesis"] }
```

## The notation manager

**Manage notations…** (Slide tab, Notations) opens the manager, in the same kind of window as
the [bibliography editor](citations.md#the-bibliography-editor): the list of entries with a
search on the left, the selected entry's form on the right. A deck without notations starts
empty there (**New notations**) or imports a file (**Import a file…**).

- **+ Notation**, **+ Acronym**, **+ Abbreviation**, **+ Style** create an entry, to rename
  and fill in the form. Names are letters only, with an optional prefix (`blq.thickness`).
- A **notation**'s form has its symbol and units, each written for Typst and for LaTeX (the
  LaTeX side follows what you type for Typst until you give it its own), its style, its
  number of arguments (`#1`, `#2`… in the symbol make it a function), its description in
  each language, and its group, sort key (**sort as**) and tags. The symbol is shown as
  typeset.
- An **acronym**'s form has its short and long forms and its description in each language,
  and whether it is an abbreviation.
- A **style**'s form has its template (`#1` is the symbol) and description.
- **Groups and languages** shows the languages (codes separated by commas, the default
  first) and the groups: their key (a dot makes a subsection, `symbols.greek`) and their
  title in each language; **+ Group** adds one. Entries follow a renamed group; those of a
  removed group go to its parent.
- **Insert** puts the entry where you were typing; **Delete** removes it, unless another
  entry still uses it; **Export…** writes the notations as a file, for another deck or
  document: the notation file (`.toml`), LaTeX (`.tex`) or a Typst module (`.typ`), by the
  extension you choose.

Each change is applied at once and can be undone like any edit of the deck. A change that
would leave the notations invalid (a reference to an entry that does not exist, a name used
twice, an entry that refers to itself) is refused with the reason, and stays in the form to
correct. Renaming an entry renames it where the others refer to it, and a renamed acronym
in the deck's texts; a renamed notation is not renamed inside the deck's formulas.

## The notation file

Entries refer to each other with `@{name}`: the Reynolds number based on the boundary-layer
thickness uses the notation of the thickness, and follows its changes.

```toml
languages = ["en", "fr"]  # the first one is the default

[styles.vect]
template = { latex = '\boldsymbol{#1}', typst = 'bold(#1)' }

[groups.symbols]
title = { en = "Symbols", fr = "Symboles" }

[notations.velocity]
group = "symbols"
style = "vect"
symbol = 'u'
description = { en = "Velocity", fr = "Vitesse" }
units = { latex = '\si{\metre\per\second}', typst = 'm/s' }

[notations.norm]
arguments = 1
symbol = { latex = '\left\lVert #1 \right\rVert', typst = 'lr(|| #1 ||)' }

[acronyms.cfd]
short = { en = "CFD", fr = "MFN" }
long = { en = "computational fluid dynamics", fr = "mécanique des fluides numérique" }

[abbreviations.wrt]
short = "w.r.t."
long = "with respect to"
```

A field written per format (`symbol`, `units`, `template`) is a string, the same for Typst
and LaTeX, or a table with one string each. A field written per language (`description`,
`title`, `short`, `long`) is such a value in the default language, or a table with one per
language. Names are letters only, two or more. `examples/notations.toml` in the repository
is a fuller example.

### Prefixes

A name may carry one prefix: `blq.thickness` and `jet.thickness` are two notations, used as
`$blq.thickness$` and `$jet.thickness$` (and `@blq.bl` for an acronym). Short names can then
be reused from one family of notations to another. In the file they are written under their
prefix:

```toml
[notations.blq.thickness]
symbol = { latex = '\delta', typst = 'delta' }

[notations.jet.thickness]
symbol = 'b'
```

Other entries refer to them as `@{blq.thickness}`. A prefix is not a group: groups order the
lists, prefixes name the notations. LaTeX has no prefixes, so there the command is the name
in one word, `\blqthickness` (and `\ac{blqbl}`); two names that give the same word are
refused. In Typst, `blqthickness` works too.

## LaTeX

Journals mostly want LaTeX sources, so the notations go both ways.

**From LaTeX.** In the manager, **LaTeX** then **Import LaTeX…** reads an existing preamble,
package or document:

- the commands (`\newcommand`, `\renewcommand`, `\providecommand`, `\DeclareRobustCommand`,
  `\def`, `\DeclareMathOperator`) become notations, their arguments kept;
- the nomenclature entries (`\nomenclature{$\velocity$}{Velocity\nomunit{…}}`) give them
  their description and units, matched by the command or by its definition;
- the acronyms of acro (`\DeclareAcronym`) and glossaries (`\newacronym`,
  `\newabbreviation`) become acronyms and abbreviations.

Before importing, name under **styles to import** the commands of one argument to import as
**styles** (`vect` for `\newcommand{\vect}[1]{\boldsymbol{#1}}`): a command written
`\vect{u}` then becomes the symbol `u` in the style `vect`. The imported notations and
acronyms can go to a group each (**group of the notations**, **group of the acronyms**). A
command that uses another imported command refers to it, and follows its changes.

The Typst side of each text is written from the LaTeX one (Greek letters, fractions,
accents, fonts, delimiters, operators, common siunitx units), and checked: a symbol that
does not typeset is listed **to review**, as are the notations without a nomenclature
entry, whose description is to write. What is not imported is listed with the reason: a
command with an optional argument, a name with digits or a single letter, a definition that
is programming rather than a symbol, a name already taken. One undo takes an import back.

**To LaTeX.** **Export…** to a `.tex` file writes what the deck uses of the notations, in
its language: a command per style and per notation, usable in text and math
(`\newcommand{\velocity}{\ensuremath{\vect{u}}}`), and the lists, for the packages chosen
under **LaTeX**:

- **nomencl and acro** (the default): `\notationnomenclature` declares the nomenclature
  entries, with the groups as headings; acronyms are `\ac{cfd}`; `\notationacronyms` prints
  their lists.

  ```latex
  \usepackage{nomencl} \makenomenclature
  \usepackage{acro}
  \input{notations}
  ...
  \notationnomenclature \printnomenclature
  \notationacronyms
  ```

- **glossaries-extra**: one glossary per group, sorted without an external tool; acronyms
  are `\gls{cfd}`; `\notationglossaries` prints every list.

  ```latex
  \usepackage[nomain]{glossaries-extra}
  \input{notations}
  ...
  \notationglossaries
  ```

The list headings use `\notationtoplevel` (`section`) and `\notationsublevel`
(`subsection`): define them before `\input` to change them. Export to a `.typ` file writes
the Typst module instead, to `#import` in any Typst document.

## Elsewhere

- The **Typst export** of a deck writes `notations.typ`, the module generated from the file,
  next to `main.typ`, with the file itself (see [Exporting](export.md#typst)).
- A [written document](papers.md) uses the `notations.toml` of its folder the same way, and
  its LaTeX export writes `notations.tex`.
- From the command line, `deck-convert notations notations.toml` checks a file and names
  every problem with its entry; `-o notations.typ` writes the Typst module and
  `-o notations.tex` the LaTeX file (`--glossaries` for glossaries-extra,
  `--definition providecommand` for the defining command), with `--language fr` and
  `--tag thesis` (repeatable). `deck-convert notations-import preamble.tex -o
  notations.toml --style vect` imports a LaTeX file (`--into` adds to an existing file,
  `--group` and `--acronym-group` name the groups of what is imported, `--language` the
  language of its descriptions). `examples/preamble.tex` is a preamble to try. See
  [The converter command line](converter.md).
