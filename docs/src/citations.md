# Citations and bibliography

A deck can cite from a bibliography file, typeset by Typst as in a paper: `@key` in a text
becomes a citation, numbered or author–year depending on the deck's style, and a
**References** box lists what the deck cites.

## Importing a bibliography

In the **Slide** tab, the **Typst** section's **Import bibliography (.bib)…** copies a
BibTeX file (`.bib`), or a Hayagriva file (`.yml`, Typst's own format), into the deck's
`typst/` folder: the deck carries it, and renders the same on every machine. The deck must
have been saved once, so that the file has a folder to be copied into. The section then
shows how many entries the file has and how many the deck cites; **Replace…** takes another
file, **Remove** stops citing (the file stays in `typst/`).

## Citing

Type `@` and the entry's key in any text box, shape or table cell: `As @knuth1984 shows`.
Only keys of the file cite; anything else stays as typed, so an e-mail address
(`me@example.org`) is left alone. In a figure's Typst source, `@key` and `#cite(<key>)` work
as in Typst.

Numbers follow the order of first citation across the whole deck, slide by slide, not
slide by slide on their own: the third source cited in the talk is [3] wherever it appears.

## Style

The **style** selector sets how citations and references look, for the whole deck: IEEE
(`[1]`, the default), APA (`(Knuth, 1984)`), Chicago author–date, Chicago notes, MLA,
Harvard, APS or Nature. Changing it restyles every slide.

## The references

**+ References** adds, on the current slide, a figure listing the cited entries in the
deck's style. It is an ordinary figure whose source is `#references(title: none)`: resize
it, move it, or change the source (`#references(title: [Sources], full: true)` lists every
entry of the file, cited or not).

## In `deck.json`

```json
"bibliography": { "file": "refs.bib", "style": "ieee" }
```

The file is `typst/refs.bib` in the deck folder.

## In exports

The PDF shows the citations and references as on the slides. PowerPoint gets the slides'
text as typed (`@knuth1984`), and the References figure as a picture.
