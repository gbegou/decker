"""A document opened through the program: read it, change it, typeset it, save it.

Everything here is a client of the same messages the windows use. A change a script makes
is a command like a person's: it is checked, it can be undone, it is tracked when tracking
is on. Reading gives what the program says the document is *now*.

Changes are **queued** and sent together, in one round trip, before the next thing that
reads, saves or exports, or at the end of a ``with doc.step(...)`` block. If the program
refuses one, :class:`~decker.errors.Refused` is raised there, with its sentence.
"""

from __future__ import annotations

import base64
import contextlib
import copy
import getpass
import os
from pathlib import Path
from types import TracebackType
from typing import Any, Mapping, Sequence

from ._pdf import choices, title_block
from ._step import Step
from ._text import places, plain, runs
from ._transport import Link, shared
from .blocks import Block, Figure, Table, make_block, mentions, new_picture, table_kind
from .pictures import Picture
from .errors import BlockGone, DeckerError, Refused, StaleMatch
from .records import Chapter, Citation, Diagnostic, Measures, Reference, Selection, Entry

#: The formats a document can be written in besides PDF, as the program names them.
_FORMATS = {"typst": "TypstProject", "latex": "Latex", "word": "Word", "pandoc": "Pandoc"}

#: What the program calls each style switch of ``Block.style`` and ``Match.style``.
_SWITCHES = {
    "bold": "Bold",
    "italic": "Italic",
    "underline": "Underline",
    "strike": "Strike",
    "small_caps": "SmallCaps",
    "code": "Code",
    "link": "Link",
}


class Match:
    """Some words found by :meth:`Document.find`.

    A match is for immediate use: any change to the document makes it stale, and using it
    then raises :class:`~decker.errors.StaleMatch`. To replace every occurrence use
    :meth:`Document.replace_all`.
    """

    def __init__(self, document: Document, span: dict[str, Any], text: str) -> None:
        self._document = document
        self._span = span
        self._edits = document._edits
        self.text = text
        """The words found, as the document has them."""
        self.block = document._handle(span["block"])
        """The block they are in."""

    def replace(self, words: str) -> None:
        """Puts other words in their place."""
        self._check()
        self._document._run({"type": "ReplaceFound", "value": {"span": self._span, "with": words}})

    def style(self, **switches: Any) -> None:
        """Changes the style of the words: ``bold=True``, ``italic=True``… (see
        :meth:`decker.blocks.Block.style`)."""
        self._check()
        self._document._restyle(self._span["block"], self._span["start"], self._span["end"], switches, self._span["part"])

    def comment(self, words: str) -> None:
        """Adds a comment on the words."""
        self._check()
        self._document._run({"type": "AddComment", "value": {"span": self._span, "words": words}})

    def _check(self) -> None:
        """Refuses to work on words that may have moved since they were found."""
        if self._edits != self._document._edits:
            raise StaleMatch("The document changed since these words were found: find them again.")

    def __repr__(self) -> str:
        return f"<Match {self.text!r} in block #{self.block.id}>"


class Document:
    """An open document.

    Make one with :func:`decker.open` or :func:`decker.create`; use it in a ``with`` block,
    which closes it at the end (without saving: call :meth:`save`).
    """

    def __init__(self, host: Link, session: int, path: Path, attached: bool = False, folder: Path | None = None) -> None:
        self._host = host
        self._session = session
        self.path = path
        """The ``.dkw`` file of the document, or its folder."""
        self.folder = folder or path
        """The folder the files of the document are in: ``path`` itself for a folder, and the
        working folder the file was unpacked into otherwise (pictures, ``macros/``)."""
        self._pending: list[dict[str, Any]] = []
        # A macro run from the app is inside the step the app opened for it: everything it
        # does is one step of undo, so ``step()`` blocks only group (no step of their own).
        self._attached = attached
        self._step_depth = 1 if attached else 0
        self._edits = 0
        self._saves_seen = shared.saves
        self._cache: tuple[list[int], dict[int, dict[str, Any]]] | None = None
        self._refused: list[str] = []
        self._closed = False
        if not attached:
            shared.listen(session, self._heard)

    # --- life ---------------------------------------------------------------------

    def close(self) -> None:
        """Closes the document. Changes that were not saved stay as a recovery copy on this
        computer, which the next opening offers (and :func:`decker.open` drops, unless
        asked to ``recover``)."""
        if self._closed:
            return
        self._closed = True
        if self._attached:
            # The document belongs to the window: a macro only sends what it queued.
            self._flush()
            return
        try:
            self._flush()
        finally:
            shared.forget(self._session)
            try:
                self._host.call({"type": "Close", "value": {"session": self._session}})
            finally:
                shared.release()

    def __enter__(self) -> Document:
        return self

    def __exit__(self, kind: type[BaseException] | None, error: BaseException | None, trace: TracebackType | None) -> None:
        if kind is None:
            self.close()
        else:
            # Something went wrong: queued changes are not sent on the way out.
            self._pending.clear()
            self.close()

    def save(self, overwrite: bool = False) -> None:
        """Saves the document: ``document.md`` and the files beside it are written, and a
        ``.dkw`` file is packed again, the versions with it.

        When someone else changed the file since it was opened (a synchronized folder, a
        co-author), nothing is written and :class:`Refused` says so; ``overwrite=True``
        replaces their version with yours."""
        self._flush()
        self._call("SaveOver" if overwrite else "Save")
        shared.saves += 1
        self._settle_checked()

    def save_copy(self, path: str | os.PathLike[str]) -> None:
        """Writes the document as it is now, changes that were not saved included, as another
        file (``.dkw``) or folder. This one stays open, and is not saved by it."""
        self._flush()
        self._call("SaveAs", path=str(Path(path).resolve()), go_on=False)

    def reload(self) -> None:
        """Reads the document again from its files, dropping what was not saved."""
        self._flush()
        self._call("Reload")
        self._invalidate()
        self._settle_checked()

    # --- reading --------------------------------------------------------------------

    @property
    def blocks(self) -> list[Block]:
        """All the blocks, in order."""
        self._look()
        order, _ = self._model()
        return [self._handle(block_id) for block_id in order]

    def headings(self, level: int | None = None) -> list[Block]:
        """The headings, in order; only those of a ``level`` if one is given."""
        found = [block for block in self.blocks if block.kind == "Heading"]
        return [block for block in found if level is None or block.data["level"] == level]  # type: ignore[attr-defined]

    @property
    def chapters(self) -> list[Chapter]:
        """The chapters, in order: the title of each, the file it is kept in if it has one, its
        blocks. In a paper a chapter is a section."""
        self._flush()
        blocks = self.blocks
        ranks = {block.id: rank for rank, block in enumerate(blocks)}
        found = []
        for entry in self._call("Outline")["value"]:
            if entry["chapter"]:
                start = ranks[entry["block"]]
                found.append(Chapter(entry["title"], entry["file"], blocks[start : start + entry["length"]]))
        return found

    def figures(self) -> list[Figure]:
        """The figures."""
        return [block for block in self.blocks if isinstance(block, Figure)]

    def tables(self) -> list[Table]:
        """The tables."""
        return [block for block in self.blocks if isinstance(block, Table)]

    def paragraphs(self) -> list[Block]:
        """The paragraphs of running text."""
        return [block for block in self.blocks if block.kind == "Paragraph"]

    def block(self, key: int | str) -> Block:
        """A block by its identity (a number) or its label (``"fig:tank"``).

        Raises ``KeyError`` when there is none.
        """
        order, model = self._model()
        if isinstance(key, int):
            if key not in model:
                raise KeyError(key)
            return self._handle(key)
        for block_id in order:
            if model[block_id]["attrs"]["label"] == key:
                return self._handle(block_id)
        raise KeyError(key)

    def figure(self, label: str) -> Figure:
        """The figure with a label. Raises ``KeyError`` if no figure has it."""
        found = self.block(label)
        if not isinstance(found, Figure):
            raise KeyError(label)
        return found

    def table(self, label: str) -> Table:
        """The table with a label. Raises ``KeyError`` if no table has it."""
        found = self.block(label)
        if not isinstance(found, Table):
            raise KeyError(label)
        return found

    def references(self) -> list[Reference]:
        """The cross-references in the text, in order of appearance."""
        found = []
        for block in self.blocks:
            for mention in mentions(block):
                if mention["type"] == "Reference":
                    found.append(Reference(mention["value"]["label"], block))
        return found

    def citations(self) -> list[Citation]:
        """The citations in the text, in order of appearance."""
        found = []
        for block in self.blocks:
            for mention in mentions(block):
                if mention["type"] == "Citation":
                    found.append(Citation([item["key"] for item in mention["value"]["items"]], block))
        return found

    @property
    def text(self) -> str:
        """The words of the whole document, block by block, a blank line between."""
        return "\n\n".join(block.text for block in self.blocks if block.text)

    @property
    def source(self) -> str:
        """The document as the program writes it in ``document.md``."""
        self._look()
        return str(self._call("Source")["value"])

    @property
    def metadata(self) -> dict[str, Any]:
        """The title block as the program has it (a copy): ``title``, ``authors``, ``date``,
        ``keywords``… the title and the summary are rich texts; see :attr:`title`."""
        self._look()
        return copy.deepcopy(self._call("Whole")["value"]["meta"])

    @property
    def title(self) -> str:
        """The title, as plain words. Settable."""
        return plain(self.metadata["title"])

    @title.setter
    def title(self, words: str) -> None:
        self.set_metadata(title=words)

    def set_metadata(self, **fields: Any) -> None:
        """Changes fields of the title block: ``title`` and ``summary`` are given as plain
        words; ``date``, ``language``, ``keywords`` (a list of words), ``hide_authors``,
        ``numbers_on_demand`` (see :meth:`update_numbers`) as they are.

        ``file`` holds the metadata of the PDFs, when it is not that of the title block: a dict with
        some of ``anonymous``, ``title``, ``authors``, ``subject``, ``keywords``, ``date``
        (see :meth:`export_pdf`)."""
        self._run({"type": "SetMetadata", "value": title_block(self.metadata, fields)})

    def picture(self, file: str) -> Picture:
        """What is known of the picture of a file, wherever it is used: its caption, its credit
        (see :class:`Picture`). ``file`` is as the document names it."""
        return Picture(self, file)

    def _set_picture_info(self, change: dict[str, Any]) -> None:
        """Queues a change of what is known of a picture."""
        self._run({"type": "SetPictureInfo", "value": change})

    def measures(self) -> Measures:
        """The sizes of the page and the text, in points."""
        self._look()
        found = self._call("Measures")["value"]
        return Measures(**found)

    @property
    def selection(self) -> Selection:
        """What is selected. A document opened by a script has nothing selected."""
        self._look()
        value = self._call("Selection")["value"]
        if value["type"] == "Nothing":
            return Selection("nothing", None, None, None)
        if value["type"] == "Block":
            return Selection("block", self._handle(value["value"]), None, None)
        focus, anchor = value["value"]["focus"], value["value"]["anchor"]
        ends = sorted((anchor["offset"], focus["offset"]))
        return Selection("text", self._handle(focus["block"]), ends[0], ends[1])

    def find(self, words: str, case: bool = False, whole_words: bool = False) -> list[Match]:
        """Every place where some words are, in the order of the document.

        ``case=True`` makes capitals count; ``whole_words=True`` leaves out places inside
        longer words.
        """
        self._look()
        query = {"words": words, "match_case": case, "whole_words": whole_words}
        found = self._call("Find", query=query)["value"]
        matches = []
        for span in found:
            matches.append(Match(self, span, self._words_at(span) or words))
        return matches

    def entries(self) -> list[Entry]:
        """The entries of the bibliography files of the document (read only), in the order of
        the files."""
        self._look()
        found = self._call("BibEntries")["value"]["entries"]
        return [
            Entry(one["key"], one["kind"], one["title"], list(one["authors"]), one["year"], bool(one["uses"]))
            for one in found
        ]

    def notations(self) -> list[dict[str, Any]]:
        """The notations and acronyms of the document (read only): the program's record of
        each entry, as a dict."""
        self._look()
        return [dict(row["entry"]) for row in self._call("Notations")["value"]["rows"]]

    def diagnostics(self) -> list[Diagnostic]:
        """What the program has to say about the document, the most serious first. Waits
        for the pages to be typeset."""
        return [Diagnostic.of(one) for one in self.settle()["diagnostics"]]

    @property
    def page_count(self) -> int:
        """How many pages the document has. Waits for the pages to be typeset."""
        return int(self.settle()["page_count"])

    def settle(self) -> dict[str, Any]:
        """Waits until the pages are typeset as the document is now, and says how it
        came out: ``revision``, ``page_count`` and ``diagnostics`` (the wire's records;
        :meth:`diagnostics` gives them as objects)."""
        self._look()
        return dict(self._call("Settle")["value"])

    def update_numbers(self) -> None:
        """Brings the numbers of sections, equations, figures and tables up to date, in a document
        where they wait for that (``doc.set_metadata(numbers_on_demand=True)``). In another they
        always are. An exported file has the right ones either way."""
        self._flush()
        self._call("UpdateNumbers")

    # --- editing ----------------------------------------------------------------------

    def step(self, name: str = "Script") -> Step:
        """A block of changes that are one step of undo: ``with doc.step("Update"):``.

        If the block raises, everything it did is undone and the exception goes on. Steps
        may be nested; the outermost one counts.
        """
        return Step(self, name)

    def append_markdown(self, markdown: str) -> list[Block]:
        """Reads Markdown as blocks, as ``document.md`` is read (headings, ``$formulas$``,
        ``[@citations]``, ``@references``, tables), and puts them at the end. Gives the new
        blocks."""
        order, _ = self._model()
        return self.insert_markdown(markdown, after=order[-1] if order else None)

    def insert_markdown(self, markdown: str, after: Block | int | None = None) -> list[Block]:
        """Like :meth:`append_markdown`, but after a block (or its identity); ``None``
        puts them at the start. Gives the new blocks."""
        self._flush()
        reply = self._call("InsertMarkdown", after=_id_of(after), markdown=markdown)
        self._invalidate()
        return [self._handle(block_id) for block_id in reply["value"]]

    def append_paragraph(self, words: str) -> Block:
        """Puts a paragraph of plain words at the end (no Markdown is read: ``*`` stays
        ``*``)."""
        return self._append([_block("Paragraph", {"text": runs(words)})])[0]

    def append_heading(self, words: str, level: int = 1, label: str | None = None) -> Block:
        """Puts a heading at the end."""
        value = {"level": level, "text": runs(words), "numbered": True, "appendix": False}
        return self._append([_block("Heading", value, label)])[0]

    def append_equation(self, source: str, label: str | None = None, numbered: bool = True) -> Block:
        """Puts an equation on a line of its own at the end; ``source`` is Typst math:
        ``"a^2 + b^2 = c^2"``."""
        return self._append([_block("Equation", {"source": source, "numbered": numbered}, label)])[0]

    def append_table(
        self,
        rows: Any,
        header_rows: int = 0,
        caption: str = "",
        label: str | None = None,
        align: Sequence[str] | None = None,
    ) -> Table:
        """Puts a table at the end.

        ``rows`` is a list of rows of cells (anything that prints as words), or a pandas
        ``DataFrame`` (its column names become the header row). ``align`` is a list of
        ``"left"``, ``"center"`` or ``"right"``, one for each column.
        """
        grid = _grid(rows)
        if _is_frame(rows) and header_rows == 0:
            header_rows = 1
        data = table_kind(grid, header_rows, caption, list(align) if align else None)
        made = self._append([{"id": 0, "attrs": _attrs(label), "kind": data}])[0]
        assert isinstance(made, Table)
        return made

    def append_figure(
        self, picture: Any, caption: str = "", label: str | None = None, width: float | None = None, name: str | None = None
    ) -> Figure:
        """Puts a figure at the end. ``picture`` is as for :meth:`decker.blocks.Figure.set_picture`:
        a path, bytes with a ``name``, or a matplotlib figure; ``width`` is a share of the
        text width."""
        source = self._put_picture(picture, name or (label or "figure").replace(":", "-"))
        if width is None:
            width = getattr(picture, "_decker_width", None)
        value = {"pictures": [new_picture(source)], "caption": runs(caption), "width": width}
        made = self._append([_block("Figure", value, label)])[0]
        assert isinstance(made, Figure)
        return made

    def add_comment(self, target: Block | Match, words: str) -> None:
        """Adds a comment on a block (its whole text) or on found words."""
        if isinstance(target, Match):
            target.comment(words)
            return
        span = target._comment_span()
        self._run({"type": "AddComment", "value": {"span": span, "words": words}})

    def replace_all(self, words: str, with_: str, case: bool = False, whole_words: bool = False) -> None:
        """Replaces every occurrence of some words by others, in one step."""
        query = {"words": words, "match_case": case, "whole_words": whole_words}
        self._run({"type": "ReplaceAll", "value": {"query": query, "with": with_}})

    def import_notations(self, latex: str, replace: bool = False) -> dict[str, str]:
        """Adds the ``\\newcommand`` and ``\\newacronym`` of a LaTeX preamble, given as text, to the
        notations of the document, as one step of undo. Gives those left out, each name with
        the reason: what cannot be a notation, and, unless ``replace=True``, a name the
        document has already for something else."""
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

    def keep_in_files(self, *chapters: Chapter | Block) -> None:
        """Keeps chapters in files of their own, ``chapters/tank.md``, named after the label or the
        title of each; all of them when none is given. The files are written by :meth:`save`. A chapter
        that has a file keeps it."""
        self._run({"type": "KeepInFiles", "value": {"chapters": [_heading_of(one) for one in chapters]}})

    def keep_in_main(self, *chapters: Chapter | Block) -> None:
        """Keeps chapters in the main file again; all of them when none is given."""
        self._run({"type": "KeepInMain", "value": {"chapters": [_heading_of(one) for one in chapters]}})

    def undo(self) -> None:
        """Undoes the last step, as the person's Undo does."""
        self._flush()
        self._call("Input", input={"type": "Undo"})
        self._invalidate()

    def redo(self) -> None:
        """Does again the step undone last."""
        self._flush()
        self._call("Input", input={"type": "Redo"})
        self._invalidate()

    # --- output -------------------------------------------------------------------------

    def export_pdf(
        self,
        path: str | os.PathLike[str],
        *,
        standard: str | None = None,
        pages: str | None = None,
        chapter: str | None = None,
        tagged: bool = True,
        anonymous: bool | None = None,
        hide_authors: bool | None = None,
        metadata: Mapping[str, Any] | None = None,
    ) -> None:
        """Writes the document as a PDF, typeset as it is now.

        What is left out is as the document says; what is given is for this file only:

        - ``standard``: ``"a-2b"`` (PDF/A, for archives), ``"ua-1"`` (PDF/UA, for screen readers),
          another level of PDF/A, or ``""`` for a plain PDF. :meth:`check_pdf` says what is missing.
        - ``pages``: some of the pages, counted from 1: ``"1-3, 7"``.
        - ``chapter``: the pages of one chapter that has a file, with the numbers they have in the
          whole: ``"chapters/tank.md"``, ``"tank"``, or the label of its heading.
        - ``tagged=False`` leaves out the accessibility tags.
        - ``anonymous=True``: no title, author, subject, keywords or date in the metadata, and
          nothing of the camera in the pictures; ``hide_authors=True`` leaves the authors out of the
          pages. For a blind review, both.
        - ``metadata``: any of ``title``, ``authors`` and ``keywords`` (lists), ``subject``, ``date``
          (``"2026-12-24"``, a ``datetime.date``, ``"none"``, ``"automatic"``). ``""`` or ``[]``
          writes nothing, ``None`` follows the title block.
        """
        if pages and chapter:
            raise ValueError("Give pages or a chapter, not both.")
        self.settle()
        asked = choices(self.metadata["file"], standard=standard, pages=pages, chapter=chapter, tagged=tagged, anonymous=anonymous, hide_authors=hide_authors, metadata=metadata)
        self._call("ExportPdf", path=str(Path(path).resolve()), choices=asked)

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
        """What keeps the document from being the PDF these options ask for (those of
        :meth:`export_pdf`): a picture without a description, a missing title. Empty when nothing
        does; Typst has the last word when the file is written."""
        asked = choices(self.metadata["file"], standard=standard, pages=pages, tagged=tagged, anonymous=anonymous, hide_authors=hide_authors, metadata=metadata)
        return [Diagnostic.of(one) for one in self._call("PdfCheck", choices=asked)["value"]["problems"]]

    def export(self, path: str | os.PathLike[str], format: str) -> list[Diagnostic]:
        """Writes the document in another format: ``"latex"`` (a folder), ``"word"`` (a
        file), ``"pandoc"`` (a folder) or ``"typst"`` (a folder). Gives what could not be
        written as the document has it."""
        if format not in _FORMATS:
            raise ValueError(f"format must be one of: {', '.join(sorted(_FORMATS))}")
        self._look()
        reply = self._call("Export", format=_FORMATS[format], path=str(Path(path).resolve()))
        return [Diagnostic.of(one) for one in reply["value"]]

    def page_png(self, page: int = 0, dpi: float = 144.0, path: str | os.PathLike[str] | None = None) -> bytes:
        """A picture of a page (counting from 0), as PNG bytes; written to ``path`` too
        when one is given. ``dpi`` is dots to the inch."""
        self.settle()
        reply = self._call("PagePng", page=page, pixels=dpi / 72.0)
        data = base64.b64decode(reply["value"])
        if path is not None:
            Path(path).write_bytes(data)
        return data

    # --- inside ---------------------------------------------------------------------------

    def _call(self, kind: str, **fields: Any) -> dict[str, Any]:
        """Makes a call about this document and gives the reply."""
        return self._host.call({"type": kind, "value": {"session": self._session, **fields}})

    def _run(self, command: dict[str, Any]) -> None:
        """Queues an editing command."""
        self._pending.append({"type": "Run", "value": {"session": self._session, "command": command, "before": None}})
        self._invalidate()

    def _invalidate(self) -> None:
        """Notes that the document changed: what was read is no longer good."""
        self._cache = None
        self._edits += 1

    def flush(self) -> None:
        """Sends the queued changes now. Done by itself before anything that reads, saves
        or exports; call it to learn at this line whether decker accepts them."""
        self._flush()

    def _flush(self) -> None:
        """Sends the queued commands as one batch. A command the program refuses raises
        :class:`~decker.errors.Refused`; if the commands were not inside a step, those
        before it are undone."""
        if not self._pending:
            return
        calls, self._pending = self._pending, []
        implicit = self._step_depth == 0 and len(calls) > 1
        if implicit:
            begin = {"type": "BeginStep", "value": {"session": self._session, "name": "Script"}}
            end = {"type": "EndStep", "value": {"session": self._session, "keep": True}}
            calls = [begin, *calls, end]
        reply = self._host.call({"type": "Batch", "value": {"calls": calls}})
        replies = reply["value"]
        if replies and replies[-1]["type"] == "Failed":
            if implicit:
                with contextlib.suppress(DeckerError):
                    self._call("EndStep", keep=False)
            self._invalidate()
            raise Refused(replies[-1]["value"])

    def _look(self) -> None:
        """Before the document is read: sends what is queued, then has the program look at the files, so
        that what another document of this script, or another program, just wrote is there. Not inside a
        step, whose changes must stay together."""
        self._flush()
        if self._step_depth == 0:
            self._saves_seen = shared.saves
            # What it reads again comes as an event before the answer, and drops the blocks kept here.
            self._call("LookOutside")

    def _model(self) -> tuple[list[int], dict[int, dict[str, Any]]]:
        """The blocks as the program has them now: their order, and each by its identity. What a block
        says of itself comes from here: asking the program each time would make a loop over the blocks
        slow, so the files are looked at only when something was saved by this script."""
        if self._saves_seen != shared.saves:
            self._look()
        self._flush()
        if self._cache is None:
            blocks = self._call("Blocks")["value"]["blocks"]
            self._cache = ([block["id"] for block in blocks], {block["id"]: block for block in blocks})
        return self._cache

    def _block_data(self, block_id: int) -> dict[str, Any]:
        """The wire's record of a block; raises :class:`~decker.errors.BlockGone`."""
        _, model = self._model()
        if block_id not in model:
            raise BlockGone(f"The block #{block_id} is no longer in the document.")
        return model[block_id]

    def _index_of(self, block_id: int) -> int:
        """The rank of a block in the document, from 0."""
        order, _ = self._model()
        if block_id not in order:
            raise BlockGone(f"The block #{block_id} is no longer in the document.")
        return order.index(block_id)

    def _handle(self, block_id: int) -> Block:
        """The object for a block, of the class of its kind."""
        return make_block(self, block_id, self._block_data(block_id)["kind"]["type"])

    def _append(self, blocks: list[dict[str, Any]]) -> list[Block]:
        """Inserts blocks (as the wire has them) at the end; gives them."""
        order, _ = self._model()
        reply = self._call("InsertBlocks", after=order[-1] if order else None, blocks=blocks)
        self._invalidate()
        return [self._handle(block_id) for block_id in reply["value"]]

    def _restyle(self, block_id: int, start: int, end: int, switches: dict[str, Any], part: dict[str, Any] | None = None) -> None:
        """Queues the changes of style of a stretch of text."""
        span = {"block": block_id, "part": part or {"type": "Body"}, "start": start, "end": end}
        if end <= start:
            return
        for name, value in switches.items():
            if name == "clear":
                if value:
                    self._run({"type": "Restyle", "value": {"span": span, "change": {"type": "Clear"}}})
            elif name in _SWITCHES:
                change = {"type": _SWITCHES[name], "value": value}
                self._run({"type": "Restyle", "value": {"span": span, "change": change}})
            else:
                raise TypeError(f"Unknown style {name!r}: use {', '.join(sorted(_SWITCHES))} or clear.")

    def _put_picture(self, picture: Any, name: str) -> str:
        """Writes a picture into the document's ``figures/`` folder, replacing one of the
        same name; gives the path the document names it by."""
        if isinstance(picture, (str, os.PathLike)):
            source = Path(picture)
            data, name = source.read_bytes(), source.name
        elif isinstance(picture, (bytes, bytearray)):
            data = bytes(picture)
            if "." not in name:
                raise ValueError("Give the picture a file name with an extension, such as 'decay.svg'.")
        elif hasattr(picture, "savefig"):
            from .plot import svg_of

            data, name = svg_of(picture), (name if name.endswith(".svg") else name + ".svg")
        else:
            raise TypeError("A picture must be a path, bytes with a name, or a matplotlib figure.")
        encoded = base64.b64encode(data).decode("ascii")
        self._flush()
        return str(self._call("PutPicture", name=name, data=encoded)["value"])

    def _words_at(self, span: dict[str, Any]) -> str:
        """The words a span covers, when its text is the body of a block."""
        if span["part"].get("type") != "Body":
            return ""
        value = self._block_data(span["block"])["kind"].get("value") or {}
        text = value.get("text")
        return places(text)[span["start"] : span["end"]] if isinstance(text, list) else ""

    def _heard(self, event: dict[str, Any]) -> None:
        """Takes note of what the session says on its own."""
        if event["type"] == "Refused":
            self._refused.append(str(event["value"]))
        elif event["type"] == "Outside":
            self._invalidate()

    def _settle_checked(self) -> None:
        """Waits for the program to be done with what was sent before, and raises what it
        refused meanwhile (a file that could not be written)."""
        self._call("Settle")
        if self._refused:
            why, self._refused = self._refused[0], []
            raise Refused(why)

    def __repr__(self) -> str:
        return f"<Document {self.path} session {self._session}>"


def default_author() -> str:
    """The name that signs tracked changes and comments made by a script: the
    ``DECKER_AUTHOR`` environment variable, or the name of the person logged in."""
    named = os.environ.get("DECKER_AUTHOR")
    if named:
        return named
    try:
        return getpass.getuser()
    except Exception:  # no user name to be had (a minimal container)
        return "Script"


def _id_of(block: Block | int | None) -> int | None:
    """The identity of a block given as an object, a number or nothing."""
    return block.id if isinstance(block, Block) else block


def _heading_of(chapter: Chapter | Block) -> int:
    """The identity of the heading of a chapter, given as such or by its heading."""
    return (chapter.blocks[0] if isinstance(chapter, Chapter) else chapter).id


def _attrs(label: str | None) -> dict[str, Any]:
    """The attributes of a new block."""
    return {"label": label, "continues": False, "landscape": False, "wide": False, "revision": None, "language": None}


def _block(kind: str, value: dict[str, Any], label: str | None = None) -> dict[str, Any]:
    """A block as the wire has it, for inserting (its identity is not used)."""
    return {"id": 0, "attrs": _attrs(label), "kind": {"type": kind, "value": value}}


def _is_frame(rows: Any) -> bool:
    """Whether ``rows`` is a pandas DataFrame, without importing pandas."""
    return any(f"{cls.__module__}.{cls.__name__}" == "pandas.core.frame.DataFrame" for cls in type(rows).__mro__)


def _grid(rows: Any) -> list[list[str]]:
    """The rows of a table as lists of words: from lists, or from a DataFrame."""
    if _is_frame(rows):
        header = [str(name) for name in rows.columns]
        return [header] + [[str(cell) for cell in row] for row in rows.values.tolist()]
    return [[str(cell) for cell in row] for row in rows]


__all__ = ["Document", "Entry", "Match", "Measures", "Diagnostic", "Reference", "Citation", "Selection", "default_author"]
