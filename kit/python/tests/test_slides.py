"""Editing slides from Python: add, duplicate, reorder, set text, add a picture, editions,
steps that are undone whole when they fail."""

from __future__ import annotations

from pathlib import Path

import pytest

import decker_kit as decker

SVG = b'<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="red"/></svg>'


@pytest.fixture
def pres(tmp_path: Path, program: str) -> "decker.Presentation":
    """A new presentation with its title slide, closed at the end of the test."""
    made = decker.create_presentation(tmp_path / "talk", title="Tides", theme="Ocean", author="Test")
    yield made  # type: ignore[misc]
    made.close()


def test_a_slide_is_added_with_its_text_and_the_layouts_are_listed(pres: decker.Presentation):
    assert "Title and content" in pres.layouts
    assert [slide.title for slide in pres.slides] == ["Tides"]
    slide = pres.add_slide(layout="Title and content")
    slide.placeholder("title").text = "Why the sea rises"
    slide.placeholder("body1").text = "Warm water expands\nIce melts"
    assert [one.title for one in pres.slides] == ["Tides", "Why the sea rises"]
    assert slide.placeholder("body1").text == "Warm water expands\nIce melts"
    assert slide.index == 1 and pres.slide("Why the sea rises").id == slide.id
    with pytest.raises(KeyError, match="title"):
        slide.placeholder("nonsense")


def test_the_credit_of_a_picture_is_kept_with_it_and_printed_where_asked(pres: decker.Presentation):
    first = pres.slides[0].add_picture(SVG, "tank.svg")
    again = pres.add_slide().add_picture(SVG, "tank.svg")
    first.picture.credit = "Ana Le Gall"
    first.picture.caption = "The tank."
    first.credit_place = "corner"
    assert (again.picture.credit, again.picture.caption, again.credit_place) == ("Ana Le Gall", "The tank.", None)
    assert pres.picture(first.source).license == "" and first.credit_place == "corner"
    with pytest.raises(ValueError, match="corner"):
        first.credit_place = "top"
    with pytest.raises(TypeError, match="picture"):
        pres.slides[0].placeholder("title").picture


def test_slides_are_duplicated_moved_removed_and_given_attributes(pres: decker.Presentation):
    first = pres.slides[0]
    second = first.duplicate()
    third = pres.add_slide(layout="Title and content", after=first)
    assert [one.id for one in pres.slides] == [first.id, third.id, second.id]
    second.move(0)
    assert pres.slides[0].id == second.id
    third.only = "draft"
    third.notes = "Say hello."
    third.name = "Hello"
    assert (third.only, third.notes, third.title) == (["draft"], "Say hello.", "Hello")
    third.remove()
    assert pres.slide_count == 2
    first.only = ["talk", "short"]
    assert first.only == ["talk", "short"]
    first.only = []
    assert first.only == []


def test_an_edition_of_a_presentation_is_exported(pres: decker.Presentation, tmp_path: Path):
    pres.set_metadata(editions=[{"id": "short", "shows": ["short"]}])
    pres.add_slide().only = "short"
    pres.export(tmp_path / "all", "svg")
    pres.export(tmp_path / "short", "svg", edition="short")
    assert [len(list((tmp_path / name).iterdir())) for name in ("all", "short")] == [1, 2]
    pres.export_pdf(tmp_path / "short.pdf", edition="short")
    with pytest.raises(decker.DeckerError):
        pres.export_pdf(tmp_path / "long.pdf", edition="long")


def test_a_picture_and_a_text_box_are_added(pres: decker.Presentation, tmp_path: Path):
    slide = pres.add_slide(layout="Title and content")
    picture = slide.add_picture(SVG, name="red.svg")
    assert picture.kind == "picture" and picture.source == "figures/red.svg"
    assert (tmp_path / "talk" / "figures" / "red.svg").read_bytes() == SVG
    outside = tmp_path / "blue.svg"
    outside.write_bytes(SVG)
    assert slide.add_picture(outside).source == "figures/blue.svg"
    box = slide.add_text("A note\nin two lines", x=10, y=300, width=200, height=40)
    assert box.text == "A note\nin two lines" and box.rect.y == 300
    box.rect = decker.Rect(20, 320, 200, 40)
    assert box.rect.x == 20
    slide.add_formula("E = m c^2")
    assert [element.kind for element in slide.elements][-4:] == ["picture", "picture", "text", "formula"]
    assert pres.settle()["page_count"] == 2


def test_a_step_is_one_undo_and_a_failure_inside_it_undoes_everything(pres: decker.Presentation):
    with pres.step("Add two"):
        pres.add_slide(layout="Title and content")
        pres.add_slide(layout="Title and content")
    assert pres.slide_count == 3
    pres.undo()
    assert pres.slide_count == 1

    with pytest.raises(RuntimeError, match="boom"):
        with pres.step("Fails"):
            pres.add_slide(layout="Title and content")
            pres.flush()
            raise RuntimeError("boom")
    assert pres.slide_count == 1


def test_a_command_the_program_refuses_is_reported_and_leaves_nothing_behind(pres: decker.Presentation):
    with pytest.raises(decker.Refused):
        pres.add_slide(layout="No such layout")
    assert pres.slide_count == 1
    only = pres.slides[0]
    with pytest.raises(decker.Refused, match="one slide"):
        only.remove()
        pres.flush()
    assert pres.slide_count == 1


def test_the_presentation_is_saved_and_read_again(pres: decker.Presentation, tmp_path: Path):
    slide = pres.add_slide(layout="Title and content")
    slide.placeholder("title").text = "Saved"
    pres.save()
    pres.close()
    with decker.open(tmp_path / "talk") as again:
        assert isinstance(again, decker.Presentation)
        assert [one.title for one in again.slides] == ["Tides", "Saved"]
        assert again.selection.elements == []
