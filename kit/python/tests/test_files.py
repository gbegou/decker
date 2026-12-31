"""A document or presentation kept as one file (``.dkw``, ``.dks``): made, opened, saved,
changed by someone else, and opened twice."""

from __future__ import annotations

import zipfile
from pathlib import Path

import pytest

import decker_kit as decker


def test_a_document_file_is_made_saved_closed_and_read_again(tmp_path: Path, program: str):
    file = tmp_path / "Thèse de maîtrise.dkw"
    with decker.create(file, title="Mémoire", author="Test") as doc:
        assert doc.path == file.resolve()
        assert (doc.folder / "document.md").is_file()
        doc.append_paragraph("L'eau profonde.")
        doc.save()
    # One file: a zip whose first entry says what it is.
    assert file.is_file()
    with zipfile.ZipFile(file) as archive:
        assert archive.namelist()[0] == ".decker"
        assert "document.md" in archive.namelist()
    with decker.open(file, author="Test") as again:
        assert [block.text for block in again.paragraphs()][-1] == "L'eau profonde."
        again.export_pdf(tmp_path / "out.pdf")
    assert (tmp_path / "out.pdf").read_bytes().startswith(b"%PDF")
    # Nothing is left of the working folder once the file is closed and saved.
    assert not any((tmp_path / "config" / "open").glob("*"))


def test_a_file_changed_by_someone_else_is_not_overwritten_unless_asked(tmp_path: Path, program: str):
    file = tmp_path / "partagé.dkw"
    theirs = tmp_path / "theirs.dkw"
    with decker.create(theirs, title="Theirs", author="Co-author") as other:
        other.append_paragraph("Their words, many more than ours.")
        other.save()
    with decker.create(file, title="Ours", author="Test") as doc:
        theirs.replace(file)
        doc.append_paragraph("Our words.")
        with pytest.raises(decker.Refused, match="changed on disk"):
            doc.save()
        doc.save(overwrite=True)
    with decker.open(file) as again:
        assert again.title == "Ours"


@pytest.mark.parametrize("name", ["once.dkw", "once"])
def test_a_file_or_a_folder_the_script_opens_again_is_the_same_document(tmp_path: Path, program: str, name: str):
    place = tmp_path / name
    with decker.create(place, title="Once") as document:
        with decker.open(place if place.is_file() else place / "document.md") as again:
            assert again is document
        # Closed as many times as it was opened: not before.
        document.save()
        # The program itself has it open once: whoever asks for it otherwise is refused.
        with pytest.raises(decker.Refused, match="already open"):
            document._host.call({"type": "Open", "value": {"path": str(place), "author": "Test"}})
    decker.open(place).close()


def test_a_presentation_file_and_a_folder_are_opened_the_same_way(tmp_path: Path, program: str):
    file = tmp_path / "Conférence.dks"
    with decker.create_presentation(file, title="La mer", theme="Plain", author="Test") as talk:
        assert isinstance(talk, decker.Presentation)
        assert talk.path == file.resolve()
        assert (talk.folder / "presentation.toml").is_file()
        talk.save()
    with decker.open(file) as again:
        assert isinstance(again, decker.Presentation)
    # A folder keeps its meaning: the path is the folder.
    folder = tmp_path / "talk"
    with decker.create_presentation(folder, title="Folder") as talk:
        assert talk.path == folder.resolve() == talk.folder


def test_a_presentation_written_by_someone_else_is_read_at_once(tmp_path: Path, program: str):
    folder = tmp_path / "talk"
    with decker.create_presentation(folder, title="La mer", author="Test") as talk:
        talk.save()
        assert talk.title == "La mer"
        file = folder / "presentation.toml"
        file.write_text(file.read_text(encoding="utf-8").replace("La mer", "Le vent"), encoding="utf-8")
        assert talk.title == "Le vent"
