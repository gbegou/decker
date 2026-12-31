"""Slides from Python beyond plain words: Markdown in a text, the look of a shape, another picture in the
place of one, find and replace, sections, entries, and opening a file twice."""

from __future__ import annotations

from pathlib import Path

import pytest

import decker_kit as decker

SVG = b'<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="red"/></svg>'
SQUARE = SVG.replace(b'width="40"', b'width="20"')
ENTRY = "@book{knuth84, title = {The TeXbook}, author = {Knuth, Donald}, year = {1984}, publisher = {Addison-Wesley}}"


@pytest.fixture
def pres(tmp_path: Path, program: str) -> "decker.Presentation":
    """A new presentation with its title slide, closed at the end of the test."""
    made = decker.create_presentation(tmp_path / "talk", title="Tides", theme="Ocean", author="Test")
    yield made  # type: ignore[misc]
    made.close()


def test_a_text_is_written_as_markdown(pres: decker.Presentation):
    assert pres.add_entries(ENTRY) == ["knuth84"]
    words = "The speed is $u$ [@knuth84].\n- **First** point\n  1. deeper"
    box = pres.slides[0].add_text(words, markdown=True)
    assert box.markdown == words
    assert "First point" in box.text
    saved = pres.path / "presentation.toml"
    pres.save()
    assert "[@knuth84]" in saved.read_text(encoding="utf-8")
    assert not [one for one in pres.diagnostics() if one.level == "error"]
    # The looks of the first paragraph stay.
    box.change(paragraphs=[{"text": "Middle", "align": "Center"}])
    box.markdown = "Still *there*"
    assert box.fields["paragraphs"] == [{"text": "Still *there*", "align": "Center"}]
    with pytest.raises(TypeError, match="no text"):
        pres.slides[0].add_picture(SVG, "tank.svg").markdown


def test_a_shape_has_a_text_a_fill_and_an_outline(pres: decker.Presentation):
    shape = pres.slides[0].add_shape("star", text="A **star**", fill="accent+40")
    assert (shape.markdown, shape.fill) == ("A **star**", "accent+40")
    shape.outline("#D03030", width=2, dash="dashed")
    assert shape.fields["stroke"] == {"color": "#d03030", "width": 2.0, "dash": "dashed"}
    shape.outline(None)
    shape.fill = None
    assert "stroke" not in shape.fields and shape.fill is None
    shape.text = "Plain"
    assert shape.text == "Plain"
    with pytest.raises(decker.Refused, match="nonsense"):
        shape.change(nonsense=1)
        pres.flush()


def test_a_slide_is_changed_by_the_fields_of_the_file(pres: decker.Presentation):
    slide = pres.add_slide(layout="Title and content")
    slide.change(background="accent", notes="Say $x$.")
    assert slide.fields["background"] == "accent" and "$x$" in slide.notes
    pres.undo()
    assert "background" not in slide.fields


def test_another_picture_keeps_the_place_and_the_builds(pres: decker.Presentation):
    picture = pres.slides[0].add_picture(SVG, "tank.svg", x=100, y=100, width=200, height=100)
    picture.appear(2)
    picture.replace_picture(SQUARE, "square.svg")
    assert picture.source == "figures/square.svg"
    assert picture.rect == decker.Rect(150, 100, 100, 100)
    assert [step["at"] for step in picture.steps] == [0, 2]


def test_a_latex_preamble_becomes_the_notations_of_a_talk(pres: decker.Presentation):
    assert pres.notations() == []
    left = pres.import_notations(r"\newcommand{\speed}{\mathbf{u}} \newcommand{\pick}[2][x]{#1_#2}")
    assert list(left) == ["pick"]
    assert [one["name"] for one in pres.notations()] == ["speed"]
    assert list(pres.import_notations(r"\newcommand{\speed}{c}")) == ["speed"]
    assert pres.import_notations(r"\newcommand{\speed}{c}", replace=True) == {}
    pres.slides[0].add_text("It moves at $speed$.", markdown=True)
    assert not [one for one in pres.diagnostics() if one.level == "error"]
    pres.save()
    assert "speed" in (pres.path / "notations.toml").read_text(encoding="utf-8")


def test_words_are_found_and_replaced(pres: decker.Presentation):
    slide = pres.slides[0]
    box = slide.add_text("A tank, two tanks.")
    slide.notes = "Show the tank."
    found = pres.find("Tank")
    assert [one.element and one.element.id for one in found] == [box.id, box.id, None]
    assert found[0].slide.id == slide.id
    found[0].replace("basin")
    assert box.text == "A basin, two tanks."
    pres.replace_all("tank", "basin", case=True)
    assert (box.text, slide.notes) == ("A basin, two basins.", "Show the basin.")


def test_a_section_moves_with_its_slides(pres: decker.Presentation):
    for name in ("Methods", "Results"):
        first, second = pres.add_slide(), pres.add_slide()
        first.section, first.name, second.name = name, f"{name} 1", f"{name} 2"
    title = pres.slides[0].title

    def names() -> list[str]:
        return [slide.title for slide in pres.slides]

    pres.move_section("Results", before="Methods")
    assert names() == [title, "Results 1", "Results 2", "Methods 1", "Methods 2"]
    pres.move_section("Results")
    assert names() == [title, "Methods 1", "Methods 2", "Results 1", "Results 2"]
    pres.move_section("Results")
    assert names()[-1] == "Results 2"
    with pytest.raises(KeyError, match="Methods, Results"):
        pres.move_section("Nothing")


def test_a_presentation_is_made_in_a_language(tmp_path: Path, program: str):
    with decker.create_presentation(tmp_path / "fr", language="fr") as made:
        assert made.metadata["language"] == "fr"
        made.save_layouts(tmp_path / "look.dkl")
    with decker.create_presentation(tmp_path / "again", layouts=tmp_path / "look.dkl") as made:
        assert made.metadata["language"] == "fr"
    with decker.create_presentation(tmp_path / "de", layouts=tmp_path / "look.dkl", language="de") as made:
        assert made.metadata["language"] == "de"


def test_a_file_made_by_the_script_can_be_opened_by_it(tmp_path: Path, program: str):
    path = tmp_path / "talk.dks"
    decker.create_presentation(path, title="Tides")
    with decker.open(path) as pres:
        pres.title = "Waves"
        with decker.open(path) as again:
            assert again is pres
        pres.save()
    made = decker.open(path)
    assert made.title == "Waves"
    made.close()
    made.close()
    with decker.open(path) as fresh:
        assert fresh is not made and fresh.title == "Waves"


def test_a_figure_of_matplotlib_fits_the_slides(pres: decker.Presentation):
    pytest.importorskip("matplotlib", reason="matplotlib is not installed")
    from decker_kit import plot

    measures = pres.measures()
    assert 0 < measures.text_width < measures.page_width
    fig, ax = plot.figure(pres, width=0.5)
    ax.plot([0, 1], [0, 1])
    assert fig.get_size_inches()[0] * 72 == pytest.approx(0.5 * measures.text_width)
    picture = pres.slides[0].add_picture(fig, "line")
    assert picture.source == "figures/line.svg"
    assert picture.rect.width == pytest.approx(0.5 * measures.text_width, rel=0.02)
