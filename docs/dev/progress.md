# Progress

What works today and what does not. Written on 22 December 2026 from the code and the running programs, and
corrected on 1 January 2027.
What comes next, in order, is in the [roadmap](roadmap.md); how each part was built is in the
[notes of the time](history.md).

## What works

| Part | State |
|---|---|
| decker Write | Used for whole papers: text, formulas, figures, tables, drawings, citations, notations, spelling, review, versions, sharing |
| decker Stage | Slides, builds, layouts and themes, video, PowerPoint in and out |
| decker Talk | Two windows, pen, covers, rehearsal, any PDF |
| decker Library | The bibliography, the notations and the pictures of a person, DOI lookup, proposals of an assistant |
| Formats | LaTeX with the journals' classes, Word (with tracked changes both ways), pandoc, Typst, PowerPoint. CI gives each to the programs it is for |
| PDF | Pages or slides chosen, archives and accessibility (checked by veraPDF), metadata, an anonymous file |
| Long documents | Typeset by parts; chapters in files of their own; numbers that wait until they are asked; layouts for a thesis and a book |
| Under the hood | The source beside the pages, as decker keeps it or as Typst; labels in the margin |
| Python and macros | Documents and slides; extensions; decker's own Python, downloaded at a click. Not on PyPI |
| Assistants (`decker mcp`) | Tried with the protocol's inspector, never with an assistant's own program |
| Linux | Installer built, installed and used by CI |
| Windows | The same, with Rust's GNU toolchain. With Microsoft's (MSVC), the checks pass; no installer is made |
| macOS | The checks pass in CI, which makes the disk image and starts each app. **No person has used them there** |

## Known limits

Decided or accepted, so that nobody hunts them as bugs. The bugs found by the audits are in `audits/`.

**Write**

- A formula that fails is shown in red, alone. A piece of Typst that fails sets its whole block aside until it is
  corrected.
- The LaTeX class is edited in the source; there is no field for it.
- `definitions.typ` is edited in another program. The export as a Typst project leaves out `fonts/` and the
  template of the layout.
- From a web page, pictures are dropped. Word's equations on the clipboard are not read (in a file they are).
- An entry is fetched by its DOI only when the person asks, after a question the first time. decker makes no other
  connection but those of sharing and the download of its own Python ([the network](architecture/managers.md#the-network)).

**Stage and Talk**

- Slides have no labels and nothing numbered, so nothing on a slide can be referred to by `@`.
- Stage has no manager for the entries of a presentation: it opens the person's library, in decker Library. It has the one for notations.
- A video in a PDF is not played.
- A build cannot be dragged in its timeline.
- A selection of text stays in one text: it cannot cross the cells of a table.

**Everywhere**

- The installers are not signed.
- On a Mac, the web inspector is missing.
- The interface is in English, and in French as a first draft. The manual, the help of the commands and the messages of Typst are in English only.

What the old decker had and this one has not is in [parity](parity.md).

## Tests

`node kit/check.mjs` runs all that needs no window: Rust, the front end's units, the Python package, the
documentation. `npm run e2e` drives each app in a browser and `npm run smoke` the real programs;
`kit/tests/outside/run.sh` gives the exports to the programs they are for. CI runs all three.
[Building and testing](building.md) explains them.
