"""What a document says about itself when a script asks: small records, only to be read."""

from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING:
    from .blocks import Block


@dataclass(frozen=True)
class Diagnostic:
    """One thing the program has to say about the document: a missing picture, a label
    nothing refers to, a block Typst refused."""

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
        """The diagnostic of the wire's record."""
        place = wire["place"]
        block = place.get("value") if place["type"] == "Block" else None
        if place["type"] == "Text":
            block = place["value"]["block"]
        return Diagnostic(wire["severity"].lower(), wire["code"], wire["message"], wire.get("hint"), block)


@dataclass(frozen=True)
class Chapter:
    """A chapter of a document: a heading of level 1 and what follows it, up to the next one. The lists
    that close the document (its bibliography, its index) are in none."""

    title: str
    """Its title, as plain words."""
    file: str | None
    """The file it is kept in, from the folder of the document (``"chapters/tank.md"``); ``None`` when it
    is in the main file. See :meth:`decker.Document.keep_in_files`."""
    blocks: list[Block]
    """Its blocks, its heading first."""


@dataclass(frozen=True)
class Entry:
    """An entry of the document's bibliography (read only)."""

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
    """The sizes of the page and the text, in points (72 to the inch): what a figure has
    to fit in. See :func:`decker.plot.figure`."""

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
    """What is selected in the document (in a macro, what the person selected)."""

    kind: str
    """``"nothing"``, ``"text"`` (a caret or some words) or ``"block"``."""
    block: Block | None
    """The block the selection is in, or all of."""
    start: int | None
    """For text: where it starts, as a count of places from the start of the block's text."""
    end: int | None
    """For text: where it ends; the same as ``start`` for a caret."""


__all__ = ["Citation", "Diagnostic", "Measures", "Reference", "Selection", "Entry"]
