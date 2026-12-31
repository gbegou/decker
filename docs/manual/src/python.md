# Python

With the `decker-kit` package, your Python programs can open, change and export documents. Use it to put your latest results in a
paper, for example, or to write a report every night.

You already have it for [macros](macros.md). To use it in your own programs, install it from the source code's `kit/python`
folder (it isn't on PyPI yet):

```text
pip install ./kit/python
```

You also need to have [decker installed](install.md), because the package runs it.

You can try the examples below on this manual's sample paper, in the source code's `kit/apps/manual/samples` folder.

## Reading

```python
import decker_kit as decker

with decker.open("pendulum") as doc:
    print(doc.title)
    for figure in doc.figures():
        print(figure.label, figure.caption)
    for problem in doc.diagnostics():
        print(problem)
```

The first line imports `decker_kit` and calls it `decker`, because another project on PyPI already has the name `decker`.

You can open a `.dkw` file, a folder, or the `document.md` inside it.

## Changing

```python
import decker_kit as decker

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

Everything inside a `step` counts as one change: a single Undo reverses it in decker Write, and if any part fails, none of it
happens.

Your file only changes when you call `save()`. To write to another file or folder instead, use
`doc.save_copy("draft-2.dkw")`.

`doc.import_notations(open("macros.tex").read())` adds the `\newcommand` and `\newacronym` lines from a LaTeX preamble to your
notations. It returns the ones it left out, and why. Presentations have it too.

## Numbers from your results

```python
import decker_kit as decker

results = {"30°": 1.018, "60°": 1.072, "90°": 1.174, "120°": 1.371}

with decker.open("pendulum") as doc:
    table = doc.table("tab:period")
    with doc.step("New measurements"):
        for row in list(table)[1:]:
            row[2].text = f"{results[row[0].text]:.3f}"
    doc.save()
```

If changes are tracked in the document, what your program writes is tracked too, under your login name (or the one in
`DECKER_AUTHOR`). `doc.track_changes = True` turns tracking on.

## Named values

`set_value` writes a number in the document's [named values](write/values.md), and your formulas print it. This is handy
for computing the answers to an exam:

```python
import math
import decker_kit as decker

with decker.create("exam", title="Pumps") as doc:
    diameter, speed = 0.25, 1.8
    doc.set_value("D1", diameter, unit="m", digits=3)
    doc.set_value("U1", speed, unit="m/s", digits=2)
    doc.set_value("Q", math.pi * diameter**2 / 4 * speed, unit="m^3/s", digits=2)
    doc.save()
```

The question says `$val.D1$` and `$val.U1$`, and the solution `$Q = val.Q$`. Leave out `unit` or `digits` to keep the ones the
value has. `doc.values()` gives you all of them, and `doc.remove_value("Q")` deletes one.

If the answer is one line of arithmetic, let decker do it: `doc.set_value("A", compute="pi * D1^2 / 4", unit="m^2")`. It's computed
again whenever `D1` changes.

`doc.add_variant()` starts a [variant](write/values.md#make-a-variant) and gives you its file's name, such as `values-B.toml`. Set its
numbers with `doc.set_value("D1", 0.3, file="values-B.toml")`, and print them with
`doc.export_pdf("paper-B.pdf", values="values-B.toml")`.

## Figures

`decker.plot` makes matplotlib figures that fit your document: they have the right width and use the text font at its real
size. Install matplotlib first, with `pip install matplotlib`.

```python
import decker_kit as decker
from decker_kit import plot

with decker.open("pendulum") as doc:
    fig, ax = plot.figure(doc, width=0.7, aspect=0.6)
    ax.plot([30, 60, 90, 120], [1.017, 1.073, 1.180, 1.373], "o-")
    ax.set_xlabel("Amplitude (degrees)")
    ax.set_ylabel("$T/T_0$")
    doc.figure("fig:period").set_picture(fig)
    doc.save()
```

## Layout and authors

`set_layout` takes the names from [the layout in the source](layout-options.md). Give a base layout's name first if you want to
start from one:

```python
import decker_kit as decker

with decker.open("pendulum") as doc:
    doc.set_layout(
        "Technical report",
        headings={"numbering": "Problem 1"},
        running={"footer": {"left": "Midterm", "center": "{page} / {pages}"}},
    )
    doc.set_metadata(
        date="May 2027",
        authors=[
            {"name": "Ana Lopes", "institutions": ["University of Brest"], "email": "ana@example.org"},
            "Jonas Weber",
        ],
    )
    doc.save()
```

`doc.layout` gives you all the options as they are now. If you misspell one, you get an error that lists the right names.

`doc` has no methods to edit the bibliography or your Typst definitions, and it can only add notations from LaTeX. If your document is a
[folder](files.md#a-folder-instead-of-a-file), your script can write `references.bib`, `notations.toml`, `values.toml` and `definitions.typ` itself.
Call `doc.reload()` afterwards.

## Numbering on demand

If you've turned on [Number on demand](write/references.md#if-numbering-slows-you-down) for a document, `doc.update_numbers()`
updates the numbers, like **F9**. You can turn it on from Python with `doc.set_metadata(numbers_on_demand=True)`, and
`doc.settle()["old_numbers"]` tells you whether any numbers are out of date. `doc.export_pdf` and `doc.export` always
update them first.

## Picture captions and credits

A picture's caption, credit and license stay with it wherever you use it:

```python
import decker_kit as decker

with decker.open("pendulum") as doc:
    figure = doc.figures()[0]
    picture = figure.picture()
    picture.credit = "Jonas Weber"
    picture.license = "CC BY 4.0"
    figure.shows_credit = True
    print(picture.file, picture.caption)
```

To find a picture by its file, use `doc.picture("figures/tank.jpg")`. On a slide, use `element.picture`, and set
`element.credit_place` to `"under"`, `"corner"`, `"footer"` or `None`.

## PDF options

`export_pdf` takes the same [PDF options](write/export.md#pdf-options) as the export box. They only apply to that file; for
anything you leave out, decker uses what the document says.

```python
import decker_kit as decker

with decker.open("pendulum") as doc:
    doc.export_pdf("review.pdf", anonymous=True, hide_authors=True)
    doc.export_pdf("first-page.pdf", pages="1", metadata={"title": "The period"})
    doc.export_pdf("everything.pdf", edition="all")
    for problem in doc.check_pdf(standard="ua-1"):
        print(problem)
```

To save a choice in the document, use `doc.set_metadata(file={"anonymous": True})`. Presentations have the same options.

## Make an exam from a bank

This makes a small [bank](write/exams.md#pick-questions-from-a-bank), draws two easy questions from it, and prints a paper, an answer
booklet and an answer key for two variants:

```python
import random
import decker_kit as decker

with decker.create("pump-questions", title="Pump questions") as bank:
    bank.append_markdown(r"""
::: {.exercise only="easy"}
A pump lifts $val.m$ of water per second, $val.h$ up. What power does it need?

::: {.answer lines="6" points="2"}
:::

::: {.solution}
$$ P = dot(m) g h = val.P $$
:::
:::

::: {.exercise only="easy"}
Why do you fill a pump with water before you start it?

::: {.answer lines="4" points="1"}
:::
:::

::: {.exercise only="hard"}
How high above the river can the pump stand?

::: {.answer lines="10" points="4"}
:::
:::
""")
    bank.set_value("m", 3, unit="kg")
    bank.set_value("h", 10, unit="m")
    bank.set_value("P", compute="m * 9.81 * h", unit="W", digits=3)
    bank.save()

seed = 2027
draw = random.Random(seed)
easy = [question for question in decker.questions("pump-questions") if "easy" in question["tags"]]

with decker.create("pump-exam", title="Pumps", exam=True) as exam:
    exam.insert_questions("pump-questions", draw.sample(easy, 2))
    exam.set_value("h", draw.randint(8, 15))
    variant = exam.add_variant()
    exam.set_value("h", draw.randint(16, 25), file=variant)
    exam.append_markdown(f"::: {{only=\"solution\"}}\nDrawn with seed {seed}, variant $val.variant$.\n:::")
    exam.save()
    for edition in ["questions", "booklet", "key", "questions-b", "booklet-b", "key-b"]:
        exam.export_pdf(f"{edition}.pdf", edition=edition)
```

You never type an answer: `P` is computed from the height drawn for each variant. The same seed always gives the same paper, as long as
the bank doesn't change. The last block has the tag `solution`, so only the answer keys say which seed you used.

`decker.questions` gives a list of dictionaries. Choose with their `tags`, `points`, `section` (the heading they're under), `text`
or `values`.

To copy a whole document into another, such as a first page, use `exam.insert_document("first-page.dkw", show_in=["cover"])`. It goes
at the start, with its pictures and values, and only the editions that show the tag `cover` print it.

## Points in an exam

Each [answer space](write/exams.md#leave-room-for-the-answers) is a block with a `form`, a `size` and `points`. To add up the points
before you print, put the name of your exam in place of `midterm`. If you don't have one yet,
`decker.create("midterm", "Midterm", exam=True).save()` makes it.

```python
import decker_kit as decker

with decker.open("midterm") as doc:
    spaces = [block for block in doc.blocks if isinstance(block, decker.AnswerSpace)]
    print(sum(space.points or 0 for space in spaces), "points")
```

`doc.questions()` gives the questions with their numbers and what each edition prints of them, and `doc.editions()` the editions with
their totals:

```python
import decker_kit as decker

with decker.open("midterm") as doc:
    for question in doc.questions():
        print(question["number"], question["points"], question["has_solution"], list(question["printed"]))
    for edition in doc.editions():
        print(edition["name"], edition["points"])
```

## Chapters in files

If your thesis has its [chapters in files](write/chapters.md), you can open a single chapter. Its sections and figures keep
the numbers they have in the thesis, and `save()` only writes that chapter's file.

```python
import decker_kit as decker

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

You can name a chapter by its file (`chapters/tank.md`), by the file name alone (`tank`), or by its heading's label.

## Versions and co-authors

```python
import decker_kit as decker

with decker.open("pendulum") as doc:
    doc.save_version("Before the new measurements")
    doc.append_paragraph("The second series agrees.")
    doc.save_version("Second series")
    for version in doc.versions():
        print(version.date, version.author, version.note)
```

`doc.restore_version(version)` goes back to one. Presentations have these three methods too.

To [share a document](write/versions.md#working-with-others), choose a place once with `doc.share("/shared/pendulum")`, then use
`doc.send()` and `doc.receive()`. A co-author starts with `decker.join("/shared/pendulum", "my-copy.dkw")`. `doc.merge_word("back.docx")`
merges a Word file somebody sent back.

`receive` and `merge_word` tell you what arrived. If you write `received = doc.receive()`, then `received.to_review` is how many changes
are waiting, and `received.conflicts` how many places you both changed in the same words. Accept or reject them all with `doc.accept_all()` or `doc.reject_all()`. Where you
both changed something outside the text, `doc.choices()` gives you both versions:

```python
import decker_kit as decker

with decker.open("pendulum") as doc:
    for choice in doc.choices():
        print(choice.name, choice.mine, choice.theirs)
        doc.choose(choice, "theirs")
    doc.save()
```

## Slides

```python
import decker_kit as decker

with decker.open("pendulum-talk") as talk:
    slide = talk.add_slide(layout="Title and content")
    slide.placeholder("title").text = "What to remember"
    slide.placeholder("body").text = "Small swings keep time"
    note = slide.add_text("At 90°: 18 % longer")
    note.appear(1)
    talk.save()
    talk.export_pdf("handout.pdf")
```

To put a formula, a citation or bold words in a text, write it as Markdown. `add_entries` makes sure the work you cite is in the
presentation's bibliography:

```python
import decker_kit as decker

with decker.open("pendulum-talk") as talk:
    talk.add_entries("@book{baker05, title = {The Pendulum}, author = {Baker, Gregory}, year = {2005}}")
    slide = talk.slides[1]
    slide.add_text("The period is $T$ [@baker05].\n- **Same** for small swings", markdown=True)
    star = slide.add_shape("star", text="New", fill="accent")
    star.outline("#d03030", width=2)
    star.change(rotation=10)
    talk.replace_all("swings", "oscillations")
    talk.save()
```

`change` takes the names used in `presentation.toml`. `star.fields` shows you all of them.

To update a picture without redoing its builds, use `picture.replace_picture("new.png")`. It also takes a matplotlib figure:
`plot.figure(talk, width=0.5)` makes one half as wide as the main text box, with labels as big as your text.

To move a section with all its slides, use `talk.move_section("Results", before="Methods")`.

For a new talk in another language, use `decker.create_presentation("cours.dks", title="Marées", language="fr")`.

`export_pdf` writes the handout, one page per slide. For a handout on paper, add `per_page=4` (or 2, or 6), and `lines=True` for lines
to write on. `per_click=True` and `with_notes=True` write the talk instead. To choose the slides yourself, add
[`edition`](editions.md).

To bring in slides from another talk, use `talk.insert_from("old-talk.dks", [2, 5])`. To apply its layouts, use
`talk.apply_layouts("lab.dkl")`.

For everything else the package can do, see its README, `kit/python/README.md`.
