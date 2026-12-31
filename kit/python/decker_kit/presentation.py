"""An open presentation, or the one open in decker Stage when you're in a macro.

A change your script makes works like one made in decker Stage: decker checks it, typesets it, and it can
be undone.

Changes are **queued** and sent together before the next thing that reads, saves or exports, or at the end
of a ``with pres.step(...)`` block. If decker refuses one, that's where
:class:`~decker_kit.errors.Refused` is raised, with the reason.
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
from .records import Diagnostic, Measures
from .errors import DeckerError, Refused
from .sharing import Versioned
from .slides import Element, ElementGone, Slide, SlideMatch

_FORMATTING = {"ours": "Ours", "theirs": "Theirs"}

#: What the program calls each format of ``Presentation.export``.
_FORMATS = {"powerpoint": "PowerPoint", "png": "Png", "svg": "Svg", "typst": "TypstProject"}


@dataclass(frozen=True)
class Selection:
    """What the person has selected in the presentation, in a macro."""

    slides: list[Slide]
    """The slides selected in the sorter, or the slide whose elements are selected."""
    elements: list[Element]
    """The elements selected on the slide."""


class Presentation(Versioned):
    """An open presentation.

    You get one from :func:`decker_kit.open` or :func:`decker_kit.create_presentation`. Use it in a ``with`` block,
    which closes it at the end. Closing doesn't save, so call :meth:`save` first. In a macro,
    :func:`decker_kit.current` gives you the presentation open in decker Stage.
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
        # How many times the script opened it (see ``decker.open``).
        self._opened = 1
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
        """Closes the presentation. Unsaved changes stay as a recovery copy. In a macro, this only sends the queued
        changes, because the presentation belongs to the window."""
        self._opened -= 1
        if self._closed or self._opened > 0:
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
        """The slides' ids, in order."""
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
        """The slide with this id (a number) or name. If you haven't named a slide, its title counts as its name.
        Raises ``KeyError`` if there isn't one."""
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
        """The layout names a slide can use. Themes work as layouts too."""
        model = self.model
        return [layout["name"] for layout in model["layouts"]] + [theme["name"] for theme in model["themes"]]

    @property
    def title(self) -> str:
        """The presentation title, as plain text. You can set it."""
        return plain(self.metadata["title"])

    @title.setter
    def title(self, words: str) -> None:
        self.set_metadata(title=words)

    @property
    def metadata(self) -> dict[str, Any]:
        """A copy of the title block: see :attr:`decker.Document.metadata`."""
        return copy.deepcopy(self.model["meta"])

    def set_metadata(self, **fields: Any) -> None:
        """Changes fields in the title block: see :meth:`decker_kit.Document.set_metadata`."""
        self._run_whole({"type": "SetMetadata", "value": title_block(self.metadata, fields)})

    def picture(self, file: str) -> Picture:
        """The caption and credit stored with a picture, wherever you use it (see :class:`Picture`). ``file`` is
        the path the presentation uses."""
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
        """The whole presentation as a dict (read only)."""
        self._look()
        return dict(self._model())

    @property
    def selection(self) -> Selection:
        """In a macro, what the person has selected in decker Stage. If your script opened the presentation itself,
        nothing is selected."""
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
        """Adds a slide with this layout (see :attr:`layouts`) and an empty box for each placeholder. It goes after
        the slide ``after``, or at the end. Returns the new slide."""
        before = self._slide_ids()
        if isinstance(after, Slide):
            after = after.id
        selection = {"type": "Slides", "value": [after]} if after is not None else {"type": "Nothing"}
        self._act(selection, {"type": "AddSlide", "value": {"layout": layout}})
        return self._new_slide(before)

    def move_section(self, name: str, before: str | None = None) -> None:
        """Moves a section, with all its slides, in front of the section ``before``, or to the end."""
        slides = self._model()["slides"]
        starts = {one["attrs"]["section"]: rank for rank, one in enumerate(slides) if one["attrs"]["section"] is not None}
        for wanted in (name, before):
            if wanted is not None and wanted not in starts:
                raise KeyError(f"There is no section {wanted!r}. The sections are: {', '.join(starts) or 'none'}.")
        first = starts[name]
        end = min((rank for rank in starts.values() if rank > first), default=len(slides))
        to = len(slides) if before is None else starts[before]
        if first <= to <= end:
            return
        # The rank once the section is taken out of its place.
        to -= end - first if to > first else 0
        self._act({"type": "Slides", "value": [one["id"] for one in slides[first:end]]}, {"type": "MoveSlides", "value": {"to": to}})

    def find(self, words: str, case: bool = False, whole_words: bool = False) -> list[SlideMatch]:
        """Every place where a text is, on the slides and in the speaker notes. By default, capitals don't matter."""
        self._look()
        query = {"words": words, "match_case": case, "whole_words": whole_words}
        return [SlideMatch(self, span) for span in self._call("Find", query=query)["value"]]

    def replace_all(self, words: str, with_: str, case: bool = False, whole_words: bool = False) -> None:
        """Replaces every occurrence of a text, on the slides and in the speaker notes, in one step."""
        query = {"words": words, "match_case": case, "whole_words": whole_words}
        self._run_whole({"type": "ReplaceAll", "value": {"query": query, "with": with_}})

    def add_entries(self, text: str) -> list[str]:
        """Adds bibliography entries in BibTeX, CSL-JSON or RIS to the presentation's ``.bib`` file, so that you can
        cite them. Returns the keys of the ones it added; entries that are already there are left alone."""
        self._flush()
        reply = self._call("ChangeBibEntries", file=None, change={"type": "Import", "value": {"text": text}})
        self._invalidate()
        return list((reply["value"]["import"] or {}).get("added", []))

    def notations(self) -> list[dict[str, Any]]:
        """The presentation's notations and acronyms, each as a dict (read only)."""
        self._look()
        return [dict(row["entry"]) for row in self._call("Notations")["value"]["rows"]]

    def import_notations(self, latex: str, replace: bool = False) -> dict[str, str]:
        """Adds the ``\\newcommand`` and ``\\newacronym`` lines in a LaTeX preamble to the presentation's notations, as
        one step of undo. ``latex`` is the preamble's text.

        Returns the names it left out, each with the reason: decker can't turn it into a notation, or the
        presentation already uses that name for something else. Pass ``replace=True`` to replace those."""
        self._flush()
        items, left = [], {}
        for review in self._call("ReadPreamble", text=latex)["value"]:
            conflict = review["status"] == "Conflict"
            if review["entry"] is not None and (review["status"] == "New" or (conflict and replace)):
                items.append({"entry": review["entry"], "replace": conflict})
            elif review["status"] != "Same":
                left[review["name"]] = review["reason"]
        if items:
            self._call("ChangeNotations", change={"type": "Import", "value": {"items": items}})
            self._invalidate()
        return left

    def measures(self) -> Measures:
        """The slide size, and the width, the fonts and the text size of the layouts' main text box, in points.
        :func:`decker_kit.plot.figure` uses it."""
        self._look()
        return Measures(**self._call("Measures")["value"])

    def insert_from(
        self,
        source: str | os.PathLike[str],
        slides: Sequence[int] | None = None,
        formatting: str = "ours",
        after: Slide | int | None = None,
    ) -> list[Slide]:
        """Inserts slides from another presentation (a ``.dks`` file, a folder or a ``.pptx`` file) after the slide
        ``after``, or at the end. Returns the new slides. ``slides`` lists the ones you want, counting from 0;
        leave it out for all of them. Their pictures, notations, entries and definitions come too.

        ``formatting="ours"`` gives the slides this presentation's layouts, matched by name. ``"theirs"`` brings
        their own layouts and themes along. Anything that couldn't come is in :attr:`not_brought`."""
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
        """Applies the layouts and themes from a ``.dkl`` file or another presentation, replacing any with the same
        names. The slides keep their content."""
        self._flush()
        self._brought(self._call("LayoutsApply", path=str(Path(source).resolve())))

    def save_layouts(self, path: str | os.PathLike[str]) -> None:
        """Saves the layouts and themes, with their pictures, as a ``.dkl`` file. You can use it with
        :meth:`apply_layouts` or ``decker.create_presentation(layouts=...)``."""
        self._flush()
        self._call("LayoutsSave", path=str(Path(path).resolve()))

    def step(self, name: str = "Script") -> Step:
        """Groups changes into one step of undo: ``with pres.step("Add slides"):``.

        If anything in the block raises, decker undoes all of it and the exception goes on. You can nest steps;
        only the outermost one counts. A macro's whole run is one step already.
        """
        return Step(self, name)

    def undo(self) -> None:
        """Undoes the last step, like Undo in the app."""
        self._flush()
        self._call("SlidesUndo")
        self._invalidate()

    def redo(self) -> None:
        """Redoes the last step you undid."""
        self._flush()
        self._call("SlidesRedo")
        self._invalidate()

    def flush(self) -> None:
        """Sends the queued changes now. decker does this by itself before it reads, saves or exports. Call it
        yourself to find out right here whether decker accepts them."""
        self._flush()

    def settle(self) -> dict[str, Any]:
        """Waits until the slides are typeset and up to date. Returns a dict with ``revision``, ``page_count`` and
        ``diagnostics``."""
        self._look()
        return dict(self._call("Settle")["value"])

    def diagnostics(self) -> list[Diagnostic]:
        """The problems decker finds in the presentation."""
        return [Diagnostic.of(one) for one in self.settle()["diagnostics"]]

    def save(self, overwrite: bool = False) -> None:
        """Saves the presentation.

        If someone else has changed the file since you opened it, this writes nothing and raises
        :class:`Refused`. Pass ``overwrite=True`` to replace their version with yours."""
        self._flush()
        self._call("SaveOver" if overwrite else "Save")
        shared.saves += 1
        self.settle()
        if self._refused:
            why, self._refused = self._refused[0], []
            raise Refused(why)

    def save_copy(self, path: str | os.PathLike[str]) -> None:
        """Saves a copy to another ``.dks`` file or folder, including unsaved changes. The presentation you have open
        stays open, and isn't saved."""
        self._flush()
        self._call("SaveAs", path=str(Path(path).resolve()), go_on=False)

    def export_pdf(
        self,
        path: str | os.PathLike[str],
        *,
        edition: str | None = None,
        per_click: bool = False,
        with_notes: bool = False,
        per_page: int | None = None,
        lines: bool = False,
        standard: str | None = None,
        pages: str | None = None,
        tagged: bool = True,
        anonymous: bool | None = None,
        hide_authors: bool | None = None,
        metadata: Mapping[str, Any] | None = None,
    ) -> None:
        """Exports a PDF of the slides, one page each.

        Ask for other pages with one of these: ``per_click=True`` gives a page per click, to present from,
        ``with_notes=True`` puts your speaker notes under each slide, and ``per_page`` puts 2, 4 or 6 slides on each A4
        page. With ``lines=True`` as well, there are lines for taking notes next to each slide.

        ``edition`` says which slides, by the id of an edition: ``"talk"``, ``"handout"`` or one of your own. ``"all"``
        leaves no slide out, drafts included. If you don't say, you get the talk with ``per_click`` or ``with_notes``,
        and the handout otherwise.

        The other options work as in :meth:`decker_kit.Document.export_pdf`. They're for this file only; for anything
        you leave out, decker uses what the presentation says."""
        if [per_click, with_notes, per_page is not None].count(True) > 1:
            raise ValueError("choose one of per_click, with_notes and per_page")
        if per_page not in (None, 2, 4, 6):
            raise ValueError("per_page is 2, 4 or 6")
        if lines and per_page is None:
            raise ValueError("lines needs per_page")
        slides: Any = "Clicks" if per_click else "Notes" if with_notes else "Slides"
        if per_page is not None:
            slides = {"Sheets": {"per_page": per_page, "lines": lines}}
        self._look()
        asked = choices(self.metadata["file"], standard=standard, pages=pages, tagged=tagged, anonymous=anonymous, hide_authors=hide_authors, edition=edition, metadata=metadata)
        self._call("SlidesExportPdf", path=str(Path(path).resolve()), pages=slides, choices=asked)

    def check_pdf(
        self,
        *,
        edition: str | None = None,
        standard: str | None = None,
        pages: str | None = None,
        tagged: bool = True,
        anonymous: bool | None = None,
        hide_authors: bool | None = None,
        metadata: Mapping[str, Any] | None = None,
    ) -> list[Diagnostic]:
        """Lists what stops the presentation from being the PDF you ask for: see
        :meth:`decker_kit.Document.check_pdf`. It looks at the slides of the handout, or of ``edition``."""
        self._look()
        asked = choices(self.metadata["file"], standard=standard, pages=pages, tagged=tagged, anonymous=anonymous, hide_authors=hide_authors, edition=edition, metadata=metadata)
        return [Diagnostic.of(one) for one in self._call("PdfCheck", choices=asked)["value"]["problems"]]

    def export_pptx(self, path: str | os.PathLike[str], *, edition: str | None = None) -> list[Diagnostic]:
        """Exports the talk to PowerPoint, as :meth:`export` does. With ``edition="all"``, the slides that aren't
        in the talk are there too, as hidden slides that anyone can show."""
        return self.export(path, "powerpoint", edition=edition)

    def export(self, path: str | os.PathLike[str], format: str, *, edition: str | None = None) -> list[Diagnostic]:
        """Exports to another format: ``"powerpoint"`` (a file), ``"png"`` or ``"svg"`` (a folder with one picture for
        each slide in the handout) or ``"typst"`` (a folder). ``edition`` is the id of an
        edition: only its slides are exported (``"all"`` leaves none out). Returns what decker couldn't carry over exactly."""
        if format not in _FORMATS:
            raise ValueError(f"format must be one of: {', '.join(sorted(_FORMATS))}")
        self._look()
        reply = self._call("Export", format=_FORMATS[format], path=str(Path(path).resolve()), edition=edition)
        return [Diagnostic.of(one) for one in reply["value"]]

    def slide_png(self, slide: int = 0, click: int = 0, dpi: float = 144.0, path: str | os.PathLike[str] | None = None) -> bytes:
        """A picture of a slide after a given click, as PNG bytes. ``slide`` is its position, counting from 0."""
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
        :class:`~decker_kit.errors.Refused`; if the commands were not inside a step, those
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
        :class:`decker_kit.Document`)."""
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
        """The program's record of a slide; raises :class:`~decker_kit.slides.ElementGone`."""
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

    def _picture_file(self, picture: Any, name: str | None) -> str:
        """Makes a file, bytes or a matplotlib figure part of the presentation; gives the path it names it by."""
        if hasattr(picture, "savefig"):
            from .plot import svg_of

            name = name or "figure.svg"
            return self._put_picture(svg_of(picture), name if name.endswith(".svg") else name + ".svg")
        if isinstance(picture, (bytes, bytearray)):
            if not name or "." not in name:
                raise ValueError("Give the picture a file name with an extension, such as 'decay.svg'.")
            return self._put_picture(bytes(picture), name)
        return self._take_picture(Path(picture))

    def _fields(self, what: str, one: int) -> dict[str, Any]:
        """The fields of a slide or an element, by the names of ``presentation.toml``."""
        if self._saves_seen != shared.saves:
            self._look()
        self._flush()
        return dict(self._call("SlideFields", of={"type": what, "value": one})["value"])

    def _change(self, what: str, one: int, fields: dict[str, Any]) -> None:
        """Queues a change of these fields."""
        value = {"session": self._session, "of": {"type": what, "value": one}, "set": fields}
        self._pending.append({"type": "ChangeSlideFields", "value": value})
        self._invalidate()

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

