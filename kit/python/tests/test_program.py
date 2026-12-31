"""Finding the program, and what happens when it is wrong or missing."""

from __future__ import annotations

import os
import stat
import sys
from pathlib import Path
from typing import Any

import pytest

import decker_kit as decker
from decker_kit import _match, _transport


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


def _with_schema(monkeypatch: pytest.MonkeyPatch, schema: dict[str, Any]) -> None:
    """Makes this package one that was built with other messages."""
    monkeypatch.setattr(_transport, "SCHEMA_FINGERPRINT", "0000000000000000")
    monkeypatch.setattr(_match, "own_schema", lambda: schema)


def test_a_program_of_another_build_is_refused_with_what_differs(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, program: str
):
    schema = _match.own_schema()
    schema["$defs"]["Measures"]["properties"]["ink"] = {"type": "string"}
    _with_schema(monkeypatch, schema)
    with pytest.raises(decker.VersionMismatch) as mismatch:
        decker.open(tmp_path)
    said = str(mismatch.value)
    assert "Measures" in said and "two different builds" in said and program in said
    # The host that was started for the check has been ended.
    assert _transport.shared._host is None


def test_a_program_that_only_knows_more_than_the_package_is_used(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, program: str
):
    schema = _match.own_schema()
    calls = schema["$defs"]["Call"]["oneOf"]
    calls[:] = [call for call in calls if call["properties"]["type"]["const"] != "Fonts"]
    del schema["$defs"]["Measures"]["properties"]["fonts"]
    schema["$defs"]["Measures"]["required"].remove("fonts")
    _with_schema(monkeypatch, schema)
    with decker.create(tmp_path / "paper", title="T") as doc:
        doc.append_paragraph("Text.")


def test_a_call_that_is_gone_or_wants_more_is_a_difference():
    older, newer = _match.own_schema(), _match.own_schema()
    calls = newer["$defs"]["Call"]["oneOf"]
    gone = next(call for call in calls if call["properties"]["type"]["const"] == "Fonts")
    calls.remove(gone)
    more = next(call for call in calls if call["properties"]["type"]["const"] == "Close")
    more["properties"]["value"]["required"].append("why")
    assert _match.differences(older, newer) == ["Call Fonts", "Call Close"]
    assert _match.differences(older, older) == []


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
