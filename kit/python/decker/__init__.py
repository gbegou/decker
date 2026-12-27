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
from .document import Chapter, Citation, Diagnostic, Document, Match, Measures, Reference, Selection, Entry, default_author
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
from .pictures import Picture
from .presentation import Presentation, Selection as PresentationSelection
from .slides import Element, ElementGone, Rect, Slide

__all__ = [
    "open", "create", "create_presentation", "import_file", "current",
    "Document", "Presentation", "Slide", "Element", "Rect", "ElementGone", "PresentationSelection", "Picture", "Block", "Paragraph", "Heading", "ListItem", "Quote", "Theorem", "PageBreak",
    "Equation", "Code", "Figure", "Table", "Cell", "TableColumn",
    "Match", "Reference", "Chapter", "Citation", "Entry", "Selection", "Measures", "Diagnostic",
    "DeckerError", "Refused", "Abort", "VersionMismatch", "ProgramNotFound", "ConnectionLost", "StaleMatch",
    "BlockGone", "errors", "plot", "__version__",
]


def open(  # noqa: A001
    path: str | os.PathLike[str], author: str | None = None, recover: bool = False, *, chapter: str | None = None
) -> Document | Presentation:
    """Opens a document (or presentation), kept as one file or as a folder.

    ``path`` is the ``.dkw`` file of a document (``.dks`` for a presentation), or the
    folder, or the file in it (``document.md``, ``presentation.toml``). A file is unpacked
    while it is open, and ``save()`` packs it again, the versions with it. What is open in
    an app is refused (:class:`Refused`) rather than opened twice, a folder too.
    ``author`` signs tracked changes and comments (default: the person logged in, or
    ``DECKER_AUTHOR``). A recovery copy left by an earlier run that did not save is
    dropped, unless ``recover=True`` takes it as the document.

    ``chapter`` opens one chapter alone, which is quicker in a thesis: by its file
    (``"chapters/tank.md"``), the name of that file (``"tank"``) or the label of its heading. The
    chapter has the numbers of the whole, and ``save()`` writes its file only. The path of that file
    does the same.

    Raises :class:`ProgramNotFound` when the ``decker`` program cannot be found, and
    :class:`Refused` when the path holds nothing decker can open.
    """
    host = shared.acquire()
    try:
        where = Path(path).resolve()
        if chapter is not None:
            where = Path(host.call({"type": "ChapterPath", "value": {"path": str(where), "chapter": chapter}})["value"])
        opened = host.call({"type": "Open", "value": {"path": str(where), "author": author or default_author()}})
        value = opened["value"]
        session = int(value["session"])
        if value["recovery"]:
            host.call({"type": "Recover", "value": {"session": session, "take": recover}})
        # What the person named: a folder, a ``.dkw``/``.dks`` file (its files are in a
        # working folder somewhere else), or the main file inside a folder.
        inside = Path(value["folder"])
        named = where if where.is_dir() or not _same_place(inside, where.parent) else where.parent
        if value["kind"] == "Document":
            return Document(host, session, named, folder=inside)
        if value["kind"] == "Presentation":
            return Presentation(host, session, named, folder=inside)
        host.call({"type": "Close", "value": {"session": session}})
        raise Refused("Could not open the Typst project: scripts work only on decker documents and presentations.")
    except BaseException:
        shared.release()
        raise


def _same_place(one: Path, other: Path) -> bool:
    """Whether two paths are the same folder (the system's way of comparing them)."""
    try:
        return one.resolve() == other.resolve()
    except OSError:
        return one == other


def create(path: str | os.PathLike[str], title: str = "", author: str | None = None) -> Document:
    """Makes a new document and opens it: a ``.dkw`` file when ``path`` ends so, otherwise a
    folder (made if it is not there).

    Raises :class:`Refused` when the file or the folder already holds a document.
    """
    host = shared.acquire()
    try:
        host.call({"type": "Create", "value": {"path": str(Path(path).resolve()), "title": title}})
    finally:
        shared.release()
    document = open(path, author)
    assert isinstance(document, Document)
    return document


def create_presentation(
    path: str | os.PathLike[str],
    title: str = "",
    theme: str = "Plain",
    author: str | None = None,
    layouts: str | os.PathLike[str] | None = None,
) -> Presentation:
    """Makes a new presentation and opens it: a ``.dks`` file when ``path`` ends so, otherwise a
    folder (made if it is not there). ``theme`` is the name of its theme. With
    ``layouts``, a file of layouts (``.dkl``) or another presentation, it has theirs instead."""
    host = shared.acquire()
    try:
        value = {"path": str(Path(path).resolve()), "title": title}
        if layouts is None:
            host.call({"type": "CreatePresentation", "value": {**value, "theme": theme}})
        else:
            host.call({"type": "CreateWithLayouts", "value": {**value, "layouts": str(Path(layouts).resolve())}})
    finally:
        shared.release()
    presentation = open(path, author)
    assert isinstance(presentation, Presentation)
    return presentation


def import_file(source: str | os.PathLike[str], folder: str | os.PathLike[str]) -> list[Diagnostic]:
    """Reads a LaTeX, Markdown, Typst or Word file as a decker document (a PowerPoint
    file as a presentation) in a new ``.dkw`` file (``.dks``), or a new folder when the
    place has no such ending. Gives what was not understood, and what was done instead;
    open the result with :func:`open`."""
    host = shared.acquire()
    try:
        reply = host.call({"type": "Import", "value": {"source": str(Path(source).resolve()), "path": str(Path(folder).resolve())}})
    finally:
        shared.release()
    return [Diagnostic.of(one) for one in reply["value"]]


def current() -> Document | Presentation:
    """The document or presentation a macro was started on: the one open in the window of
    decker Write or decker Stage, with what is selected in it (``.selection``).

    What the macro changes shows in the window as it goes, is one step of Undo, and is taken
    back if the macro raises an error or is stopped. Outside a macro it raises
    ``RuntimeError`` (use :func:`open`, or run the script with ``python -m decker run``).
    """
    from ._attach import attach

    return attach()


def __getattr__(name: str) -> Any:
    """``decker.plot`` is imported when it is first used, so that matplotlib is needed
    only by those who draw."""
    if name == "plot":
        import importlib

        return importlib.import_module(".plot", __name__)
    raise AttributeError(f"module 'decker' has no attribute {name!r}")

