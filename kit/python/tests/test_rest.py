"""What a script may ask and no other test does: taking rows and columns out, reading the
document again, the author, sections of a talk. Each is read back from the file."""

from __future__ import annotations

from pathlib import Path

import pytest

import decker_kit as decker


def test_rows_and_columns_are_added_and_taken_out_with_their_words(doc: decker.Document):
    table = doc.append_table([["Run", "Speed"], ["1", "0.5"], ["2", "0.75"]], header_rows=1)
    assert (table.row_count, table.column_count) == (3, 2)
    table.insert_column(1)
    table.cell(0, 1).text = "Tank"
    assert table.rows == [["Run", "Tank", "Speed"], ["1", "", "0.5"], ["2", "", "0.75"]]
    table.remove_row(1)
    table.remove_column(0)
    assert table.rows == [["Tank", "Speed"], ["", "0.75"]]
    doc.save()
    saved = (doc.path / "document.md").read_text(encoding="utf-8")
    assert "0.75" in saved and "0.5 " not in saved and "Run |" not in saved


def test_a_heading_and_an_equation_without_a_number_are_written(doc: decker.Document):
    heading = doc.append_heading("Discussion", level=2, label="sec:end")
    assert (heading.text, heading.level, heading.label) == ("Discussion", 2, "sec:end")
    equation = doc.append_equation("a = b", label="eq:one")
    assert equation.numbered
    equation.numbered = False
    assert not equation.numbered
    assert not equation.aligned and not equation.lettered
    equation.aligned, equation.lettered = True, True
    assert equation.aligned and equation.lettered
    equation.aligned, equation.lettered = False, False
    doc.save()
    saved = (doc.path / "document.md").read_text(encoding="utf-8")
    assert "## Discussion" in saved and "sec:end" in saved


def test_reading_again_drops_what_was_not_saved(doc: decker.Document):
    before = doc.text
    doc.append_paragraph("Never saved.")
    doc.reload()
    assert doc.text == before


def test_the_author_is_the_one_given(monkeypatch: pytest.MonkeyPatch):
    from decker_kit.document import default_author

    monkeypatch.setenv("DECKER_AUTHOR", "Ana Lopes")
    assert default_author() == "Ana Lopes"
    monkeypatch.delenv("DECKER_AUTHOR")
    assert default_author()


def test_a_slide_starts_a_section_and_takes_a_picture_from_memory(tmp_path: Path, program: str):
    import base64

    dot = base64.b64decode(
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="
    )
    with decker.create_presentation(tmp_path / "talk", title="Tides") as talk:
        slide = talk.slides[0] if talk.slide_count else talk.add_slide()
        assert talk.slide_ids == [one.id for one in talk.slides]
        assert slide.section is None
        slide.section = "Tides"
        assert slide.section == "Tides"
        picture = slide.add_image(dot, "dot.png")
        assert picture.kind == "picture"
        talk.save()
        saved = (tmp_path / "talk" / "presentation.toml").read_text(encoding="utf-8")
    assert 'section = "Tides"' in saved and "dot" in saved
