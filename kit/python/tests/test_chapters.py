"""A thesis with its chapters in files of their own, from a script."""

from __future__ import annotations

from pathlib import Path

import pytest

import decker

#: Three chapters, with a list that closes the document and is in none.
THESIS = """# Preface

Before.

# The tank {#ch:tank}

Deep water, $ x $.

## Size

Long.

# Tides

See @ch:tank.

::: {.bibliography}
:::
"""


@pytest.fixture(params=["thesis", "thesis.dkw"])
def thesis(request: pytest.FixtureRequest, tmp_path: Path, program: str) -> Path:
    """A saved thesis whose chapters are in files, but the first."""
    place = tmp_path / request.param
    with decker.create(place, title="Waves", author="Test") as doc:
        doc.blocks[0].remove()
        doc.append_markdown(THESIS)
        doc.keep_in_files(*doc.chapters[1:])
        doc.save()
    return place


def test_the_chapters_have_a_title_a_file_and_blocks(thesis: Path):
    with decker.open(thesis) as doc:
        assert [(one.title, one.file) for one in doc.chapters] == [
            ("Preface", None),
            ("The tank", "chapters/tank.md"),
            ("Tides", "chapters/tides.md"),
        ]
        assert [block.text for block in doc.chapters[1].blocks][2:] == ["Size", "Long."]
        assert len(doc.chapters[2].blocks) == 2
        assert "# The tank" in (doc.folder / "chapters" / "tank.md").read_text()
        doc.keep_in_main(doc.chapters[1])
        doc.keep_in_files()
        assert [one.file for one in doc.chapters] == ["chapters/preface.md", "chapters/tank.md", "chapters/tides.md"]
        doc.keep_in_main()
        assert not any(one.file for one in doc.chapters)


@pytest.mark.parametrize("name", ["tank", "chapters/tank.md", "ch:tank"])
def test_a_chapter_is_opened_alone_changed_and_saved(thesis: Path, name: str):
    with decker.open(thesis, chapter=name) as doc:
        assert doc.path.name == "tank.md"
        assert [block.text for block in doc.headings()] == ["The tank", "Size"]
        doc.paragraphs()[-1].text = "Very long."
        with pytest.raises(decker.Refused, match="main document"):
            doc.title = "Other"
            doc.flush()
        doc.save()
    with decker.open(thesis) as doc:
        assert "Very long." in doc.text and "Before." in doc.text and doc.title == "Waves"


def test_a_chapter_that_is_not_there_is_refused_with_the_names(thesis: Path):
    with pytest.raises(decker.Refused, match="chapters/tank.md, chapters/tides.md"):
        decker.open(thesis, chapter="theory")


def test_a_pdf_of_one_chapter(thesis: Path, tmp_path: Path):
    with decker.open(thesis) as doc:
        doc.export_pdf(tmp_path / "tank.pdf", chapter="tank")
        assert (tmp_path / "tank.pdf").read_bytes().startswith(b"%PDF")
        with pytest.raises(decker.Refused, match="theory is not a chapter"):
            doc.export_pdf(tmp_path / "theory.pdf", chapter="theory")
        with pytest.raises(ValueError):
            doc.export_pdf(tmp_path / "x.pdf", chapter="tank", pages="1")
