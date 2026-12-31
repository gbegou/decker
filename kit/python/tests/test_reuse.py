"""Slides brought from another presentation, and files of layouts."""

from __future__ import annotations

from pathlib import Path

import pytest

import decker_kit as decker

SVG = b'<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="red"/></svg>'


@pytest.fixture
def other(tmp_path: Path, program: str) -> Path:
    """Another presentation, saved as a file, with a picture on its second slide."""
    (tmp_path / "tank.svg").write_bytes(SVG)
    path = tmp_path / "other.dks"
    with decker.create_presentation(path, title="Tides", theme="Desert") as made:
        slide = made.add_slide(layout="Title and content")
        slide.placeholder("title").text = "In the tank"
        slide.add_picture(tmp_path / "tank.svg")
        made.save()
    return path


def test_slides_come_with_their_pictures(tmp_path: Path, other: Path):
    with decker.create_presentation(tmp_path / "talk", title="Mine", theme="Ocean") as pres:
        first = pres.slides[0]
        pres.add_slide()
        (brought,) = pres.insert_from(other, [1], after=first)
        assert (brought.index, brought.title) == (1, "In the tank")
        assert (tmp_path / "talk/figures/tank.svg").read_bytes() == SVG
        assert pres.not_brought == {}
        assert [one.title for one in pres.insert_from(other, formatting="theirs")] == ["Tides", "In the tank"]
        assert "Desert" in [theme["name"] for theme in pres.model["themes"]]
        with pytest.raises(ValueError, match="ours"):
            pres.insert_from(other, formatting="mine")
        with pytest.raises(decker.DeckerError):
            pres.insert_from(tmp_path / "lost.dks")


def test_layouts_go_through_a_file(tmp_path: Path, other: Path):
    layouts = tmp_path / "lab.dkl"
    with decker.open(other) as pres:
        pres.save_layouts(layouts)
    with decker.create_presentation(tmp_path / "new.dks", title="New", layouts=layouts) as pres:
        assert [slide.title for slide in pres.slides] == ["New"]
        assert [theme["name"] for theme in pres.model["themes"]] == ["Desert"]
    with decker.create_presentation(tmp_path / "talk", theme="Ocean") as pres:
        pres.apply_layouts(layouts)
        assert [theme["name"] for theme in pres.model["themes"]] == ["Desert"]
