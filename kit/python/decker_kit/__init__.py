"""decker from Python: open, read and change decker documents.

>>> import decker_kit as decker
>>> with decker.open("report") as doc:                 # doctest: +SKIP
...     doc.append_markdown("# Results\\n\\nIt works.")
...     doc.save()
...     doc.export_pdf("report.pdf")

You need the ``decker`` program installed, because it does the work: your changes are checked,
typeset and undone exactly as if you'd made them in decker Write. To tell the package where the
program is, set ``DECKER_BIN`` (see :func:`decker_kit._transport.find_program`).

The package is called ``decker_kit`` because another project on PyPI already has the name ``decker``.
"""

from __future__ import annotations

import os
import subprocess
from pathlib import Path
from typing import Any

from . import errors, fields
from ._ask import ask
from ._transport import find_program, shared
from ._version import __version__
from ._words import say
from .blocks import (
    AnswerSpace,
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
from .sharing import Choice, Received, Version, join
from .slides import Element, ElementGone, Rect, Slide, SlideMatch

__all__ = [
    "open", "create", "create_presentation", "import_file", "questions", "join", "current", "ask", "say", "show",
    "Document", "Presentation", "Slide", "Element", "Rect", "ElementGone", "SlideMatch", "PresentationSelection", "Picture", "Block", "Paragraph", "Heading", "ListItem", "Quote", "Theorem", "PageBreak", "AnswerSpace",
    "Equation", "Code", "Figure", "Table", "Cell", "TableColumn",
    "Match", "Reference", "Chapter", "Citation", "Entry", "Selection", "Measures", "Diagnostic", "Version", "Received", "Choice",
    "DeckerError", "Refused", "Abort", "VersionMismatch", "ProgramNotFound", "ConnectionLost", "StaleMatch",
    "BlockGone", "errors", "fields", "plot", "__version__",
]


def open(  # noqa: A001
    path: str | os.PathLike[str], author: str | None = None, recover: bool = False, *, chapter: str | None = None
) -> Document | Presentation:
    """Opens a document or a presentation.

    ``path`` can be a ``.dkw`` or ``.dks`` file, a folder, or the ``document.md`` or
    ``presentation.toml`` inside it. If the document is already open in an app, decker raises
    :class:`Refused` instead of opening it twice. If your own script has the file open already, you get the
    same object again, and it closes when you've closed it as many times as you opened it.

    ``author`` signs your tracked changes and comments. By default it's ``DECKER_AUTHOR``, or your
    login name.

    If an earlier run ended without saving, there may be a recovery copy. decker drops it, unless you
    pass ``recover=True`` to carry on from it.

    ``chapter`` opens a single chapter, which is faster in a thesis. Name it by its file
    (``"chapters/tank.md"``), by the file name alone (``"tank"``) or by its heading's label. Giving the
    chapter file as ``path`` does the same. The chapter keeps the numbers it has in the thesis, and
    ``save()`` only writes that chapter's file.

    Raises :class:`ProgramNotFound` if it can't find the ``decker`` program, and :class:`Refused` if
    there is nothing at ``path`` that decker can open.
    """
    host = shared.acquire()
    try:
        where = Path(path).resolve()
        if chapter is not None:
            where = Path(host.call({"type": "ChapterPath", "value": {"path": str(where), "chapter": chapter}})["value"])
        name = where.parent if where.name in ("document.md", "presentation.toml") else where
        if there := shared.files.get(name):
            shared.release()
            there._opened += 1
            return there
        opened = host.call({"type": "Open", "value": {"path": str(where), "author": author or default_author()}})
        value = opened["value"]
        session = int(value["session"])
        if value["recovery"]:
            host.call({"type": "Recover", "value": {"session": session, "take": recover}})
        # What the person named: a folder, a ``.dkw``/``.dks`` file (its files are in a
        # working folder somewhere else), or the main file inside a folder.
        inside = Path(value["folder"])
        named = where if where.is_dir() or not _same_place(inside, where.parent) else where.parent
        kinds: dict[str, Any] = {"Document": Document, "Presentation": Presentation}
        if value["kind"] in kinds:
            made: Document | Presentation = kinds[value["kind"]](host, session, named, folder=inside)
            shared.files[name] = made
            return made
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


def create(
    path: str | os.PathLike[str], title: str = "", author: str | None = None, *, language: str = "en-US", exam: bool = False,
    template: str | None = None,
) -> Document:
    """Makes a new document and opens it. If ``path`` ends in ``.dkw`` you get a file, otherwise a
    folder, which is created if needed. ``language`` is the language it's written in, such as ``"fr"``.
    With ``exam=True``, it has the editions of an exam (questions, answer booklet, paper with answer spaces, answer key) and no
    question yet. ``template`` starts from a template of an extension, such as ``"exams/exam"``.

    Raises :class:`Refused` if there is already a document there.
    """
    host = shared.acquire()
    try:
        asked = {"path": str(Path(path).resolve()), "title": title, "locale": language, "exam": exam, "template": template}
        host.call({"type": "Create", "value": asked})
    finally:
        shared.release()
    document = open(path, author)
    assert isinstance(document, Document)
    if exam:
        # A person starts from a question to change; a script brings its own. What the question holds goes with it.
        document.blocks[0].remove()
        for name in ("speed", "depth"):
            document.remove_value(name)
    return document


def create_presentation(
    path: str | os.PathLike[str],
    title: str = "",
    theme: str = "Plain",
    author: str | None = None,
    layouts: str | os.PathLike[str] | None = None,
    *,
    language: str | None = None,
) -> Presentation:
    """Makes a new presentation and opens it. If ``path`` ends in ``.dks`` you get a file, otherwise a
    folder, which is created if needed. ``theme`` is a theme name. To start from existing layouts
    instead, give ``layouts`` a ``.dkl`` file or another presentation. ``language`` is the language the slides
    are written in, such as ``"fr"``: American English if you don't say, or the language of the
    presentation or the ``.dkl`` file you give as ``layouts``."""
    host = shared.acquire()
    try:
        value = {"path": str(Path(path).resolve()), "title": title, "locale": language or ""}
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
    """Imports a LaTeX, Markdown, Typst or Word file as a decker document, or a PowerPoint file as a
    presentation. If the target ends in ``.dkw`` or ``.dks`` you get a file, otherwise a new folder.
    Returns what decker couldn't import and what it did instead. To work on the result, open it with
    :func:`open`."""
    host = shared.acquire()
    try:
        reply = host.call({"type": "Import", "value": {"source": str(Path(source).resolve()), "path": str(Path(folder).resolve())}})
    finally:
        shared.release()
    return [Diagnostic.of(one) for one in reply["value"]]


def questions(bank: str | os.PathLike[str]) -> list[dict[str, Any]]:
    """The exercises and numbered questions of a document, to pick some for an exam with
    :meth:`Document.insert_questions`. Each is a dict with ``rank``, ``text`` (its first words), ``section`` (the
    heading it's under), ``points``, ``tags``, ``values`` (the named values it uses) and ``has_solution``."""
    host = shared.acquire()
    try:
        reply = host.call({"type": "Questions", "value": {"path": str(Path(bank).resolve())}})
    finally:
        shared.release()
    return [dict(one) for one in reply["value"]["questions"]]


def show(path: str | os.PathLike[str]) -> None:
    """Opens a document or a presentation in decker Write or decker Stage, in a window of its own: one your macro has
    just made, for instance. Save it and close it first."""
    window: dict[str, Any] = {"creationflags": 0x00000008} if os.name == "nt" else {"start_new_session": True}
    silent = subprocess.DEVNULL
    subprocess.Popen([find_program(), str(Path(path).resolve())], stdin=silent, stdout=silent, stderr=silent, **window)


def current() -> Document | Presentation:
    """The document or presentation your macro runs on: the one open in decker Write or decker Stage.
    What the person has selected is in ``.selection``.

    Your changes show in the window as the macro makes them. They count as one step of undo, and
    decker reverses them if the macro fails or is stopped. Outside a macro, this raises
    ``RuntimeError``: use :func:`open`, or run the script with ``python -m decker_kit run``.
    """
    from ._attach import attach

    return attach()


def __getattr__(name: str) -> Any:
    """``decker.plot`` is imported when it is first used, so that matplotlib is needed
    only by those who draw."""
    if name == "plot":
        import importlib

        return importlib.import_module(".plot", __name__)
    raise AttributeError(f"module 'decker_kit' has no attribute {name!r}")

