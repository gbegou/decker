"""Slides from Python beyond text: shapes, videos, Typst figures, tables, the outline and the
references; and builds (appear, disappear, move, color), checked before anything is sent,
each one step of undo, undone whole when the program refuses a part."""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

import pytest

import decker_kit as decker

PYTHON = Path(__file__).resolve().parents[1]
PLOT = """#import "@preview/cetz:0.5.2"
#import "@preview/cetz-plot:0.1.4": plot
#cetz.canvas({
  plot.plot(size: (8, 5), {
    plot.add(domain: (0, 6), x => calc.sin(x))
    plot.add(domain: (0, 6), x => calc.cos(x))
    plot.add(domain: (0, 6), x => x / 6)
  })
})"""


@pytest.fixture
def pres(tmp_path: Path, program: str) -> "decker.Presentation":
    """A new presentation with a slide of content, closed at the end of the test."""
    made = decker.create_presentation(tmp_path / "talk", title="Tides", theme="Ocean", author="Test")
    made.add_slide(layout="Title and content")
    yield made  # type: ignore[misc]
    made.close()


def test_every_kind_of_element_is_added(pres: decker.Presentation, tmp_path: Path):
    slide = pres.slides[1]
    star = slide.add_shape("star")
    box = slide.add_shape("rectangle", 10, 10, 100, 50)
    figure = slide.add_figure(PLOT)
    table = slide.add_table([["Run", "Height"], ["1", "2.5 m"]])
    outline = slide.add_outline()
    cited = slide.add_references()
    formula = slide.add_math("E = m c^2")
    clip = tmp_path / "wave.gif"
    clip.write_bytes(b"GIF89a\x01\x00\x01\x00\x00\x00\x00;")
    video = slide.add_video(clip)
    assert [one.kind for one in (star, box, figure, table, outline, cited, formula, video)] == [
        "shape", "shape", "typst", "table", "outline", "references", "formula", "video",
    ]
    assert box.rect == decker.Rect(10, 10, 100, 50)
    assert figure.text == PLOT
    cells = table._data()["kind"]["value"]["table"]["rows"]
    assert len(cells) == 2 and len(cells[0]) == 2
    assert video.source.endswith("wave.gif")
    with pytest.raises(ValueError, match="star"):
        slide.add_shape("blob")
    with pytest.raises(ValueError, match="cells"):
        slide.add_table([["a", "b"], ["c"]])
    with pytest.raises(ValueError, match="together"):
        slide.add_shape("ellipse", x=10)


def test_builds_are_added_checked_and_undone_whole(pres: decker.Presentation):
    slide = pres.slides[1]
    formula = slide.add_formula("a^2 + b^2 = c^2")
    formula.appear(1)
    assert [(step["at"], step["changes"]["opacity"]) for step in formula.steps] == [(0, 0.0), (1, 1.0)]
    formula.move_to(2, x=300, rotation=90, seconds=1, easing="linear")
    moved = formula.steps[-1]
    assert moved["changes"]["rect"]["x"] == 300 and moved["changes"]["rotation"] == 90
    assert moved["easing"] == "Linear" and moved["duration"] == 1
    formula.color_at(3, "#d03030", back_at=4)
    assert [step["changes"]["color"] for step in formula.steps[-2:]] == [
        {"red": 208, "green": 48, "blue": 48}, "text",
    ]
    formula.color_at(5, "accent")
    assert formula.steps[-1]["changes"]["color"] == "accent"
    formula.color_at(5, "accent-25")
    assert formula.steps[-1]["changes"]["color"] == "accent-25"
    formula.disappear(5, after=True)
    assert formula.steps[-1]["trigger"] == "After"
    count = len(formula.steps)
    # Wrong values are refused before anything is sent.
    for wrong in (lambda: formula.appear(0), lambda: formula.color_at(2, "red"),
                  lambda: formula.color_at(2, "accent+0"), lambda: formula.move_to(2),
                  lambda: formula.disappear(1, easing="bouncy"), lambda: formula.color_at(3, "#000000", back_at=2)):
        with pytest.raises(ValueError):
            wrong()
    assert len(formula.steps) == count
    # One step of undo takes back the move at once.
    with pres.step("Two builds"):
        formula.move_to(6, y=10)
        formula.disappear(7)
    pres.undo()
    assert len(formula.steps) == count
    # A step that fails is undone whole.
    with pytest.raises(RuntimeError), pres.step("Fails"):
        formula.appear(8)
        raise RuntimeError("the script stops")
    assert len(formula.steps) == count


def test_the_example_macro_shows_the_curves_one_per_click(tmp_path: Path, program: str):
    talk = decker.create_presentation(tmp_path / "talk", title="Tides", theme="Ocean")
    talk.add_slide(layout="Title and content").add_figure(PLOT, 72, 120, 500, 300)
    talk.save()
    talk.close()
    environment = {**os.environ, "PYTHONPATH": str(PYTHON)}
    done = subprocess.run(
        [sys.executable, "-m", "decker_kit", "run", str(PYTHON / "examples" / "macros" / "curves_one_per_click.py"), str(tmp_path / "talk")],
        capture_output=True, text=True, timeout=120, env=environment,
    )
    assert done.returncode == 0, done.stderr
    assert "3 curves over 2 click(s)" in done.stdout
    with decker.open(tmp_path / "talk") as again:
        assert isinstance(again, decker.Presentation)
        plots = [one for one in again.slides[1].elements if one.kind == "typst"]
        # Still one plot, which draws a curve more at each of its steps.
        assert len(plots) == 1
        assert plots[0].text.count("plot.add(") == 3
        assert "if step >= 2 { plot.add(" in plots[0].text and "if step >= 3 { plot.add(" in plots[0].text
        assert plots[0].revealed == {"by": {"type": "Steps", "value": 3}, "from": 0}
        # It is typeset: no error in what the program says of the presentation.
        again.export_pdf(tmp_path / "talk.pdf")


def test_an_element_comes_part_by_part(pres: decker.Presentation):
    slide = pres.slides[1]
    table = slide.add_table([["Run", "Height"], ["1", "2.5 m"], ["2", "3 m"]])
    assert table.revealed is None
    table.reveal("rows")
    assert table.revealed == {"by": {"type": "Rows"}, "from": 1}
    table.reveal("columns", start=0)
    assert table.revealed == {"by": {"type": "Columns"}, "from": 0}
    formula = slide.add_formula("a + b")
    for wrong in (lambda: table.reveal("paragraphs"), lambda: table.reveal("letters"), lambda: table.reveal("rows", start=-1),
                  lambda: table.reveal("rows", steps=2), lambda: formula.reveal("rows"),
                  lambda: slide.add_figure("#circle()").reveal("steps")):
        with pytest.raises(ValueError):
            wrong()
    text = slide.add_text("One\nTwo\nThree")
    text.reveal("paragraphs", clicks=[0, 2, 2])
    assert [one["click"] for one in text._data()["kind"]["value"]["body"]["paragraphs"]] == [None, 2, 2]
    with pytest.raises(ValueError):
        table.reveal("rows", clicks=[1, 1])
    table.reveal(None)
    assert table.revealed is None


def test_a_call_the_program_cannot_read_is_refused_and_not_waited_for(pres: decker.Presentation):
    with pytest.raises(decker.Refused, match="not a call"):
        pres.slides[1].add_text("One", x=(50, 50))  # type: ignore[arg-type]
