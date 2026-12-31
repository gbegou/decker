"""The options of a PDF from Python: for one file, and kept in the title block."""

from __future__ import annotations

import datetime
from pathlib import Path

import pytest

import decker_kit as decker

SVG = b'<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="red"/></svg>'


@pytest.fixture
def doc(tmp_path: Path, program: str) -> "decker.Document":
    """A document of two pages with a title, an author, a formula and a figure."""
    with decker.create(tmp_path / "doc", title="Zebulon tides", author="Test") as made:
        made.set_metadata(authors=[{"name": "Ana Kervella", "affiliations": [], "email": "", "orcid": "", "corresponding": False}])
        made.append_markdown("# One\n\n$$ x^2 $$ {#eq:square}")
        made.append_figure(SVG, "A square", label="fig:square", name="square.svg")
        yield made  # type: ignore[misc]


def test_what_is_given_is_for_one_file_and_the_document_stays_as_it_was(doc: decker.Document, tmp_path: Path):
    path, before = tmp_path / "out.pdf", doc.metadata
    doc.export_pdf(path, metadata={"title": "Quokka", "date": datetime.date(2026, 3, 14)}, tagged=False)
    written = path.read_bytes()
    assert b"Quokka" in written and b"2026-03-14" in written and b"Kervella" in written
    doc.export_pdf(path, anonymous=True, hide_authors=True)
    written = path.read_bytes()
    assert b"Kervella" not in written and b"Zebulon" not in written and b"CreationDate" not in written
    assert doc.metadata == before
    with pytest.raises(decker.Refused, match="no page 9"):
        doc.export_pdf(path, pages="9")
    with pytest.raises(ValueError):
        doc.export_pdf(path, anonymous=True, metadata={"title": "Quokka"})
    with pytest.raises(TypeError):
        doc.export_pdf(path, metadata={"author": "Ana"})


def test_what_is_kept_is_in_every_file(doc: decker.Document, tmp_path: Path):
    path = tmp_path / "out.pdf"
    doc.set_metadata(file={"anonymous": True, "subject": "Tides"}, hide_authors=True)
    doc.export_pdf(path)
    assert b"Kervella" not in path.read_bytes()
    # Metadata given by hand is wanted, and the rest is as it is kept.
    doc.export_pdf(path, metadata={"title": None})
    assert b"Zebulon" in path.read_bytes() and b"Tides" in path.read_bytes()


def test_a_standard_says_what_it_misses(doc: decker.Document, tmp_path: Path):
    assert doc.check_pdf() == []
    (missing,) = doc.check_pdf(standard="ua-1")
    assert missing.code == "pdf.description" and doc.block(missing.block).label == "fig:square"
    doc.figure("fig:square").alts = ["A red square"]
    doc.block("eq:square").alt = "a square, too"
    assert doc.check_pdf(standard="ua-1") == []
    path = tmp_path / "out.pdf"
    doc.export_pdf(path, standard="ua-1")
    assert b"pdfuaid" in path.read_bytes()


def test_a_presentation_has_the_same_options(tmp_path: Path, program: str):
    path = tmp_path / "talk.pdf"
    with decker.create_presentation(tmp_path / "talk", title="Zebulon tides", author="Test") as talk:
        slide = talk.slides[0]
        picture = slide.add_picture(SVG, name="red.svg")
        formula = slide.add_formula("x^2")
        assert [one.code for one in talk.check_pdf(standard="ua-1")] == ["pdf.description"]
        picture.alt, formula.alt = "A red rectangle", "a square"
        assert picture.alt == "A red rectangle" and talk.check_pdf(standard="ua-1") == []
        talk.export_pdf(path, per_click=True, standard="ua-1")
        assert b"pdfuaid" in path.read_bytes()
        talk.title = "Quokka"
        talk.set_metadata(file={"subject": "Waves"})
        talk.export_pdf(path)
        assert b"Quokka" in path.read_bytes() and b"Waves" in path.read_bytes()
        with pytest.raises(TypeError):
            slide.elements[0].alt


def test_an_edition_leaves_out_what_it_does_not_show(doc: decker.Document, tmp_path: Path):
    doc.append_markdown("::: {.solution}\n" + "Because.\n\n" * 90 + ":::\n\n::: {only=\"internal\"}\nThe cost.\n:::")
    paper, key = tmp_path / "paper.pdf", tmp_path / "key.pdf"
    doc.export_pdf(paper)
    doc.export_pdf(key, edition="all")
    assert key.stat().st_size > paper.stat().st_size + 1000
    said = doc.export(tmp_path / "latex", "latex")
    assert [one.message for one in said if one.code == "edition.left-out"] == ["2 parts were left out."]
    written = (tmp_path / "latex" / "main.tex").read_text(encoding="utf-8")
    assert "Because" not in written and "The cost" not in written
    # Editions of the document's own; the first holds for the next exports.
    doc.set_metadata(editions=[{"id": "key", "name": "Key", "shows": ["solution"]}, {"id": "client"}])
    doc.export_pdf(paper)
    assert paper.stat().st_size > key.stat().st_size - 1000
    doc.export(tmp_path / "key", "latex", edition="key")
    written = (tmp_path / "key" / "main.tex").read_text(encoding="utf-8")
    assert "Because" in written and "The cost" not in written
    with pytest.raises(decker.DeckerError, match="key, client, all"):
        doc.export_pdf(paper, edition="maybe")


def test_a_script_computes_the_values_that_the_formulas_print(tmp_path: Path, program: str):
    with decker.create(tmp_path / "exam", title="Pumps") as doc:
        doc.set_value("D1", 0.25, unit="m", digits=3, description="inlet")
        doc.append_markdown("The pipe is $val.D1$ wide.\n\nIt is $val.Q$.")
        assert any("Q" in one.message for one in doc.diagnostics())
        doc.set_value("Q", 3.2e-2, unit="m^3/s")
        doc.set_value("D1", 0.3)
        assert doc.values()["D1"] == {"value": 0.3, "unit": "m", "digits": 3, "description": "inlet"}
        assert not [one for one in doc.diagnostics() if "alue" in one.message]
        doc.set_value("spare", "water")
        doc.remove_value("spare")
        assert list(doc.values()) == ["D1", "Q"]
        with pytest.raises(decker.Refused):
            doc.set_value("no good", 1)
        doc.save()
        (tmp_path / "exam" / "values-B.toml").write_text("[values.D2]\nvalue = 0.4\n")
        with pytest.raises(decker.Refused, match="has no such value"):
            doc.export_pdf(tmp_path / "b.pdf", values="values-B.toml")
        doc.export(tmp_path / "tex", "latex")
    source = (tmp_path / "tex" / "main.tex").read_text()
    assert "0.300" in source and "val." not in source
