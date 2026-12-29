"""Whether a program and this package, built from different messages, understand each other.

Each has the schema of its messages. A program that only knows more than the package (a new
call, a new field in an answer) does all the package asks, so it is used. When something the
package says or reads is gone or has changed, the two are refused before anything is written,
with the names of what differs.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

#: What is said of a type that changes nothing in the messages.
_ASIDE = {"description", "title", "default", "examples", "$schema", "$comment"}


def own_schema() -> dict[str, Any]:
    """The schema this package was built with."""
    text = (Path(__file__).parent / "_wire" / "schema.json").read_text(encoding="utf-8")
    return dict(json.loads(text))


def differences(mine: dict[str, Any], theirs: dict[str, Any]) -> list[str]:
    """The names of the types of ``mine`` that a program with the schema ``theirs`` does not
    read or write as this package does. Of a union (a call, a command), the variants."""
    own, other = mine["$defs"], theirs["$defs"]
    sent = _sent(own)
    found = []
    for name, shape in own.items():
        if name not in other:
            found.append(name)
        elif "oneOf" in shape and "oneOf" in other[name]:
            variants = [_variant(part) or name for part in shape["oneOf"] if not _within(part, other[name]["oneOf"], name in sent)]
            found += [variant if variant == name else f"{name} {variant}" for variant in variants]
        elif not _covers(shape, other[name], name in sent):
            found.append(name)
    return found


def _sent(definitions: dict[str, Any]) -> set[str]:
    """The names of the types a call can hold: those the program reads."""
    reached: set[str] = set()
    left = ["Call"]
    while left:
        name = left.pop()
        if name in reached or name not in definitions:
            continue
        reached.add(name)
        left += [part.rpartition("/")[2] for part in _references(definitions[name])]
    return reached


def _references(shape: Any) -> list[str]:
    """The references in a part of a schema, however deep."""
    if isinstance(shape, dict):
        own = [shape["$ref"]] if isinstance(shape.get("$ref"), str) else []
        return own + [one for part in shape.values() for one in _references(part)]
    return [one for part in shape for one in _references(part)] if isinstance(shape, list) else []


def _variant(shape: dict[str, Any]) -> str | None:
    """The name of a variant of a union, when it says one."""
    kind = shape.get("properties", {}).get("type", {})
    name = kind.get("const") or shape.get("const")
    return name if isinstance(name, str) else None


def _within(part: Any, others: list[Any], sent: bool) -> bool:
    """Whether one of ``others`` covers ``part``."""
    return any(_covers(part, other, sent) for other in others)


def _covers(mine: Any, theirs: Any, sent: bool) -> bool:
    """Whether a program whose type is ``theirs`` does what is asked of ``mine``: it has all its
    fields and its values, and, of a type that is sent, wants none that this package would leave out."""
    if not isinstance(mine, dict) or not isinstance(theirs, dict):
        return bool(mine == theirs)
    for word in (mine.keys() | theirs.keys()) - _ASIDE:
        own, other = mine.get(word), theirs.get(word)
        if word == "properties":
            own, other = own or {}, other or {}
            if any(name not in other or not _covers(shape, other[name], sent) for name, shape in own.items()):
                return False
        elif word == "required":
            wanted, given = set(own or []), set(other or [])
            # A field this package always sends may be left out there, and one it reads must be there.
            if (sent and given - wanted) or (not sent and wanted - given):
                return False
        elif word in ("oneOf", "anyOf"):
            if not all(_within(part, other or [], sent) for part in own or []):
                return False
        elif word == "enum":
            if set(own or []) - set(other or []):
                return False
        elif word == "items" and isinstance(own, dict):
            if not _covers(own, other, sent):
                return False
        elif own != other:
            return False
    return True


def sentence(names: list[str], program: str, theirs: str, mine: str) -> str:
    """What to tell the person: which two do not go together, on what, and what to do."""
    shown = ", ".join(names[:5]) + (f" and {len(names) - 5} more" if len(names) > 5 else "")
    builds = f"are two different builds of version {mine}" if theirs == mine else f"are versions {theirs} and {mine}"
    return (
        f"{program} and the Python package in {Path(__file__).parent} {builds}, and do not match: they differ in "
        f"{shown}. Install both from the same release. In a checkout of the repository, run "
        f"`cargo build -p decker` and `pip install ./python` in its kit folder."
    )
