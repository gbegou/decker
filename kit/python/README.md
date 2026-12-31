# decker-kit: decker from Python

Use Python to open a decker document, read it, change it, save it and export it. Your changes
work just as if you'd made them in decker Write: they're checked, you can undo them, they're
tracked when tracking is on, and the PDF looks exactly the same.

```python
import decker_kit as decker

with decker.open("report") as doc:
    doc.append_markdown("## Results\n\nThe fit is good, see @fig:fit.")
    for fig in doc.figures():
        print(fig.label, fig.caption)
    doc.save()
    doc.export_pdf("report.pdf")
```

The package is pure Python (3.10 or later) with no dependencies. It talks to the `decker`
program, which does the work, so you need that installed too.

You install `decker-kit` and import `decker_kit`, because another project on PyPI already has the name
`decker`. The examples say `import decker_kit as decker`, to keep the lines short.

## Install

The package isn't on PyPI yet. Install it from a clone of the repository:

```
pip install ./kit/python              # the package
pip install "./kit/python[plot]"      # and matplotlib, for decker.plot
```

You don't need this for macros: the apps come with the package.

The package looks for the `decker` program in this order: the `DECKER_BIN` environment variable,
`decker` on your `PATH`, then `kit/target/release` and `kit/target/debug` in a clone (run
`cargo build -p decker` to build it there). If it can't find it, you get `decker.ProgramNotFound`,
with these instructions.

The package and the program should come from the same version. They compare what they know when you open your first
document. A newer program is fine; if it no longer understands the package, you get `decker.VersionMismatch`, which says
what differs, where each one is and how to update them.

## Open, read

```python
doc = decker.open("report.dkw")       # a .dkw file, the folder, or its document.md
doc = decker.open("thesis", chapter="tank")   # one chapter kept in a file, alone
doc.path, doc.folder                  # the file you opened; decker's working folder
doc.title                             # "Tank runs, March"
doc.blocks                            # every block, in order
doc.headings(), doc.figures(), doc.tables(), doc.paragraphs()
doc.chapters                          # each with its title, file and blocks
# If another program (or another document in your script) changes a file, you see it at once, except inside a step.
doc.keep_in_files(), doc.keep_in_main()   # all chapters, or the ones you give
doc.block("fig:tank")                 # by label, or by number
doc.references()                      # [Reference(label="fig:tank", block=...)]
doc.citations()                       # [Citation(keys=["smith2020"], block=...)]
doc.find("Reynolds", whole_words=True)
doc.measures()                        # text width, font and size, in points
doc.diagnostics()                     # problems decker finds: "warning: ..."
```

Each type of block has its own class (`decker.Paragraph`, `decker.Heading`, `decker.Figure`,
`decker.Table`, `decker.Equation`…). A block is a *handle*, not a copy: `block.text` always gives
you the document as it is now. You get plain text back, with formulas as `$a + b$` and citations
as `[@key]`. If the properties don't cover what you need, `block.data` has a copy of the raw
record.

## Change

```python
heading, first, second = doc.blocks[:3]
first.text = "New words."             # plain text, not Markdown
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

`append_table` also takes a pandas `DataFrame` (the package itself doesn't need pandas).

Changes are **queued** and sent together before the next thing that reads, saves or exports.
If decker refuses one, that's where you get `decker.Refused`, with the reason.

### One step to undo

```python
with doc.step("Update the numbers"):
    for row in doc.table("tbl:runs"):
        row[1].text = f"{float(row[1].text):.1f}"
```

One **Undo** in decker Write takes back everything in the block. If the block raises, decker
undoes all of it and the exception goes on. Without a `step`, each group of queued changes is one
step anyway: either all of them happen, or none.

### Figures from matplotlib

```python
from decker_kit import plot

fig, ax = plot.figure(doc, width=0.8, aspect=0.6)   # 80 % of the text width
ax.plot(t, y)
ax.set_xlabel("$t$ (s)")
doc.figure("fig:decay").set_picture(fig)            # or doc.append_figure(fig, label=...)
```

The figure is made at the width it prints at, in the document's font and text size, so its labels
are as big as the text around them. They also stay text in the file. If you run the script again,
the new picture replaces the old one in `figures/`. `set_picture` also takes a path or `bytes`.

## Save, export, preview

```python
doc.save()
doc.save(overwrite=True)              # even if someone else changed the file in the meantime
doc.save_copy("report-v2.dkw")        # a file or a folder; the original stays open
doc.export_pdf("report.pdf")          # waits until the pages are typeset
doc.export_pdf("review.pdf", anonymous=True, hide_authors=True)      # for this file only
doc.export_pdf("tank.pdf", chapter="tank")
doc.export_pdf("part.pdf", pages="1-3, 7", metadata={"title": "Part one", "date": "none"})
doc.check_pdf(standard="ua-1")        # what to fix for an accessible PDF
doc.set_metadata(file={"subject": "Tides"})   # kept in the document, for every export
doc.set_layout("Technical report", headings={"numbering": "Problem 1"})   # the names in the manual, layout-options.md
doc.set_metadata(authors=["Jonas Weber", {"name": "Ana Lopes", "institutions": ["University of Brest"]}])
doc.export("report-latex", "latex")   # "latex", "word", "pandoc", "typst"
doc.page_png(0, dpi=144, path="p1.png")
doc.page_count
```

Nothing is saved until you call `save()`. If you close a document without saving (at the end of a
`with` block, for example), your changes stay on this computer as a recovery copy. decker Write
offers to recover them next time; `decker.open` drops them unless you pass `recover=True`.

## Macros

A macro is a Python file that works on the document you have open in decker Write or Stage. To make
one, choose **Macros > New macro…** and pick a name and a starting point: a commented starter, or an
example that redraws the figures, checks the numbers in the text against `results.json` or makes a
slide for each picture. Then edit the file in your own editor. The text in quotes at the top becomes
the macro's name and description in the menu.

```python
"""Add a conclusion

Appends a heading and a paragraph.
"""
import decker_kit as decker

doc = decker.current()          # the document you have open, with your selection
doc.append_markdown("## Conclusion\n\nThe results hold.")
print("done")                   # shows in the Macros panel
```

Run it from the **Macros** menu. You see its changes as they happen, and one **Undo** takes them all
back. If the macro fails, decker restores the document and the panel shows the Python error with its
line. **Macros > Stop macro** restores the document too. You can't edit while a macro runs.

To ask the person something, use `decker.ask` with the classes in `decker_kit.fields`. It shows a form in the Macros panel and waits:

```python
import decker_kit as decker
from decker_kit import fields

asked = decker.ask("Export", folder=fields.Folder("Folder"), color=fields.Check("In color", True))
asked.folder, asked.color             # a Path, a bool
```

If your macro is in an extension, its `extension.toml` can have the same texts in other languages, and `ask` shows those of the
window. For what you print, use `decker.say("{count} question(s) drawn", count=3)` instead of an f-string.

The macros in **Macros > Exams** come with the package, in `extensions/exams`. They're commented for you to read, and
**Make my own copy** in the panel gives you one to change.

Your macros are in the `macros` folder in your settings folder (**Open macros folder** takes you
there). A document can also have its own, in a `macros` folder next to it. A macro is a program and can
change any file you can, so decker asks you once before it runs one that came with a document.

decker finds Python by itself, starting with a `.venv` next to the document. You can choose another in
the panel, as long as it's Python 3.10 or newer. The `decker_kit` package comes with the apps.

## Presentations

Open a `.dks` file or a presentation folder and you get a `decker.Presentation`:

```python
pres = decker.open("talk.dks")
slide = pres.add_slide(layout="Title and content")
slide.placeholder("title").text = "Results"
slide.add_picture("decay.svg")
slide.duplicate().only = "handout"
slide.move(0)
pres.slide_count, pres.slides
pres.slide_png(0)
pres.save()
pres.export_pdf("talk.pdf", per_click=True)     # with the same options as a document
pres.export("talk.pptx", "powerpoint")          # or "png", "svg", "typst"
```

`set_metadata(...)` and `step()` work as they do for a document.

You can copy slides and formatting from one presentation to another:

```python
pres.insert_from("old-talk.dks", [2, 5], after=pres.slides[0])  # their pictures, notations and entries come too
pres.insert_from("their-talk.pptx", formatting="theirs")              # all slides, with their own layouts and themes
pres.not_brought                                                # what couldn't come along, by type
pres.save_layouts("lab.dkl")                                    # the layouts and themes, as a file
pres.apply_layouts("lab.dkl")                                   # or any other presentation
decker.create_presentation("new.dks", title="Tides", layouts="lab.dkl")
```

You can add any type of element: `slide.add_text`, `add_math` (or `add_formula`), `add_shape("star")`
(rectangle, ellipse, line, arrow, triangle, diamond, pentagon, hexagon, star, callout, block arrow),
`add_image` (or `add_picture`), `add_video(path)`, `add_figure(typst_markup)`, `add_table([["Run", "Height"], ["1", "2.5 m"]])`,
`add_outline()` (the sections) and `add_references()`. If you don't give a position, decker chooses one.

Text can be more than plain words, and everything `presentation.toml` says of an element can be read and changed:

```python
box = slide.add_text("The speed is $u$ [@knuth84].\n- **First** point", markdown=True)
box.markdown                                                    # read it back, or set it
star = slide.add_shape("star", text="Look *here*", fill="accent")
star.outline("#d03030", width=2, dash="dashed")
star.change(rotation=10, locked=True)                           # any field of presentation.toml; None: its usual value
star.fields                                                     # all of them
photo.replace_picture("new.png")                                # same place, same builds
slide.change(background="accent")
```

And across the presentation:

```python
pres.find("tank")                                               # each match has .slide, .element, .replace(words)
pres.replace_all("tank", "basin")
pres.move_section("Results", before="Methods")                  # with all its slides
pres.add_entries("@article{ana24, title = {Tides}, ...}")       # BibTeX, CSL-JSON or RIS; returns the keys
fig, ax = decker.plot.figure(pres, width=0.5)                   # half as wide as the main text box
slide.add_picture(fig, "decay")
decker.create_presentation("cours.dks", title="Marées", language="fr")
```

You can also build a slide click by click:

```python
formula.appear(1)                          # hidden at first, fades in at click 1
formula.move_to(2, x=300, rotation=90, seconds=1, easing="linear")
formula.color_at(3, "accent", back_at=4)  # emphasizes a term, then goes back to its color
formula.disappear(5, after=True)           # once the previous build ends
formula.steps                              # the builds it has
bullets.reveal("paragraphs")               # one paragraph per click, from click 1
table.reveal("rows", start=0)              # one row per click, with the first there from the start
figure.reveal("steps", steps=3)            # the Typst code reads the variable `step`
table.reveal(None)                         # all at once again
```

- Clicks count from 1.
- A color is `#rrggbb` or a theme color: `accent`, `quiet`, `text`, `background`, or `color1` to `color5`.
  Add a number for a lighter or darker one: `accent+40`, `accent-25`.
- The easing is `ease`, `linear`, `ease in` or `ease out`.

decker checks these values before it changes anything. Each call is one step of undo; inside
`pres.step(...)`, a failure undoes the whole block.

For a plot that gains a curve at each click, see the macro `examples/macros/curves_one_per_click.py`. It
uses a single cetz-plot element, with `if step >= 2 { plot.add(…) }` in its code.

## Speed and limits

- Your script starts one `decker host` process with its first document and ends it with the last. It
  starts in well under a second.
- decker reads a document in one call and keeps it until you change it, so reading many blocks is fast.
- You can't add entries to the bibliography files yet. You can cite them with `[@key]` in Markdown, and read
  them with `doc.entries()` (and notations with `doc.notations()`).

## Development

```
cd kit && cargo build -p decker        # the program the tests drive
cd python && python3 -m pytest             # skipped, with a message, if it isn't built
```

The Python message types (`decker_kit/_wire/types.py`) are generated from the Rust types, like the
TypeScript ones. After you change a message in `decker-host`, run:

```
cd kit
cargo run -p decker-host --example wire     # writes the TypeScript and decker/_wire/schema.json
python3 python/tools/wire.py                # writes decker/_wire/types.py
```

The tests fail if either is out of date. `docs/dev/python.md` explains how the package is built, and why.

If you'd rather have an AI assistant edit your documents, see `decker mcp` in
`docs/manual/src/assistant.md`. It doesn't need Python.
