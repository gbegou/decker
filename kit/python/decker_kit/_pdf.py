"""The options of a PDF, as a script gives them and as the program takes them; and the title block,
which holds those that are kept.

Every option left out is as the document says; one that is given is for that file only.
"""

from __future__ import annotations

import datetime
from collections.abc import Mapping
from typing import Any

from ._text import runs
from ._whole import with_authors

#: The fields of the metadata of a file.
_FIELDS = ("title", "authors", "subject", "keywords", "date")


def file_metadata(kept: Mapping[str, Any], given: Mapping[str, Any]) -> dict[str, Any]:
    """The metadata a document asks for its files, with some fields changed."""
    asked = dict(kept)
    for name, value in given.items():
        if name not in asked:
            raise TypeError(f"The metadata has no field {name!r}. It has: {', '.join(asked)}.")
        if name in ("authors", "keywords") and isinstance(value, str):
            raise TypeError(f"{name} is a list of texts.")
        if name == "date":
            # A date of Python, or one of the words "automatic" and "none".
            value = value.isoformat()[:10] if isinstance(value, datetime.date) else (value or "none")
        elif name == "subject":
            value = value or ""
        elif name in ("authors", "keywords") and value is not None:
            value = list(value)
        asked[name] = value
    return asked


def title_block(meta: dict[str, Any], fields: Mapping[str, Any]) -> dict[str, Any]:
    """A title block with some fields changed: the rich texts are given as plain words."""
    for name, value in fields.items():
        if name not in meta:
            raise TypeError(f"The title block has no field {name!r}.")
        if name == "authors":
            meta = with_authors(meta, value)
        elif name == "editions":
            meta[name] = [_edition(one) for one in value]
        elif name == "file":
            meta[name] = file_metadata(meta[name], value)
        else:
            meta[name] = runs(value) if name in ("title", "summary") else value
    return meta


def _edition(given: Mapping[str, Any]) -> dict[str, Any]:
    """An edition as the program has it."""
    exam = {"answers": "space", "question_text": False, **given.get("exam", {})}
    return {**given, "name": given.get("name", ""), "shows": list(given.get("shows", ())), "values": given.get("values", ""), "exam": exam}


def choices(
    kept: Mapping[str, Any],
    *,
    standard: str | None,
    pages: str | None,
    chapter: str | None = None,
    tagged: bool,
    anonymous: bool | None,
    hide_authors: bool | None,
    edition: str | None = None,
    values: str | None = None,
    metadata: Mapping[str, Any] | None,
) -> dict[str, Any]:
    """The program's ``PdfChoices``; ``kept`` is the metadata the document asks for."""
    given = dict(metadata or {})
    for name in given:
        if name not in _FIELDS:
            raise TypeError(f"The metadata has no field {name!r}. It has: {', '.join(_FIELDS)}.")
    if anonymous and given:
        raise ValueError("An anonymous file has no metadata: give anonymous=True or metadata, not both.")
    if anonymous is None and given:
        # Metadata given by hand is wanted, whatever the document says.
        anonymous = False
    if anonymous is not None:
        given["anonymous"] = bool(anonymous)
    return {
        "standard": standard,
        "tagged": tagged,
        "pages": pages or "",
        "chapter": chapter,
        "metadata": file_metadata(kept, given),
        "hide_authors": hide_authors,
        "edition": edition,
        "values": values,
    }
