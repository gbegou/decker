# Python

The package `decker` opens, changes and exports documents from a Python program: to put the numbers of
a run into a paper, or to make a report each night.

It comes with the apps for [macros](macros.md). For your own programs, install it from the folder `kit/python` of
the source code (it is not on PyPI yet):

```text
pip install ./kit/python
```

It uses the `decker` program, which must be [installed](install.md).

The examples below work on the sample paper of this manual, in the folder `kit/apps/manual/samples` of the source
code. They are run by the tests of decker.

## Reading

```python
import decker

with decker.open("pendulum") as doc:
    print(doc.title)
    for figure in doc.figures():
        print(figure.label, figure.caption)
    for problem in doc.diagnostics():
        print(problem)
```

A path can be a `.dkw` file, a folder, or its `document.md`.

## Changing

```python
import decker

with decker.open("pendulum") as doc:
    with doc.step("The second pendulum"):
        doc.append_markdown("## A second pendulum\n\nIt agrees with @tab:period.")
        doc.append_table(
            [["Amplitude", "Period (s)"], [30, 2.04], [60, 2.15]],
            header_rows=1,
            caption="The second pendulum.",
            label="tab:second",
        )
    doc.save()
    doc.export_pdf("pendulum.pdf")
```

What is inside a `step` is one Undo in decker Write. If something in it fails, nothing of it is done.

Nothing is written to the document before `save()`.

`doc.import_notations(open("macros.tex").read())` adds the `\newcommand` and `\newacronym` of a LaTeX preamble to the
notations, and gives what it left out with the reason. `doc.save_copy("draft-2.dkw")` writes another file, or a folder.

## Numbers from your results

```python
import decker

results = {"30°": 1.018, "60°": 1.072, "90°": 1.174, "120°": 1.371}

with decker.open("pendulum") as doc:
    table = doc.table("tab:period")
    with doc.step("New measurements"):
        for row in list(table)[1:]:
            row[2].text = f"{results[row[0].text]:.3f}"
    doc.save()
```

## Figures

`decker.plot` makes matplotlib figures as wide as your text, with its font, so that the letters in the figure have
the size of the text around it. It needs matplotlib: `pip install matplotlib`.

```python
import decker
from decker import plot

with decker.open("pendulum") as doc:
    fig, ax = plot.figure(doc, width=0.7, aspect=0.6)
    ax.plot([30, 60, 90, 120], [1.017, 1.073, 1.180, 1.373], "o-")
    ax.set_xlabel("Amplitude (degrees)")
    ax.set_ylabel("$T/T_0$")
    doc.figure("fig:period").set_picture(fig)
    doc.save()
```

## Numbers that wait

In a document whose [numbers wait](write/references.md#if-numbering-slows-you-down), `doc.update_numbers()` does what **F9** does.
`doc.set_metadata(numbers_on_demand=True)` makes the choice, and `doc.settle()["old_numbers"]` says whether some are out
of date. `doc.export_pdf` and `doc.export` update them first.

## Captions and credits of pictures

What is known of a picture belongs to its file, wherever it is used:

```python
import decker

with decker.open("pendulum") as doc:
    figure = doc.figures()[0]
    picture = figure.picture()
    picture.credit = "Jonas Weber"
    picture.license = "CC BY 4.0"
    figure.shows_credit = True
    print(picture.file, picture.caption)
```

`doc.picture("figures/tank.jpg")` gives one by its file. On a slide, a picture element has `element.picture`, and
`element.credit_place` is `"under"`, `"corner"`, `"footer"` or `None`.

## PDF options

`export_pdf` takes the [options of the box](write/export.md#pdf-options), for that file only. What you leave out is
as the document says.

```python
import decker

with decker.open("pendulum") as doc:
    doc.export_pdf("review.pdf", anonymous=True, hide_authors=True)
    doc.export_pdf("first-page.pdf", pages="1", metadata={"title": "The period"})
    for problem in doc.check_pdf(standard="ua-1"):
        print(problem)
```

`doc.set_metadata(file={"anonymous": True})` keeps a choice in the document. Presentations have the same options.

## Chapters in files

In a thesis with its [chapters in files](write/chapters.md), a script can open one chapter alone. It has the numbers of the
whole, and `save()` writes its file only.

```python
import decker

with decker.open("pendulum") as doc:
    doc.keep_in_files()
    doc.save()
    for chapter in doc.chapters:
        print(chapter.title, chapter.file, len(chapter.blocks))
    names = [chapter.file for chapter in doc.chapters]
    doc.export_pdf("first.pdf", chapter=names[0])

with decker.open("pendulum", chapter=names[0]) as chapter:
    chapter.append_paragraph("A last word.")
    chapter.save()
```

A chapter is named by its file (`chapters/tank.md`), the name of that file (`tank`), or the label of its heading.

## Slides

```python
import decker

with decker.open("pendulum-talk") as talk:
    slide = talk.add_slide(layout="Title and content")
    slide.placeholder("title").text = "What to remember"
    slide.placeholder("body").text = "Small swings keep time"
    note = slide.add_text("At 90°: 18 % longer")
    note.appear(1)
    talk.save()
    talk.export_pdf("handout.pdf", of="handout")
```

`talk.insert_from("old-talk.dks", [2, 5])` inserts slides of another talk, and `talk.apply_layouts("lab.dkl")` applies its layouts.

The README of the package, `kit/python/README.md`, lists everything.
