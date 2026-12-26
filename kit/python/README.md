# decker-kit: decker from Python

Script your decker documents the way you script anything else in Python: open a folder,
read the blocks, change them, typeset, save, export. Every change you make goes through the
same code as a person's edit in decker Write, so it is checked, it can be undone, it is
tracked when tracking is on, and the PDF is typeset exactly as in the app.

```python
import decker

with decker.open("report") as doc:
    doc.append_markdown("## Results\n\nThe fit is good, see @fig:fit.")
    for fig in doc.figures():
        print(fig.label, fig.caption)
    doc.save()
    doc.export_pdf("report.pdf")
```

The package is pure Python (3.10 or later), has no dependency, and talks to the `decker`
program, which does the work. It is *not* a second implementation of decker: if the program
is not there, nothing works.

## Install

The package is not on PyPI yet. Install it from a checkout of the repository:

```
pip install ./kit/python              # the package
pip install "./kit/python[plot]"      # and matplotlib, for decker.plot
```

For macros there is nothing to install: the apps bring the package with them.

The `decker` program must be installed too. The package looks for it in this order:
the `DECKER_BIN` environment variable, `decker` on your `PATH`, then `kit/target/release` and
`kit/target/debug` of a checkout of the repository (`cargo build -p decker` makes it).
If it is nowhere, you get `decker.ProgramNotFound` with these instructions.

The version of the package and of the program must match (they check each other when the
first document is opened, and `decker.VersionMismatch` says which version is wanted).

## Open, read

```python
doc = decker.open("report.dkw")       # a .dkw file, the folder, or its document.md
doc = decker.open("thesis", chapter="tank")   # one chapter kept in a file, alone
doc.path, doc.folder                  # the file you named; the folder the work happens in
doc.title                             # "Tank runs, March"
doc.blocks                            # every block, in order
doc.headings(), doc.figures(), doc.tables(), doc.paragraphs()
doc.chapters                          # the title, the file and the blocks of each
# What another program, or another document of the script, just wrote is read at once, except inside a step.
doc.keep_in_files(), doc.keep_in_main()   # all the chapters, or those given
doc.block("fig:tank")                 # by label, or by number
doc.references()                      # [Reference(label="fig:tank", block=...)]
doc.citations()                       # [Citation(keys=["smith2020"], block=...)]
doc.find("Reynolds", whole_words=True)
doc.measures()                        # text width, font and size, in points
doc.diagnostics()                     # what decker finds wrong: "warning: ..."
```

Blocks are objects of a class for their kind (`decker.Paragraph`, `decker.Heading`,
`decker.Figure`, `decker.Table`, `decker.Equation`…). A block is a *handle*: it names the
block in the document, and reading `block.text` reads the document as it is now. `block.data`
gives the raw record, a copy, for what the properties do not offer. Words come back as plain
text: a formula as `$a + b$`, a citation as `[@key]`.

## Change

```python
heading, first, second = doc.blocks[:3]
first.text = "New words."             # plain words: no Markdown is read here
first.style(bold=True)
second.remove()
doc.append_markdown("A *rich* paragraph with $x^2$ and [@smith2020].")
doc.append_table([["Run", "Speed"], [1, 0.5]], header_rows=1, caption="Runs.", label="tbl:runs")
doc.append_equation("a^2 + b^2 = c^2", label="eq:pythagoras")
doc.table("tbl:runs").cell(1, 1).text = "0.52"
doc.table("tbl:runs").column(1).align = "right"
doc.replace_all("colour", "color")
doc.add_comment(heading, "Shorter?")
```

`append_table` also takes a pandas `DataFrame` (pandas is not imported by the package).
Changes are **queued** and sent together before the next thing that reads, saves or exports;
if decker refuses one, `decker.Refused` is raised there, with decker's sentence.

### One step to undo

```python
with doc.step("Update the numbers"):
    for row in doc.table("tbl:runs"):
        row[1].text = f"{float(row[1].text):.1f}"
```

Everything in the block is one *Undo* in decker Write. If the block raises, everything it did
is undone and the exception goes on. Without a `step`, a group of queued changes is sent as
one step anyway: either all of it happens, or none.

### Figures from matplotlib

```python
from decker import plot

fig, ax = plot.figure(doc, width=0.8, aspect=0.6)   # 80 % of the text width
ax.plot(t, y)
ax.set_xlabel("$t$ (s)")
doc.figure("fig:decay").set_picture(fig)            # or doc.append_figure(fig, label=...)
```

The figure is as wide as the text it will be printed in, draws in the document's font at the
document's size, and keeps its text as text, so labels print as big as the words around
them. A picture of the same name replaces the earlier one in `figures/`: running the script
twice leaves one file. `set_picture` also takes a path or `bytes`.

## Save, export, look

```python
doc.save()                            # packs the file again (or writes the folder)
doc.save(overwrite=True)              # also when someone else changed the file meanwhile
doc.save_copy("report-v2.dkw")        # another file, or a folder; this one stays open
doc.export_pdf("report.pdf")          # settles the pages first
doc.export_pdf("review.pdf", anonymous=True, hide_authors=True)      # for this file only
doc.export_pdf("tank.pdf", chapter="tank")
doc.export_pdf("part.pdf", pages="1-3, 7", metadata={"title": "Part one", "date": "none"})
doc.check_pdf(standard="ua-1")        # what keeps it from being an accessible PDF
doc.set_metadata(file={"subject": "Tides"})   # kept in the document, for every export
doc.export("report-latex", "latex")   # "latex", "word", "pandoc", "typst"
doc.page_png(0, dpi=144, path="p1.png")
doc.page_count
```

Nothing is saved unless you call `save()`. Closing a document (the end of a `with` block)
without saving keeps your changes as a recovery copy on this computer, which Write offers
the next time it opens it here; `decker.open` drops it unless you ask for `recover=True`.

## Macros

A macro is a Python file that works on the document you have open in decker Write or Stage. Choose
**Macros > New macro…**, give it a name and a starting point (a commented starter, or an example:
redraw the figures, check the numbers in the text against `results.json`, make a slide for each
picture), and open the file in your own editor. The first lines in quotes are its name and its
description in the menu.

```python
"""Add a conclusion

Appends a heading and a paragraph.
"""
import decker

doc = decker.current()          # the document you have open, with your selection
doc.append_markdown("## Conclusion\n\nThe results hold.")
print("done")                   # shows in the Macros panel
```

Choose it in the **Macros** menu. What it changes shows at once, and one **Undo** takes back
everything it did. If it fails, the document is put back as it was and the panel shows the Python
error with its line. **Macros > Stop macro** does the same. Editing is paused while a macro runs.

Macros live in the `macros` folder of your decker settings (shown by **Open macros folder**) and in
a `macros` folder beside the document. A macro is a program that runs with your rights and can
change any of your files; decker asks once, for a document that comes with its own macros, before
it runs one. The Python is found by itself (a `.venv` beside the document first); choose another in
the panel. It needs Python 3.10 or newer; the `decker` package comes with the apps.

## Presentations

`decker.open("talk")` on a presentation folder gives a `decker.Presentation`:
`slide_count`, `export_pdf(path, of="handout")` with the options above, `set_metadata(...)`, `export(path, "powerpoint"|"png"|"svg"|"typst")`, `slide_png(n)`,
`save()`. Slides are editable too: `pres.slides`, `pres.add_slide(layout=...)`, `slide.placeholder("title").text = ...`,
`slide.add_picture(path)`, `slide.duplicate()`, `slide.move(to)`, `slide.visibility = ...`; `pres.step()` groups changes.

Slides and their formatting go from one presentation to another:

```python
pres.insert_from("old-talk.dks", [2, 5], after=pres.slides[0])  # with their pictures, notations and entries
pres.insert_from("their-talk.pptx", formatting="theirs")              # all of them, with their layouts and themes
pres.not_brought                                                # what could not come along, by kind
pres.save_layouts("lab.dkl")                                    # the layouts and themes, as a file
pres.apply_layouts("lab.dkl")                                   # or any other presentation
decker.create_presentation("new.dks", title="Tides", layouts="lab.dkl")
```

Every kind of element can be added: `slide.add_text`, `add_math` (or `add_formula`), `add_shape("star")`
(rectangle, ellipse, line, arrow, triangle, diamond, pentagon, hexagon, star, callout, block arrow),
`add_image` (or `add_picture`), `add_video(path)`, `add_figure(typst_markup)`, `add_table([["Run", "Height"], ["1", "2.5 m"]])`,
`add_outline()` (the sections) and `add_references()`. Without a place, an element goes where Stage puts one.

Builds, click by click:

```python
formula.appear(1)                          # hidden as the slide comes in, fades in at click 1
formula.move_to(2, x=300, rotation=90, seconds=1, easing="linear")
formula.color_at(3, "accent", back_at=4)  # the emphasis of a term, then its own color again
formula.disappear(5, after=True)           # after the build before it ends
formula.steps                              # what it has, as the program holds it
bullets.reveal("paragraphs")               # one paragraph a click, the first at click 1
table.reveal("rows", start=0)              # one row a click, the first there from the start
figure.reveal("steps", steps=3)            # a Typst figure reads its step in the variable `step`
table.reveal(None)                         # whole again
```

Each call checks what it is given before anything is sent (a click from 1, a color `#rrggbb` or the name of one of the theme (`accent`, `quiet`, `text`, `background`, `color1` to `color5`, or lighter and darker: `accent+40`, `accent-25`), an easing among
`ease`, `linear`, `ease in`, `ease out`) and is one step of undo; inside `pres.step(...)`, a failure undoes the
whole block. The macro `examples/macros/curves_one_per_click.py` makes a cetz-plot plot
draw one curve more at each click (`if step >= 2 { plot.add(…) }`), in one element.

## What it costs, what it does not do

- One `decker host` process per Python process, started with the first document, ended with
  the last. Starting it takes well under a second.
- A document is read as a whole (one call), and kept until you change it.
- Not yet: adding entries to the bibliography files (`[@key]` in Markdown works; `doc.entries()` and
  `doc.notations()` read them).

## Development

```
cd kit && cargo build -p decker        # the program the tests drive
cd python && python3 -m pytest             # skipped, with a message, if it is not built
```

The Python types of the messages (`decker/_wire/types.py`) are generated from the Rust
types, as the TypeScript ones are. After changing a message in `decker-host`:

```
cd kit
cargo run -p decker-host --example wire     # writes the TypeScript and decker/_wire/schema.json
python3 python/tools/wire.py                # writes decker/_wire/types.py
```

Tests fail when either is out of date. How it is built, and why: `docs/dev/python.md`.

To let an AI assistant edit your documents rather than script them, see `decker mcp` in
`docs/manual/src/assistant.md`: it needs no Python.
