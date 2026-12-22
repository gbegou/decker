# Progress

What works today and what does not. Written on 22 December 2026 from the code and the running programs.
What comes next, in order, is in the [roadmap](roadmap.md); how each part was built is in the
[notes of the time](history.md).

## What works

| Part | State |
|---|---|
| decker Write | Used for whole papers: text, formulas, figures, tables, drawings, citations, notations, spelling, review, versions, sharing |
| decker Stage | Slides, builds, layouts and themes, video, PowerPoint in and out |
| decker Talk | Two windows, pen, covers, rehearsal, any PDF |
| Formats | LaTeX with the journals' classes, Word (with tracked changes both ways), pandoc, Typst, PowerPoint |
| Python and macros | Documents and slides; not on PyPI |
| Assistants (`decker mcp`) | Tried with the protocol's inspector, never with an assistant's own program |
| Linux | Installer built, installed and used by CI |
| Windows | The same, with Rust's GNU toolchain. MSVC was never tried |
| macOS | **Never run**: neither the programs nor the installer |

## Known limits

Decided or accepted, so that nobody hunts them as bugs. The bugs found by the audits are in `audits/`.

**Write**

- A formula or a piece of Typst that fails sets its whole block aside, in red, until it is corrected.
- A picture that is damaged (not missing) stops the whole document from being typeset: Typst gives no place for that
  error.
- Institutions of the authors and the LaTeX class are edited in the source; there is no field for them.
- `definitions.typ` is edited in another program. The export as a Typst project leaves out `fonts/` and the
  template of the layout.
- From a web page, pictures are dropped. Word's equations on the clipboard are not read (in a file they are).
- Works are not fetched by DOI: decker makes no connection.

**Stage and Talk**

- A formula or a citation inside a text is written in the source, not on the slide.
- Stage has no manager of works or notations: they come from the files of the presentation.
- A video in a PDF is not played.
- A build cannot be dragged in its timeline.
- A selection of text stays in one text: it cannot cross the cells of a table.

**Everywhere**

- The installers are not signed.
- On a Mac, a double-click on a file does not open it yet, and the web inspector is missing.
- The interface is in English only.

What the old decker had and this one has not is in [parity](parity.md).

## Tests

`node kit/check.mjs` runs all that needs no window: Rust, the front end's units, the Python package, the
documentation. `npm run e2e` drives each app in a browser and `npm run smoke` the real programs; CI runs both.
[Building and testing](building.md) explains them.
