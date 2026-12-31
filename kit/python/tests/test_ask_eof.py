"""Asking when the input says it is a terminal and then has nothing to give, as NUL does on Windows."""

import io

import pytest

from decker_kit import _ask, fields
from decker_kit.errors import Abort


class _EmptyTerminal(io.StringIO):
    """An input that claims to be a terminal and ends at once."""

    def isatty(self) -> bool:
        return True


def test_an_input_that_ends_gives_what_the_field_starts_with(
    monkeypatch: pytest.MonkeyPatch,
):
    monkeypatch.setattr("sys.stdin", _EmptyTerminal())
    assert _ask._one("points", fields.Number("Points", 20)) == 20


def test_an_input_that_ends_stops_a_field_with_no_start(
    monkeypatch: pytest.MonkeyPatch,
):
    monkeypatch.setattr("sys.stdin", _EmptyTerminal())
    with pytest.raises(Abort, match="--answer bank"):
        _ask._one("bank", fields.Document("Bank"))
