"""Turning rich text into plain words and plain words into rich text.

A text of decker is a list of *inlines*: runs of characters with a style, and atoms (a
formula, a citation, a reference, a note, a line break) that each take one place. A script
mostly wants plain words; these functions go between the two.
"""

from __future__ import annotations

import copy
from typing import Any

#: The style of plain characters: every switch off. The names and types are those of
#: ``CharStyle`` in the schema; ``tests/test_wire.py`` fails if they drift apart.
PLAIN_STYLE: dict[str, Any] = {
    "bold": False,
    "italic": False,
    "underline": False,
    "strike": False,
    "small_caps": False,
    "code": False,
    "script": "Normal",
}

#: What a place that is not a character stands for in :func:`places`.
ATOM = "￼"


def runs(words: str) -> list[dict[str, Any]]:
    """The text of the plain words ``words``: one run, with a line break where ``words``
    has a new line. Empty words make an empty text."""
    pieces = words.split("\n")
    inlines: list[dict[str, Any]] = []
    for index, piece in enumerate(pieces):
        if index:
            inlines.append({"kind": {"type": "LineBreak"}, "comments": []})
        if piece:
            style = copy.deepcopy(PLAIN_STYLE)
            inlines.append({"kind": {"type": "Run", "value": {"text": piece, "style": style}}, "comments": []})
    return inlines


def plain(text: list[dict[str, Any]]) -> str:
    """The words of a text, as one string.

    A formula is written between dollars, a citation as ``[@key]``, a reference as
    ``@label``; a note is left out, a line break is a new line.
    """
    words: list[str] = []
    for inline in text:
        kind = inline["kind"]
        kind_type = kind["type"]
        value = kind.get("value")
        if kind_type == "Run":
            words.append(value["text"])
        elif kind_type == "Math":
            words.append(f"${value['source']}$")
        elif kind_type == "Citation":
            words.append("[" + "; ".join("@" + item["key"] for item in value["items"]) + "]")
        elif kind_type == "Reference":
            words.append("@" + value["label"])
        elif kind_type == "Acronym":
            words.append(value["key"])
        elif kind_type == "LineBreak":
            words.append("\n")
    return "".join(words)


def places(text: list[dict[str, Any]]) -> str:
    """The text as the places the host counts: one character for each character of a
    run, one :data:`ATOM` for each atom. A position in the document is an offset into this."""
    out: list[str] = []
    for inline in text:
        kind = inline["kind"]
        if kind["type"] == "Run":
            out.append(kind["value"]["text"])
        else:
            out.append(ATOM)
    return "".join(out)


def inlines_in(value: Any) -> list[dict[str, Any]]:
    """Every inline element found anywhere inside a block's data, however deep (the text
    of a paragraph, of a caption, of a cell)."""
    found: list[dict[str, Any]] = []
    if isinstance(value, dict):
        if "kind" in value and "comments" in value and isinstance(value["kind"], dict):
            found.append(value)
        for inner in value.values():
            found.extend(inlines_in(inner))
    elif isinstance(value, list):
        for inner in value:
            found.extend(inlines_in(inner))
    return found
