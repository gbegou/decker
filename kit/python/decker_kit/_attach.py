"""Where a macro finds the document or presentation it was started on.

When decker Write or decker Stage runs a macro, it starts Python with four things in the
environment: the address of a listener it opened for this run (``DECKER_ADDRESS``), a token
that is good for one connection (``DECKER_TOKEN``), the number of the session
(``DECKER_SESSION``) and what the session holds (``DECKER_KIND``, ``document`` or
``presentation``). :func:`attach` connects, and gives the same :class:`~decker_kit.Document` or
:class:`~decker_kit.Presentation` a script gets from ``decker.open``, but on the one in the window.

Outside the app a script can still use ``decker.current()`` when it is started by
``python -m decker_kit run macro.py folder``: that opens the folder and offers it here (:func:`provide`).
"""

from __future__ import annotations

import os
from pathlib import Path

from ._transport import MacroLink, greet
from .document import Document
from .presentation import Presentation

#: What the macro runs on, once it is known.
_current: Document | Presentation | None = None


def attach() -> Document | Presentation:
    """The document or presentation the macro was started on (the same object each time).

    Raises ``RuntimeError`` with what to do when the script was not started by the app.
    """
    global _current
    if _current is not None:
        return _current
    address, token = os.environ.get("DECKER_ADDRESS"), os.environ.get("DECKER_TOKEN")
    session, kind = os.environ.get("DECKER_SESSION"), os.environ.get("DECKER_KIND")
    if not (address and token and session and kind):
        raise RuntimeError(
            "decker.current() is for macros run from decker Write or decker Stage (Macros menu). "
            "To run a script on a folder from a terminal, use `python -m decker_kit run script.py folder`, "
            "or open the folder in the script with decker.open(folder)."
        )
    link = MacroLink(address, token)
    try:
        greet(link)
    except BaseException:
        link.close()
        raise
    folder = Path(os.environ.get("DECKER_FOLDER") or ".")
    # What the person calls the document: its file, or its folder.
    named = Path(os.environ.get("DECKER_FILE") or folder)
    if kind == "presentation":
        _current = Presentation(link, int(session), named, attached=True, folder=folder)
    else:
        _current = Document(link, int(session), named, attached=True, folder=folder)
    return _current


def provide(thing: Document | Presentation) -> None:
    """Makes ``thing`` what :func:`attach` gives: ``python -m decker_kit run`` opens a folder and
    plays the part of the window."""
    global _current
    _current = thing


def flush() -> None:
    """Sends what the macro queued and never asked to read: the end of a macro does it, so
    that a script that only changes things has changed them."""
    if _current is None:
        return
    _current.flush()


def leave() -> None:
    """Lets go of the line to the app, when there is one."""
    global _current
    thing, _current = _current, None
    if thing is not None and getattr(thing, "_attached", False):
        thing._host.close()
