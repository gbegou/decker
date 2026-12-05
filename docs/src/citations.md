# Citations and bibliography

A deck can cite from a bibliography file, typeset by Typst as in a paper: `@key` in a text
becomes a citation, numbered or author–year depending on the deck's style, and a
**References** box lists what the deck cites.

## Importing a bibliography

In the **Slide** tab, the **Typst** section's **Import bibliography (.bib)…** copies a
BibTeX file (`.bib`), or a Hayagriva file (`.yml`, Typst's own format), into the deck's
`typst/` folder: the deck carries it, and renders the same on every machine. The deck must
have been saved once, so that the file has a folder to be copied into. Under **Bibliography**,
the section then shows how many entries the file has and how many the deck cites;
**Replace…** takes another file, **Remove** stops citing (the file stays in `typst/`).

## The bibliography editor

**Edit bibliography…** (in the same section) opens the deck's `.bib` file as a reference
manager would, reading and writing BibTeX directly:

- the **list** of entries, with a search over authors, titles, years and keys; a blue dot
  marks the entries the deck cites, a **!** those with a required field missing;
- the **form** of the selected entry: its type (article, book, inproceedings, thesis,
  report, online…), its key, the fields of that type, the required ones marked with a star,
  then any other field of the entry; **+ Field** adds one (doi, url, keywords…);
- **+ Entry** for a new one, **Paste BibTeX…** to add the entries of BibTeX text copied
  from a publisher's site or a search engine (a key already taken gets a letter), **Auto**
  for a key made of the first author and the year, **Cite** to insert `@key` where you were
  typing, **Delete**.

Each change is written to the file at once, as in a reference manager: it is not part of
the deck's undo. Changing a key changes the deck's citations of it. What the file holds
besides entries (`@string` abbreviations, `@comment` blocks such as JabRef's, comments) is
kept as it is, and a value written with a `@string` name or a number stays so, so the file
remains usable in JabRef or LaTeX. A deck without a bibliography gets an empty one,
`typst/references.bib`, from **New bibliography** in the editor. A Hayagriva (`.yml`) file
is not edited there: change it in a text editor.

## Citing

Type `@` and the entry's key in any text box, shape or table cell: `As @knuth1984 shows`.
Only keys of the file cite; anything else stays as typed, so an e-mail address
(`me@example.org`) is left alone. In a figure's Typst source, `@key` and `#cite(<key>)` work
as in Typst.

Numbers follow the order of first citation across the whole deck; they do not start again
on each slide: the third source cited in the talk is [3] wherever it appears.

## Style

The **style** selector, under the bibliography's file name, sets how citations and
references look, for the whole deck: IEEE
(`[1]`, the default), APA (`(Knuth, 1984)`), Chicago author–date, Chicago notes, MLA,
Harvard, APS or Nature. Changing it restyles every slide.

## The references

**+ References** adds, on the current slide, a figure listing the cited entries in the
deck's style. It is an ordinary figure whose source calls `#references(title: none)`, after
a line that sets a smaller text size: resize it, move it, or change the source
(`#references(title: [Sources], full: true)` lists every entry of the file, cited or not).

## In `deck.json`

```json
"bibliography": { "file": "refs.bib", "style": "ieee" }
```

The file is `typst/refs.bib` in the deck folder. `style` is one of `ieee`, `apa`,
`chicago-author-date`, `chicago-notes`, `mla`, `harvard-cite-them-right`,
`american-physics-society` and `nature`. A [written document](papers.md) names its
bibliography the same way, in its title block.

## In exports

The PDF shows the citations and references as on the slides. PowerPoint gets the slides'
text as typed (`@knuth1984`), and the References figure as a picture.
