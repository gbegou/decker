"""Versions of a document, and working on it with others.

These are the buttons of the Versions panel in decker Write, as methods: save a version, share the
document, send your changes, receive the others'. What you receive waits as tracked changes, exactly
as in the app.
"""

from __future__ import annotations

import os
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Literal

from .errors import Refused
from .records import Diagnostic


@dataclass(frozen=True)
class Version:
    """A saved version of a document or presentation."""

    id: str
    """What :meth:`~decker_kit.Document.restore_version` takes."""
    author: str
    date: str
    """When it was saved, such as ``"2026-12-07T14:30:00Z"``."""
    note: str
    """What the author said about it."""


@dataclass(frozen=True)
class Received:
    """What :meth:`~decker_kit.Document.receive` or :meth:`~decker_kit.Document.merge_word` brought."""

    author: str | None
    """Who sent it, or ``None`` if there was nothing new."""
    to_review: int
    """How many tracked changes and proposals now wait in the document, yours included."""
    conflicts: int
    """In how many places you both changed the same words. Accept to take theirs, reject to keep yours."""
    same_sentence: int
    """How many sentences you both changed in different words. Both changes are in: read them again."""
    choices: int
    """How many things you both changed outside the text: see :meth:`~decker_kit.Document.choices`."""
    moved: list[str]
    """What they did that isn't marked in the text, such as ``"Section 3.2 moved after Section 4.1"``."""
    problems: list[Diagnostic]
    """What decker couldn't read in a Word file."""


@dataclass(frozen=True)
class Choice:
    """Something outside the text that you and a co-author changed in different ways: a bibliography entry, a
    notation, a file or a field of the title block. Yours stays until you choose."""

    id: int
    """What :meth:`~decker_kit.Document.choose` takes."""
    kind: str
    """``"entry"``, ``"notation"``, ``"file"``, ``"title"`` or ``"picture"``."""
    name: str
    """The entry's key, or the name of the notation, file or field."""
    author: str
    """Who changed it too."""
    mine: str | None
    """Yours, or ``None`` if you deleted it or it's a file."""
    theirs: str | None
    """Theirs, or ``None`` if they deleted it. For a file, the name of their copy, next to yours."""


class _Open:
    """What the methods below need of the document or presentation they are part of, which has them."""

    def _call(self, kind: str, **fields: Any) -> dict[str, Any]:
        """Makes a call about this document and gives the reply."""
        raise NotImplementedError

    def _flush(self) -> None:
        """Sends the changes that are queued."""
        raise NotImplementedError

    def _invalidate(self) -> None:
        """Forgets what was read."""
        raise NotImplementedError

    def _run(self, command: dict[str, Any]) -> None:
        """Queues an editing command."""
        raise NotImplementedError


def _signer(name: str | None) -> dict[str, str]:
    """Who signs a version, as the program takes it."""
    from .document import default_author

    return {"name": name or default_author(), "email": ""}


def _versions_of(reply: dict[str, Any]) -> list[Version]:
    """The versions in an answer of the program."""
    return [Version(one["id"], one["author"], one["date"], one["note"]) for one in reply["value"]["versions"]]


def _opened(reply: dict[str, Any]) -> dict[str, Any]:
    """The same answer, once it is sure that the shared place let us in."""
    if reply["type"] == "NeedsKey":
        raise Refused("The repository asks you to sign in. Pass user= and token=.")
    return reply


class Versioned(_Open):
    """The versions of a document or presentation."""

    def versions(self) -> list[Version]:
        """The saved versions, the latest first."""
        self._flush()
        return _versions_of(self._call("Versions"))

    def save_version(self, note: str = "", author: str | None = None) -> Version:
        """Saves the file and keeps it as a version you can come back to. ``note`` says what it is, such as
        ``"Sent to the group"``. If nothing changed since the last version, it raises :class:`Refused`."""
        self._flush()
        return _versions_of(self._call("SaveVersion", note=note, signer=_signer(author)))[0]

    def restore_version(self, version: Version | str, author: str | None = None) -> None:
        """Puts everything back as it was in a version. decker saves what you have now as a version first."""
        self._flush()
        name = version.id if isinstance(version, Version) else version
        self._call("RestoreVersion", version=name, signer=_signer(author))
        self._invalidate()


class Shared(Versioned):
    """Working on a document with others."""

    def share(self, place: str | os.PathLike[str]) -> None:
        """Chooses where you share the document: a folder you can all reach, or a repository's address that starts
        with ``https://``. Then call :meth:`send`."""
        self._flush()
        where = str(place)
        self._call("ShareWith", place=where if "://" in where else str(Path(where).resolve()))

    def send(self, *, user: str = "", token: str = "", author: str | None = None) -> None:
        """Sends your changes to the others. decker saves the document, and keeps a version if it changed. If the
        repository asks you to sign in, pass your ``user`` name and an access ``token``.

        It raises :class:`Refused` while changes you received wait for a decision."""
        self._flush()
        _opened(self._call("Send", key={"name": user, "secret": token}, signer=_signer(author)))

    def receive(self, *, user: str = "", token: str = "", author: str | None = None) -> Received:
        """Receives what the others sent, as tracked changes with their names. decker saves what you had as a
        version first."""
        self._flush()
        reply = _opened(self._call("Receive", key={"name": user, "secret": token}, signer=_signer(author)))
        self._invalidate()
        return _received(reply["value"])

    def merge_word(self, path: str | os.PathLike[str], author: str | None = None) -> Received:
        """Merges a Word file a co-author sent back: what they changed becomes tracked changes with their name.
        decker saves what you had as a version first."""
        self._flush()
        reply = self._call("MergeWord", path=str(Path(path).resolve()), signer=_signer(author))
        self._invalidate()
        return _received(reply["value"])

    def choices(self) -> list[Choice]:
        """What you and a co-author both changed outside the text, and that waits for you to choose."""
        self._flush()
        found = self._call("Review")["value"]["differences"]
        return [
            Choice(one["id"], one["of"].lower(), one["name"], one["author"], shown["ours"], one.get("theirs"))
            for shown in found
            if not (one := shown["difference"]).get("proposed")
        ]

    def choose(self, choice: Choice | int, keep: Literal["mine", "theirs", "both"]) -> None:
        """Keeps ``"mine"``, ``"theirs"``, or ``"both"``, with theirs under another name."""
        if keep not in ("mine", "theirs", "both"):
            raise ValueError('keep must be "mine", "theirs" or "both"')
        self._flush()
        number = choice.id if isinstance(choice, Choice) else choice
        self._call("Choose", difference=number, keep=keep.capitalize())
        self._invalidate()

    def accept_all(self) -> None:
        """Accepts all the tracked changes and proposals. What :meth:`choices` lists still waits."""
        self._decide("Accept")

    def reject_all(self) -> None:
        """Rejects all the tracked changes and proposals. What :meth:`choices` lists still waits."""
        self._decide("Reject")

    def _decide(self, decision: str) -> None:
        """Decides on everything that is tracked."""
        self._run({"type": "Decide", "value": {"scope": {"type": "All"}, "decision": decision}})
        self._flush()


def _received(wire: dict[str, Any]) -> Received:
    """What a merge brought, from the program's record."""
    return Received(
        wire["from"],
        wire["to_review"],
        wire["conflicts"],
        wire["same_sentence"],
        wire["differences"],
        list(wire["moved"]),
        [Diagnostic.of(one) for one in wire.get("problems", [])],
    )


def join(place: str | os.PathLike[str], path: str | os.PathLike[str], *, user: str = "", token: str = "") -> None:
    """Makes your own copy of a document that somebody shares, at ``path``: a ``.dkw`` file or a new folder. Then open
    it with :func:`decker_kit.open`."""
    from ._transport import shared

    where = str(place)
    fields = {
        "place": where if "://" in where else str(Path(where).resolve()),
        "path": str(Path(path).resolve()),
        "key": {"name": user, "secret": token},
    }
    host = shared.acquire()
    try:
        _opened(host.call({"type": "Join", "value": fields}))
    finally:
        shared.release()
