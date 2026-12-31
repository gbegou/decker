"""What the tests share: the real ``decker`` program from ``kit/target``, a copy of a
test folder for each test, and a skip with a clear message when the program is not built."""

from __future__ import annotations

import os
import shutil
import sys
from pathlib import Path

import pytest

PYTHON = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PYTHON))

import decker_kit as decker  # noqa: E402
from decker_kit._transport import find_program  # noqa: E402
from decker_kit.errors import ProgramNotFound  # noqa: E402


def pytest_collection_modifyitems(config: pytest.Config, items: list[pytest.Item]) -> None:
    """Skips the tests that need the program when it is not built, saying how to build it."""
    try:
        os.environ["DECKER_BIN"] = os.environ.get("DECKER_BIN") or find_program()
    except ProgramNotFound:
        skip = pytest.mark.skip(reason="the decker program is not built: run `cargo build -p decker` in kit/")
        for item in items:
            if "needs_program" in item.keywords or "program" in getattr(item, "fixturenames", ()):
                item.add_marker(skip)


@pytest.fixture(autouse=True)
def _own_working_folders(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Keeps the working folders of files that are open (and the person's settings) in the
    folder of the test, so that no test touches the real ones."""
    monkeypatch.setenv("DECKER_SETTINGS_FOLDER", str(tmp_path / "config"))


@pytest.fixture
def program() -> str:
    """The path of the program under test."""
    return os.environ["DECKER_BIN"]


@pytest.fixture
def folder(tmp_path: Path, program: str) -> Path:
    """A folder with a small document in it: a heading, two paragraphs, a figure label."""
    place = tmp_path / "report"
    place.mkdir()
    (place / "document.md").write_text(
        "# Tank runs\n\nWe ran the tank twice. The first run was slow.\n\nThe second run was faster.\n",
        encoding="utf-8",
    )
    return place


@pytest.fixture
def doc(folder: Path) -> "decker.Document":
    """The document of ``folder``, open, closed again at the end of the test."""
    document = decker.open(folder, author="Test")
    assert isinstance(document, decker.Document)
    yield document  # type: ignore[misc]
    document.close()
