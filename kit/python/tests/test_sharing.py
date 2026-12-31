"""Versions, and two people who work on one document from their scripts."""

from __future__ import annotations

from pathlib import Path

import decker_kit as decker
import pytest


def test_two_people_share_a_document(tmp_path: Path, program: str) -> None:
    shared = tmp_path / "shared"
    with decker.create(tmp_path / "ana.dkw", title="Tank", author="Ana") as doc:
        doc.append_paragraph("The tank is deep.")
        with pytest.raises(decker.Refused):
            doc.send()
        doc.share(shared)
        doc.send(author="Ana")
    decker.join(shared, tmp_path / "ben.dkw")
    with decker.open(tmp_path / "ben.dkw", author="Ben") as theirs:
        theirs.find("deep")[0].replace("very deep")
        theirs.set_metadata(title="Basin")
        theirs.send(author="Ben")
    with decker.open(tmp_path / "ana.dkw", author="Ana") as doc:
        assert len(doc.versions()) == 1
        doc.title = "Vessel"
        received = doc.receive(author="Ana")
        assert (received.author, received.to_review, received.choices) == ("Ben", 1, 1)
        with pytest.raises(decker.Refused):
            doc.send()
        [choice] = doc.choices()
        assert (choice.kind, choice.name, choice.author) == ("title", "title", "Ben")
        assert "Vessel" in (choice.mine or "") and "Basin" in (choice.theirs or "")
        doc.choose(choice, "theirs")
        doc.accept_all()
        assert doc.title == "Basin"
        assert doc.paragraphs()[-1].text == "The tank is very deep."
        doc.send()
        assert doc.receive().author is None


def test_a_word_file_that_comes_back_waits_as_tracked_changes(tmp_path: Path, program: str) -> None:
    with decker.create(tmp_path / "ana", author="Ana") as doc:
        doc.append_paragraph("The tank is deep.")
        doc.save()
        doc.export(tmp_path / "sent.docx", "word")
        doc.find("deep")[0].replace("deep and cold")
        received = doc.merge_word(tmp_path / "sent.docx")
        # Nobody changed the Word file: nothing of ours is undone.
        assert received.to_review == 0
        assert doc.paragraphs()[-1].text == "The tank is deep and cold."


def test_a_version_is_kept_and_brought_back(tmp_path: Path, program: str) -> None:
    with decker.create(tmp_path / "report", author="Ana") as doc:
        doc.append_paragraph("First.")
        kept = doc.save_version("One paragraph", author="Ana")
        assert (kept.author, kept.note) == ("Ana", "One paragraph")
        with pytest.raises(decker.Refused):
            doc.save_version()
        doc.append_paragraph("Second.")
        doc.restore_version(kept)
        assert doc.paragraphs()[-1].text == "First."
        assert len(doc.versions()) == 3


def test_the_title_block_changed_while_changes_are_tracked_waits(tmp_path: Path, program: str) -> None:
    with decker.create(tmp_path / "report", title="Tank", author="Ana") as doc:
        doc.track_changes = True
        doc.set_metadata(title="Basin")
        assert doc.title == "Tank"
        assert doc.choices() == []
        doc.accept_all()
        assert doc.title == "Basin"
