"""Finding the program, and what happens when it is wrong or missing."""

from __future__ import annotations

import os
import stat
import sys
from pathlib import Path

import pytest

import decker
from decker import _transport


def test_a_missing_program_is_explained(monkeypatch: pytest.MonkeyPatch, tmp_path: Path):
    monkeypatch.setenv("DECKER_BIN", str(tmp_path / "no-such-program"))
    with pytest.raises(decker.ProgramNotFound, match="DECKER_BIN"):
        decker.open(tmp_path)


def test_a_program_that_is_not_decker_is_refused(monkeypatch: pytest.MonkeyPatch, tmp_path: Path):
    # A program that ends at once: the script is told, not left waiting.
    if sys.platform == "win32":
        # Windows starts programs by their ending, not by a first line.
        fake = tmp_path / "decker.cmd"
        fake.write_text("@exit /b 3\n")
    else:
        fake = tmp_path / "decker"
        fake.write_text(f"#!{sys.executable}\nimport sys\nsys.exit(3)\n")
    fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
    monkeypatch.setenv("DECKER_BIN", str(fake))
    with pytest.raises(decker.ConnectionLost) as lost:
        decker.open(tmp_path)
    assert str(fake) in str(lost.value), "it does not say which program was started"


def test_a_program_of_another_version_is_a_version_mismatch(monkeypatch: pytest.MonkeyPatch, tmp_path: Path, program: str):
    monkeypatch.setattr(_transport, "SCHEMA_FINGERPRINT", "0000000000000000")
    with pytest.raises(decker.VersionMismatch, match="does not match"):
        decker.open(tmp_path)
    # The host that was started for the check has been ended.
    assert _transport.shared._host is None


def test_a_program_that_speaks_another_protocol_is_refused(monkeypatch: pytest.MonkeyPatch, tmp_path: Path, program: str):
    monkeypatch.setattr(_transport, "PROTOCOL", 999)
    with pytest.raises(decker.VersionMismatch, match="999"):
        decker.open(tmp_path)


def test_the_program_is_found_in_a_checkout(monkeypatch: pytest.MonkeyPatch, program: str):
    monkeypatch.delenv("DECKER_BIN", raising=False)
    monkeypatch.setenv("PATH", "")
    found = _transport.find_program()
    assert os.path.basename(found).startswith("decker") and "target" in found
    monkeypatch.setenv("DECKER_BIN", program)
