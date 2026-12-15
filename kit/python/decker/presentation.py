"""A presentation opened through the program.

This is a first step: a presentation can be opened, typeset, exported (PDF, PowerPoint),
shown as pictures and saved. Editing slides from a script comes next (see
``docs/dev/python.md``).
"""

from __future__ import annotations

import base64
import os
from pathlib import Path
from types import TracebackType
from typing import Any

from ._transport import Host, shared
from .document import Diagnostic
from .errors import Refused

_PDFS = {"talk": "Talk", "handout": "Handout", "everything": "Everything"}


class Presentation:
    """An open presentation: slides, typeset and ready to export.

    Make one with :func:`decker.open` or :func:`decker.create_presentation`; use it in a
    ``with`` block, which closes it at the end (without saving: call :meth:`save`).
    """

    def __init__(self, host: Host, session: int, path: Path) -> None:
        self._host = host
        self._session = session
        self.path = path
        """The folder of the presentation."""
        self._closed = False
        shared.listen(session, self._heard)
        self._refused: list[str] = []

    def close(self) -> None:
        """Closes the presentation; unsaved changes stay as a recovery copy."""
        if self._closed:
            return
        self._closed = True
        shared.forget(self._session)
        try:
            self._host.call({"type": "Close", "value": {"session": self._session}})
        finally:
            shared.release()

    def __enter__(self) -> Presentation:
        return self

    def __exit__(self, kind: type[BaseException] | None, error: BaseException | None, trace: TracebackType | None) -> None:
        self.close()

    @property
    def slide_ids(self) -> list[int]:
        """The identities of the slides, in order."""
        return [slide["id"] for slide in self._call("SlidesModel")["value"]["slides"]]

    @property
    def slide_count(self) -> int:
        """How many slides there are."""
        return len(self.slide_ids)

    @property
    def model(self) -> dict[str, Any]:
        """The presentation as the program has it, whole (a read-only dict)."""
        return dict(self._call("SlidesModel")["value"])

    def settle(self) -> dict[str, Any]:
        """Waits until the slides are typeset; says how it came out (``revision``,
        ``page_count``, ``diagnostics``)."""
        return dict(self._call("Settle")["value"])

    def diagnostics(self) -> list[Diagnostic]:
        """What the program has to say about the presentation."""
        return [Diagnostic.of(one) for one in self.settle()["diagnostics"]]

    def save(self) -> None:
        """Saves ``presentation.toml`` and the files beside it."""
        self._call("Save")
        self.settle()
        if self._refused:
            why, self._refused = self._refused[0], []
            raise Refused(why)

    def export_pdf(self, path: str | os.PathLike[str], of: str = "handout") -> None:
        """Writes a PDF: ``of="handout"`` (one page a slide), ``"talk"`` (one page a
        click) or ``"everything"``."""
        if of not in _PDFS:
            raise ValueError(f"of is one of {', '.join(_PDFS)}")
        self._call("SlidesExportPdf", path=str(Path(path).resolve()), of=_PDFS[of])

    def export_pptx(self, path: str | os.PathLike[str]) -> list[Diagnostic]:
        """Writes the presentation as PowerPoint. Gives what could not be written as it
        is."""
        reply = self._call("Export", format="PowerPoint", path=str(Path(path).resolve()))
        return [Diagnostic.of(one) for one in reply["value"]]

    def slide_png(self, slide: int = 0, click: int = 0, dpi: float = 144.0, path: str | os.PathLike[str] | None = None) -> bytes:
        """A picture of a slide at a click, as PNG bytes. ``slide`` is a rank from 0."""
        ids = self.slide_ids
        if not 0 <= slide < len(ids):
            raise IndexError(f"The presentation has {len(ids)} slides: {slide} is not one of them.")
        reply = self._call("SlidesPng", slide=ids[slide], click=click, pixels=dpi / 72.0)
        data = base64.b64decode(reply["value"])
        if path is not None:
            Path(path).write_bytes(data)
        return data

    def _call(self, kind: str, **fields: Any) -> dict[str, Any]:
        return self._host.call({"type": kind, "value": {"session": self._session, **fields}})

    def _heard(self, event: dict[str, Any]) -> None:
        if event["type"] == "Refused":
            self._refused.append(str(event["value"]))

    def __repr__(self) -> str:
        return f"<Presentation {self.path} session {self._session}>"
