"""decker from Python: open, read and change decker documents.

>>> import decker
>>> with decker.open("report") as doc:                 # doctest: +SKIP
...     doc.append_markdown("# Results\\n\\nIt works.")
...     doc.save()
...     doc.export_pdf("report.pdf")

The package is a client of the ``decker`` program, which does the work: a script's change is
checked, typeset and undone by the same code as a person's in decker Write. The program
must be installed (see ``DECKER_BIN`` in :func:`decker._transport.find_program`).
"""

from __future__ import annotations

import os
from pathlib import Path
from typing import Any

from . import errors
from ._transport import shared
from ._version import __version__
from .blocks import (
    Block,
    Cell,
    Code,
    Equation,
    Figure,
    Heading,
    ListItem,
    PageBreak,
    Paragraph,
    Quote,
    Table,
    TableColumn,
    Theorem,
)
from .document import Citation, Diagnostic, Document, Match, Measures, Reference, Selection, default_author
from .errors import (
    Abort,
    BlockGone,
    ConnectionLost,
    DeckerError,
    ProgramNotFound,
    Refused,
    StaleMatch,
    VersionMismatch,
)
from .presentation import Presentation

__all__ = [
    "open", "create", "create_presentation", "import_file", "current",
    "Document", "Presentation", "Block", "Paragraph", "Heading", "ListItem", "Quote", "Theorem", "PageBreak",
    "Equation", "Code", "Figure", "Table", "Cell", "TableColumn",
    "Match", "Reference", "Citation", "Selection", "Measures", "Diagnostic",
    "DeckerError", "Refused", "Abort", "VersionMismatch", "ProgramNotFound", "ConnectionLost", "StaleMatch",
    "BlockGone", "errors", "plot", "__version__",
]


def open(path: str | os.PathLike[str], author: str | None = None, recover: bool = False) -> Document | Presentation:  # noqa: A001
    """Opens the document (or presentation) in a folder.

    ``path`` is the folder, or the file in it (``document.md``, ``presentation.toml``).
    ``author`` signs tracked changes and comments (default: the person logged in, or
    ``DECKER_AUTHOR``). A recovery copy left by an earlier run that did not save is
    dropped, unless ``recover=True`` takes it as the document.

    Raises :class:`ProgramNotFound` when the ``decker`` program cannot be found, and
    :class:`Refused` when the folder holds nothing decker can open.
    """
    host = shared.acquire()
    try:
        where = Path(path).resolve()
        opened = host.call({"type": "Open", "value": {"path": str(where), "author": author or default_author()}})
        value = opened["value"]
        session = int(value["session"])
        if value["recovery"]:
            host.call({"type": "Recover", "value": {"session": session, "take": recover}})
        folder = where if where.is_dir() else where.parent
        if value["kind"] == "Document":
            return Document(host, session, folder)
        if value["kind"] == "Presentation":
            return Presentation(host, session, folder)
        host.call({"type": "Close", "value": {"session": session}})
        raise Refused("A Typst project is not a decker document: it cannot be scripted.")
    except BaseException:
        shared.release()
        raise


def create(path: str | os.PathLike[str], title: str = "", author: str | None = None) -> Document:
    """Makes a new document in a folder (made if it is not there) and opens it.

    Raises :class:`Refused` when the folder already holds a document.
    """
    host = shared.acquire()
    try:
        host.call({"type": "Create", "value": {"path": str(Path(path).resolve()), "title": title}})
    finally:
        shared.release()
    document = open(path, author)
    assert isinstance(document, Document)
    return document


def create_presentation(path: str | os.PathLike[str], title: str = "", theme: str = "Plain", author: str | None = None) -> Presentation:
    """Makes a new presentation in a folder (made if it is not there) and opens it. ``theme``
    is the name of a theme decker comes with."""
    host = shared.acquire()
    try:
        host.call({"type": "CreatePresentation", "value": {"path": str(Path(path).resolve()), "title": title, "theme": theme}})
    finally:
        shared.release()
    presentation = open(path, author)
    assert isinstance(presentation, Presentation)
    return presentation


def import_file(source: str | os.PathLike[str], folder: str | os.PathLike[str]) -> list[Diagnostic]:
    """Reads a LaTeX, Markdown, Typst or Word file as a decker document (a PowerPoint
    file as a presentation) in a new folder. Gives what was not understood, and what was
    done instead; open the folder with :func:`open`."""
    host = shared.acquire()
    try:
        reply = host.call({"type": "Import", "value": {"source": str(Path(source).resolve()), "path": str(Path(folder).resolve())}})
    finally:
        shared.release()
    return [Diagnostic.of(one) for one in reply["value"]]


def current() -> Document | Presentation:
    """The document or presentation a macro was started on.

    Macros run from the apps are not there yet: until they are, this raises
    ``RuntimeError``. Open the folder with :func:`open` instead.
    """
    raise RuntimeError(
        "decker.current() is for macros run from decker Write or Stage, which do not run them yet. "
        "Use decker.open(folder) in a script."
    )


def __getattr__(name: str) -> Any:
    """``decker.plot`` is imported when it is first used, so that matplotlib is needed
    only by those who draw."""
    if name == "plot":
        import importlib

        return importlib.import_module(".plot", __name__)
    raise AttributeError(f"module 'decker' has no attribute {name!r}")

