# Notations and acronyms

Define each notation, acronym and abbreviation **once**, and use it in every formula and
text of the deck, in the language of the talk. A deck's notations live in its folder, in
`notations.toml`, a file you can share between decks and documents.

A notation file holds:

- **notations**: a name, a symbol and units, a description per language;
- **acronyms** (long form at their first use, short afterwards) and **abbreviations**
  (always short), with a short and a long form per language;
- **styles**, templates applied to symbols: vectors in bold or with an arrow, changed in one
  place for every vector;
- **groups**, a tree of sections that heads the lists, and **tags** that select the entries
  a document uses.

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

## In a deck

The **Slide** tab's **Notations** section imports a notation file
(**Import notations (.toml)…**): it becomes the deck's, saved with it as `notations.toml`.
The section then lists the entries, with a search field. Click one to insert it where you
are typing (or to copy it):

- a **notation** goes into formulas by its name: `$velocity = norm(x)$`; a notation with
  arguments is a function. Changing the symbol or a style in the file changes every slide;
- an **acronym** or abbreviation goes into texts as `@name`: `We use @cfd`. An acronym
  prints its long form with the short one at its **first use in the deck**, and the short
  form on the following slides. (Two boxes of one slide that both hold its first use both
  expand it.)

**language** sets the language of descriptions, list titles and acronyms for the deck; a
missing translation falls back on the file's default language. **tags**, when some are
checked, keep only the entries with one of them, the untagged ones, and what those use.

**+ Nomenclature** and **+ Acronyms** add a figure listing the notations (symbol,
description, units) or the acronyms by group, an ordinary figure whose source is
`#notation-nomenclature(title: none)` or `#notation-acronyms(title: none)`.

A name that is both an acronym and a key of the [bibliography](citations.md) cites.

## Elsewhere

- The **Typst export** writes `notations.typ`, the module generated from the file, next to
  `main.typ`, with the file itself.
- From the command line, `deck-convert notations notations.toml` checks a file and names
  every problem with its entry; `-o notations.typ` writes the Typst module
  (`--language fr`, `--tag thesis`), to `#import` in any Typst document.
- The LaTeX fields of the file are kept as they are: the LaTeX export and import, and
  editing the entries in decker, are next.
