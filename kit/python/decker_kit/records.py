"""Small read-only records that tell a script about a document."""

from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING:
    from .blocks import Block


@dataclass(frozen=True)
class Diagnostic:
    """A problem decker found in the document: a missing picture, a cross-reference that points to nothing, a
    block Typst refused."""

    severity: str
    """``"error"``, ``"warning"`` or ``"note"``."""
    code: str
    """A short name for the kind of problem, such as ``"label.unused"``."""
    message: str
    """A sentence for a person."""
    hint: str | None
    """What to do about it, when the program knows."""
    block: int | None
    """The identity of the block it is about, when it is about one."""

    def __str__(self) -> str:
        return f"{self.severity}: {self.message}"

    @staticmethod
    def of(wire: dict[str, Any]) -> Diagnostic:
        """Makes a diagnostic from the program's record."""
        place = wire["place"]
        block = place.get("value") if place["type"] == "Block" else None
        if place["type"] == "Text":
            block = place["value"]["block"]
        return Diagnostic(wire["severity"].lower(), wire["code"], wire["message"], wire.get("hint"), block)


@dataclass(frozen=True)
class Chapter:
    """A chapter: a level 1 heading and everything up to the next one. The lists at the end of the document, such as
    the bibliography and the index, don't belong to a chapter."""

    title: str
    """Its title, as plain words."""
    file: str | None
    """The file it is kept in, from the folder of the document (``"chapters/tank.md"``); ``None`` when it
    is in the main file. See :meth:`decker_kit.Document.keep_in_files`."""
    blocks: list[Block]
    """Its blocks, its heading first."""


@dataclass(frozen=True)
class Entry:
    """An entry in the document's bibliography (read only)."""

    key: str
    """The key it is cited by: ``smith2020``."""
    kind: str
    """What it is: ``"article"``, ``"book"``…"""
    title: str
    authors: list[str]
    year: str
    cited: bool
    """Whether the text cites it."""


@dataclass(frozen=True)
class Measures:
    """The page and text sizes, in points (72 per inch). Use them to make a figure that fits; see
    :func:`decker_kit.plot.figure`."""

    page_width: float
    page_height: float
    text_width: float
    """The width of the block of text, all columns together."""
    column_width: float
    columns: int
    fonts: list[str]
    """The fonts of the running text, in the order they are tried; empty for decker's own."""
    size: float
    """The size of the running text."""


@dataclass(frozen=True)
class Reference:
    """A cross-reference in the text: ``@fig:tank``."""

    label: str
    block: Block
    """The block the reference is written in."""


@dataclass(frozen=True)
class Citation:
    """A citation in the text: ``[@smith2020; @lee2021]``."""

    keys: list[str]
    block: Block
    """The block the citation is written in."""


@dataclass(frozen=True)
class Selection:
    """What the person has selected in the document, in a macro."""

    kind: str
    """``"nothing"``, ``"text"`` (a caret or some words) or ``"block"``."""
    block: Block | None
    """The block the selection is in, or all of."""
    start: int | None
    """For text: where it starts, as a count of places from the start of the block's text."""
    end: int | None
    """For text: where it ends; the same as ``start`` for a caret."""


__all__ = ["Citation", "Diagnostic", "Measures", "Reference", "Selection", "Entry"]
