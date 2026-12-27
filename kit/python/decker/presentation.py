"""A presentation opened through the program, or the one open in decker Stage (in a macro).

A script reads the slides, changes them as the mouse does in decker Stage (every change is a
command: checked, undoable, typeset), typesets, exports and saves.

Changes are **queued** and sent together, in one round trip, before the next thing that
reads, saves or exports, or at the end of a ``with pres.step(...)`` block. If the program
refuses one, :class:`~decker.errors.Refused` is raised there, with its sentence.
"""

from __future__ import annotations

import base64
import contextlib
import copy
import os
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from types import TracebackType
from typing import Any

from ._pdf import choices, title_block
from ._step import Step
from ._text import plain
from ._transport import Link, shared
from .pictures import Picture
from .records import Diagnostic
from .errors import DeckerError, Refused
from .slides import Element, ElementGone, Slide

_FORMATTING = {"ours": "Ours", "theirs": "Theirs"}
_PDFS = {"talk": "Talk", "handout": "Handout", "everything": "Everything", "notes": "Notes"}

#: What the program calls each format of ``Presentation.export``.
_FORMATS = {"powerpoint": "PowerPoint", "png": "Png", "svg": "Svg", "typst": "TypstProject"}


@dataclass(frozen=True)
class Selection:
    """What is selected in the presentation (in a macro, what the person selected)."""

    slides: list[Slide]
    """The slides selected in the sorter, or the slide whose elements are selected."""
    elements: list[Element]
    """The elements selected on the slide."""


class Presentation:
    """An open presentation: slides, typeset and ready to export.

    Make one with :func:`decker.open` or :func:`decker.create_presentation`; use it in a
    ``with`` block, which closes it at the end (without saving: call :meth:`save`). In a
    macro, :func:`decker.current` gives the one open in decker Stage.
    """

    def __init__(self, host: Link, session: int, path: Path, attached: bool = False, folder: Path | None = None) -> None:
        self.not_brought: dict[str, list[str]] = {}
        """What the last :meth:`insert_from` or :meth:`apply_layouts` could not bring: files
        not found (``missing``), ``notations`` and ``definitions`` that mean something else here."""
        self._host = host
        self._session = session
        self.path = path
        """The ``.dks`` file of the presentation, or its folder."""
        self.folder = folder or path
        """The folder the files of the presentation are in: ``path`` itself for a folder, and the
        working folder the file was unpacked into otherwise."""
        self._closed = False
        self._pending: list[dict[str, Any]] = []
        # A macro is inside the step the app opened for it (see ``Document``).
        self._attached = attached
        self._step_depth = 1 if attached else 0
        self._saves_seen = shared.saves
        self._cache: dict[str, Any] | None = None
        if not attached:
            shared.listen(session, self._heard)
        self._refused: list[str] = []

    def close(self) -> None:
        """Closes the presentation; unsaved changes stay as a recovery copy. In a macro the
        presentation belongs to the window: only what the macro queued is sent."""
        if self._closed:
            return
        self._closed = True
        if self._attached:
            self._flush()
            return
        with contextlib.suppress(DeckerError):
            self._flush()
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
        self._look()
        return self._slide_ids()

    @property
    def slide_count(self) -> int:
        """How many slides there are."""
        return len(self.slide_ids)

    @property
    def slides(self) -> list[Slide]:
        """The slides, in order."""
        return [Slide(self, slide_id) for slide_id in self.slide_ids]

    def slide(self, key: int | str) -> Slide:
        """A slide by its identity (a number) or by its name (the one the person gave it, or
        its title). Raises ``KeyError`` when there is none."""
        if isinstance(key, int):
            if key not in self.slide_ids:
                raise KeyError(key)
            return Slide(self, key)
        for one in self.slides:
            if one.name == key or one.title == key:
                return one
        raise KeyError(key)

    @property
    def layouts(self) -> list[str]:
        """The names of the layouts a slide can use (themes can be used as layouts too)."""
        model = self.model
        return [layout["name"] for layout in model["layouts"]] + [theme["name"] for theme in model["themes"]]

    @property
    def title(self) -> str:
        """The title of the presentation, as plain words. Settable."""
        return plain(self.metadata["title"])

    @title.setter
    def title(self, words: str) -> None:
        self.set_metadata(title=words)

    @property
    def metadata(self) -> dict[str, Any]:
        """The title block as the program has it (a copy): see :attr:`decker.Document.metadata`."""
        return copy.deepcopy(self.model["meta"])

    def set_metadata(self, **fields: Any) -> None:
        """Changes fields of the title block: see :meth:`decker.Document.set_metadata`."""
        self._run_whole({"type": "SetMetadata", "value": title_block(self.metadata, fields)})

    def picture(self, file: str) -> Picture:
        """What is known of the picture of a file, wherever it is used: its caption, its credit
        (see :class:`Picture`). ``file`` is as the presentation names it."""
        return Picture(self, file)

    def _set_picture_info(self, change: dict[str, Any]) -> None:
        """Queues a change of what is known of a picture."""
        self._run_whole({"type": "SetPictureInfo", "value": change})

    def _run_whole(self, command: dict[str, Any]) -> None:
        """Queues a command for which nothing need be selected, so what is selected stays."""
        self._pending.append({"type": "SlidesRun", "value": {"session": self._session, "command": command}})
        self._invalidate()

    @property
    def model(self) -> dict[str, Any]:
        """The presentation as the program has it, whole (a read-only dict)."""
        self._look()
        return dict(self._model())

    @property
    def selection(self) -> Selection:
        """What is selected: in a macro, what the person selected in decker Stage. A
        presentation opened by a script has nothing selected."""
        self._look()
        found = self._call("SlidesSelection")["value"]
        kind = found["type"]
        if kind == "Slides":
            return Selection([Slide(self, one) for one in found["value"]], [])
        if kind == "Elements" and found["value"]["container"]["type"] == "Slide":
            slide = found["value"]["container"]["value"]
            return Selection([Slide(self, slide)], [Element(self, slide, one) for one in found["value"]["elements"]])
        if kind == "Text":
            # A caret in a text: the element it is in, and the slide of that element.
            element = found["value"]["to"]["element"]
            for slide_data in self._model()["slides"]:
                if any(one["id"] == element for one in slide_data["elements"]):
                    slide = slide_data["id"]
                    return Selection([Slide(self, slide)], [Element(self, slide, element)])
        return Selection([], [])

    def add_slide(self, layout: str | None = None, after: Slide | int | None = None) -> Slide:
        """Adds a slide that uses a layout (see :attr:`layouts`), with an empty box for each
        placeholder of the layout. It goes after the slide ``after``, or at the end. Gives it."""
        before = self._slide_ids()
        if isinstance(after, Slide):
            after = after.id
        selection = {"type": "Slides", "value": [after]} if after is not None else {"type": "Nothing"}
        self._act(selection, {"type": "AddSlide", "value": {"layout": layout}})
        return self._new_slide(before)

    def insert_from(
        self,
        source: str | os.PathLike[str],
        slides: Sequence[int] | None = None,
        formatting: str = "ours",
        after: Slide | int | None = None,
    ) -> list[Slide]:
        """Inserts slides of another presentation (a ``.dks`` file, a folder, a ``.pptx`` file)
        after the slide ``after``, or at the end, and gives them. ``slides`` are ranks from 0;
        all of them when left out. Their pictures, notations, entries and definitions come along.

        ``formatting="ours"`` gives them the layouts of this presentation that have the same names,
        ``"theirs"`` brings their layouts and themes. What did not come along is in
        :attr:`not_brought`."""
        if formatting not in _FORMATTING:
            raise ValueError(f"formatting must be one of: {', '.join(_FORMATTING)}")
        path = str(Path(source).resolve())
        if slides is None:
            overview = self._host.call({"type": "SlidesOverview", "value": {"path": path}})["value"]
            slides = range(len(overview["slides"]))
        before = set(self._slide_ids())
        if isinstance(after, Slide):
            after = after.id
        self._call("SlidesSelect", selection={"type": "Slides", "value": [after]} if after is not None else {"type": "Nothing"})
        reply = self._call("SlidesBring", path=path, slides=list(slides), formatting=_FORMATTING[formatting])
        self._brought(reply)
        return [Slide(self, one) for one in self._slide_ids() if one not in before]

    def apply_layouts(self, source: str | os.PathLike[str]) -> None:
        """Gives the presentation the layouts and themes of a file of layouts (``.dkl``) or of
        another presentation. Those of the same names are replaced; the slides keep what they
        hold."""
        self._flush()
        self._brought(self._call("LayoutsApply", path=str(Path(source).resolve())))

    def save_layouts(self, path: str | os.PathLike[str]) -> None:
        """Writes the layouts and themes, with their pictures, as a file of layouts
        (``.dkl``), for :meth:`apply_layouts` or ``decker.create_presentation(layouts=...)``."""
        self._flush()
        self._call("LayoutsSave", path=str(Path(path).resolve()))

    def step(self, name: str = "Script") -> Step:
        """A block of changes that is one step of undo: ``with pres.step("Add slides"):``.

        If the block raises, everything it did is undone and the exception goes on. Steps
        may be nested; the outermost one counts. In a macro the whole run is one step
        already, and this only groups.
        """
        return Step(self, name)

    def undo(self) -> None:
        """Undoes the last step, as the person's Undo does."""
        self._flush()
        self._call("SlidesUndo")
        self._invalidate()

    def redo(self) -> None:
        """Does again the step undone last."""
        self._flush()
        self._call("SlidesRedo")
        self._invalidate()

    def flush(self) -> None:
        """Sends the queued changes now. Done by itself before anything that reads, saves
        or exports; call it to learn at this line whether decker accepts them."""
        self._flush()

    def settle(self) -> dict[str, Any]:
        """Waits until the slides are typeset; says how it came out (``revision``,
        ``page_count``, ``diagnostics``)."""
        self._look()
        return dict(self._call("Settle")["value"])

    def diagnostics(self) -> list[Diagnostic]:
        """What the program has to say about the presentation."""
        return [Diagnostic.of(one) for one in self.settle()["diagnostics"]]

    def save(self, overwrite: bool = False) -> None:
        """Saves ``presentation.toml`` and the files beside it, and packs a ``.dks`` file again.

        When someone else changed the file since it was opened, nothing is written and
        :class:`Refused` says so; ``overwrite=True`` replaces their version with yours."""
        self._flush()
        self._call("SaveOver" if overwrite else "Save")
        shared.saves += 1
        self.settle()
        if self._refused:
            why, self._refused = self._refused[0], []
            raise Refused(why)

    def save_copy(self, path: str | os.PathLike[str]) -> None:
        """Writes the presentation as it is now, changes that were not saved included, as another
        file (``.dks``) or folder. This one stays open, and is not saved by it."""
        self._flush()
        self._call("SaveAs", path=str(Path(path).resolve()), go_on=False)

    def export_pdf(
        self,
        path: str | os.PathLike[str],
        of: str = "handout",
        *,
        standard: str | None = None,
        pages: str | None = None,
        tagged: bool = True,
        anonymous: bool | None = None,
        hide_authors: bool | None = None,
        metadata: Mapping[str, Any] | None = None,
    ) -> None:
        """Writes a PDF: ``of="handout"`` (one page a slide), ``"talk"`` (one page a
        click), ``"everything"`` (drafts too) or ``"notes"`` (each slide with the speaker's
        notes under it).

        The other options are those of :meth:`decker.Document.export_pdf`: what is left out is as
        the presentation says, what is given is for this file only."""
        if of not in _PDFS:
            raise ValueError(f"of must be one of: {', '.join(_PDFS)}")
        self._look()
        asked = choices(self.metadata["file"], standard=standard, pages=pages, tagged=tagged, anonymous=anonymous, hide_authors=hide_authors, metadata=metadata)
        self._call("SlidesExportPdf", path=str(Path(path).resolve()), of=_PDFS[of], choices=asked)

    def check_pdf(
        self,
        *,
        standard: str | None = None,
        pages: str | None = None,
        tagged: bool = True,
        anonymous: bool | None = None,
        hide_authors: bool | None = None,
        metadata: Mapping[str, Any] | None = None,
    ) -> list[Diagnostic]:
        """What keeps the presentation from being the PDF these options ask for: see
        :meth:`decker.Document.check_pdf`."""
        self._look()
        asked = choices(self.metadata["file"], standard=standard, pages=pages, tagged=tagged, anonymous=anonymous, hide_authors=hide_authors, metadata=metadata)
        return [Diagnostic.of(one) for one in self._call("PdfCheck", choices=asked)["value"]["problems"]]

    def export_pptx(self, path: str | os.PathLike[str]) -> list[Diagnostic]:
        """Writes the presentation as PowerPoint. Gives what could not be written as it
        is."""
        return self.export(path, "powerpoint")

    def export(self, path: str | os.PathLike[str], format: str) -> list[Diagnostic]:
        """Writes the presentation in another format: ``"powerpoint"`` (a file), ``"png"`` or
        ``"svg"`` (a folder with a picture of each slide of the handout) or ``"typst"`` (a
        folder). Gives what could not be written as it is."""
        if format not in _FORMATS:
            raise ValueError(f"format must be one of: {', '.join(sorted(_FORMATS))}")
        self._look()
        reply = self._call("Export", format=_FORMATS[format], path=str(Path(path).resolve()))
        return [Diagnostic.of(one) for one in reply["value"]]

    def slide_png(self, slide: int = 0, click: int = 0, dpi: float = 144.0, path: str | os.PathLike[str] | None = None) -> bytes:
        """A picture of a slide at a click, as PNG bytes. ``slide`` is a rank from 0."""
        self._flush()
        ids = self.slide_ids
        if not 0 <= slide < len(ids):
            raise IndexError(f"The presentation has {len(ids)} slides: there is no slide {slide}.")
        reply = self._call("SlidesPng", slide=ids[slide], click=click, pixels=dpi / 72.0)
        data = base64.b64decode(reply["value"])
        if path is not None:
            Path(path).write_bytes(data)
        return data

    # --- inside ---------------------------------------------------------------------------

    def _call(self, kind: str, **fields: Any) -> dict[str, Any]:
        """Makes a call about this presentation and gives the reply."""
        return self._host.call({"type": kind, "value": {"session": self._session, **fields}})

    def _act(self, selection: dict[str, Any], command: dict[str, Any]) -> None:
        """Queues a command, with the selection it acts on made first."""
        value = {"session": self._session}
        self._pending.append({"type": "SlidesSelect", "value": {**value, "selection": selection}})
        self._pending.append({"type": "SlidesRun", "value": {**value, "command": command}})
        self._invalidate()

    def _brought(self, reply: dict[str, Any]) -> None:
        """Notes what was brought from another presentation, and what was not."""
        self.not_brought = {kind: list(names) for kind, names in reply["value"].items() if names}
        self._invalidate()

    def _invalidate(self) -> None:
        """Notes that the presentation changed: what was read is no longer good."""
        self._cache = None

    def _flush(self) -> None:
        """Sends the queued commands as one batch. A command the program refuses raises
        :class:`~decker.errors.Refused`; if the commands were not inside a step, those
        before it are undone."""
        if not self._pending:
            return
        calls, self._pending = self._pending, []
        implicit = self._step_depth == 0 and len(calls) > 2
        if implicit:
            calls = [{"type": "BeginStep", "value": {"session": self._session, "name": "Script"}}, *calls]
            calls.append({"type": "EndStep", "value": {"session": self._session, "keep": True}})
        replies = self._host.call({"type": "Batch", "value": {"calls": calls}})["value"]
        if replies and replies[-1]["type"] == "Failed":
            if implicit:
                with contextlib.suppress(DeckerError):
                    self._call("EndStep", keep=False)
            self._invalidate()
            raise Refused(replies[-1]["value"])

    def _look(self) -> None:
        """Before the presentation is read: has the program look at the files, as a document does (see
        :class:`decker.Document`)."""
        self._flush()
        if self._step_depth == 0:
            self._saves_seen = shared.saves
            self._call("LookOutside")

    def _model(self) -> dict[str, Any]:
        """The presentation as the program has it now; the files are looked at only when something was
        saved by this script."""
        if self._saves_seen != shared.saves:
            self._look()
        self._flush()
        if self._cache is None:
            self._cache = self._call("SlidesModel")["value"]
        return self._cache

    def _slide_ids(self) -> list[int]:
        """The identities of the slides, in order."""
        return [slide["id"] for slide in self._model()["slides"]]

    def _slide_data(self, slide: int) -> dict[str, Any]:
        """The program's record of a slide; raises :class:`~decker.slides.ElementGone`."""
        for found in self._model()["slides"]:
            if found["id"] == slide:
                return found  # type: ignore[no-any-return]
        raise ElementGone(f"The slide #{slide} is no longer in the presentation.")

    def _new_slide(self, before: list[int]) -> Slide:
        """The slide that was added since the slides were `before`."""
        known = set(before)
        added = [one for one in self._slide_ids() if one not in known]
        if not added:
            raise Refused("Could not add the slide.")
        return Slide(self, added[0])

    def _take_picture(self, path: Path) -> str:
        """Makes a picture file part of the presentation (copied into its folder unless it is
        there); gives the path the presentation names it by."""
        self._flush()
        return str(self._call("AddPicture", path=str(path.resolve()))["value"])

    def _put_picture(self, data: bytes, name: str) -> str:
        """Writes picture bytes into the presentation's ``figures/`` folder, replacing one of
        the same name; gives the path the presentation names it by."""
        self._flush()
        encoded = base64.b64encode(data).decode("ascii")
        return str(self._call("PutPicture", name=name, data=encoded)["value"])

    def _heard(self, event: dict[str, Any]) -> None:
        """Keeps the sentence of a refusal, which what was sent without waiting raises later, and
        forgets what was read when the files were read again."""
        if event["type"] == "Refused":
            self._refused.append(str(event["value"]))
        elif event["type"] == "Outside":
            self._invalidate()

    def __repr__(self) -> str:
        return f"<Presentation {self.path} session {self._session}>"

