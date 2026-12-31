"""An open document: read it, change it, typeset it, save it.

A change your script makes works like one made in the app: decker checks it, it can be undone, and
it's tracked when tracking is on. Whatever you read is the document as it is *now*.

Changes are **queued** and sent together before the next thing that reads, saves or exports, or at
the end of a ``with doc.step(...)`` block. If decker refuses one, that's where
:class:`~decker_kit.errors.Refused` is raised, with the reason.
"""

from __future__ import annotations

import base64
import contextlib
import copy
import getpass
import os
from pathlib import Path
from types import TracebackType
from typing import Any, Iterable, Mapping, Sequence

from ._pdf import choices, title_block
from ._step import Step
from ._text import places, plain, runs
from ._transport import Link, shared
from ._whole import newest, with_options
from .blocks import Block, Figure, Table, make_block, mentions, new_picture, table_kind
from .pictures import Picture
from .sharing import Shared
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
    """A piece of text found by :meth:`Document.find`.

    Use it right away: once the document changes, using it raises :class:`~decker_kit.errors.StaleMatch`.
    To replace every occurrence, use :meth:`Document.replace_all`.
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
        """Replaces the text it found."""
        self._check()
        self._document._run({"type": "ReplaceFound", "value": {"span": self._span, "with": words}})

    def style(self, **switches: Any) -> None:
        """Changes how the text looks: ``bold=True``, ``italic=True``… (see
        :meth:`decker_kit.blocks.Block.style`)."""
        self._check()
        self._document._restyle(self._span["block"], self._span["start"], self._span["end"], switches, self._span["part"])

    def comment(self, words: str) -> None:
        """Adds a comment on the text."""
        self._check()
        self._document._run({"type": "AddComment", "value": {"span": self._span, "words": words}})

    def _check(self) -> None:
        """Refuses to work on words that may have moved since they were found."""
        if self._edits != self._document._edits:
            raise StaleMatch("The document changed since these words were found: find them again.")

    def __repr__(self) -> str:
        return f"<Match {self.text!r} in block #{self.block.id}>"


class Document(Shared):
    """An open document.

    You get one from :func:`decker_kit.open` or :func:`decker_kit.create`. Use it in a ``with`` block, which
    closes it at the end. Closing doesn't save, so call :meth:`save` first.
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
        # How many times the script opened it (see ``decker.open``).
        self._opened = 1
        if not attached:
            shared.listen(session, self._heard)

    # --- life ---------------------------------------------------------------------

    def close(self) -> None:
        """Closes the document. Unsaved changes stay on this computer as a recovery copy. decker Write offers
        to recover them, but :func:`decker_kit.open` drops them unless you pass ``recover=True``."""
        self._opened -= 1
        if self._closed or self._opened > 0:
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
        """Saves the document.

        If someone else has changed the file since you opened it (a co-author, or a synchronized folder),
        this writes nothing and raises :class:`Refused`. Pass ``overwrite=True`` to replace their version
        with yours."""
        self._flush()
        self._call("SaveOver" if overwrite else "Save")
        shared.saves += 1
        self._settle_checked()

    def save_copy(self, path: str | os.PathLike[str]) -> None:
        """Saves a copy to another ``.dkw`` file or folder, including unsaved changes. The document you have
        open stays open, and isn't saved."""
        self._flush()
        self._call("SaveAs", path=str(Path(path).resolve()), go_on=False)

    def reload(self) -> None:
        """Reads the document from its files again and drops any unsaved changes."""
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
        """The headings, in order. Give a ``level`` to get only those."""
        found = [block for block in self.blocks if block.kind == "Heading"]
        return [block for block in found if level is None or block.data["level"] == level]  # type: ignore[attr-defined]

    @property
    def chapters(self) -> list[Chapter]:
        """The chapters, in order, each with its title, its blocks and its file if it has one. In a paper,
        sections count as chapters."""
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
        """The ordinary paragraphs."""
        return [block for block in self.blocks if block.kind == "Paragraph"]

    def block(self, key: int | str) -> Block:
        """The block with this id (a number) or label (``"fig:tank"``).

        Raises ``KeyError`` if there isn't one.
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
        """The figure with this label. Raises ``KeyError`` if there isn't one."""
        found = self.block(label)
        if not isinstance(found, Figure):
            raise KeyError(label)
        return found

    def table(self, label: str) -> Table:
        """The table with this label. Raises ``KeyError`` if there isn't one."""
        found = self.block(label)
        if not isinstance(found, Table):
            raise KeyError(label)
        return found

    def references(self) -> list[Reference]:
        """The cross-references in the text, in order."""
        found = []
        for block in self.blocks:
            for mention in mentions(block):
                if mention["type"] == "Reference":
                    found.append(Reference(mention["value"]["label"], block))
        return found

    def citations(self) -> list[Citation]:
        """The citations in the text, in order."""
        found = []
        for block in self.blocks:
            for mention in mentions(block):
                if mention["type"] == "Citation":
                    found.append(Citation([item["key"] for item in mention["value"]["items"]], block))
        return found

    @property
    def text(self) -> str:
        """The whole document as plain text, with a blank line between blocks."""
        return "\n\n".join(block.text for block in self.blocks if block.text)

    @property
    def source(self) -> str:
        """The document as decker writes it in ``document.md``."""
        self._look()
        return str(self._call("Source")["value"])

    @property
    def metadata(self) -> dict[str, Any]:
        """A copy of the title block: ``title``, ``authors``, ``date``, ``keywords``… The title and the summary
        are rich text; for a plain title, use :attr:`title`."""
        self._look()
        return copy.deepcopy(self._call("Whole")["value"]["meta"])

    @property
    def title(self) -> str:
        """The title, as plain text. You can set it."""
        return plain(self.metadata["title"])

    @title.setter
    def title(self, words: str) -> None:
        self.set_metadata(title=words)

    @property
    def track_changes(self) -> bool:
        """Whether decker keeps a record of what you change, to accept or reject later. You can set it. It covers
        words, formulas, code, pictures, the title block, and the blocks you add or remove. Options, such as a width, formatting, and
        the rows and columns of a table change right away."""
        return bool(self.metadata["track_changes"])

    @track_changes.setter
    def track_changes(self, on: bool) -> None:
        self._run({"type": "SetTracking", "value": bool(on)})

    def set_metadata(self, **fields: Any) -> None:
        """Changes fields in the title block. Give ``title`` and ``summary`` as plain text, and ``keywords`` as a
        list. ``authors`` is a list of names, or of dicts with ``name`` and any of ``institutions`` (names),
        ``email``, ``orcid`` and ``corresponding``. You can also set ``date``, ``language``, ``hide_authors``,
        ``numbers_on_demand`` (see :meth:`update_numbers`) and ``editions``: a list of dicts with ``id`` and any of
        ``name``, ``shows`` (tags), ``values`` (a file) and ``exam`` (a dict: ``answers`` is ``"space"``,
        ``"booklet"`` or ``"none"``, ``question_text`` a bool). Exports use the first one unless you choose another.

        If exported PDFs should say something different from the title block, put it in ``file``: a dict with
        any of ``anonymous``, ``title``, ``authors``, ``subject``, ``keywords`` and ``date`` (see
        :meth:`export_pdf`).

        While :attr:`track_changes` is on, a new title, summary, list of authors, date or list of keywords waits in
        decker Write for you to accept, and the document keeps the old one until then."""
        self._run({"type": "ProposeMetadata", "value": title_block(self.metadata, fields)})

    @property
    def layout(self) -> dict[str, Any]:
        """A copy of the layout: groups of options (``page``, ``text``, ``headings``, ``running``…), under the names
        the manual lists. Change them with :meth:`set_layout`."""
        self._look()
        return copy.deepcopy(self._call("Whole")["value"]["layout"])

    def set_layout(self, template: str | None = None, **options: Any) -> None:
        """Changes the layout. ``template`` is one of the names in **Template**, such as ``"JFM"``, and starts
        from it; without it, the layout stays as it is but for the ``options``::

            doc.set_layout(headings={"numbering": "Problem 1"}, page={"margins": {"left": "30mm"}})

        A name that doesn't exist raises ``TypeError`` and says which ones do."""
        self._look()
        start = self.layout if template is None else newest(self._host.call({"type": "Bases"})["value"], template)
        self._run({"type": "SetLayout", "value": with_options(start, options)})

    def picture(self, file: str) -> Picture:
        """The caption and credit stored with a picture, wherever you use it (see :class:`Picture`). ``file`` is
        the path the document uses."""
        return Picture(self, file)

    def _set_picture_info(self, change: dict[str, Any]) -> None:
        """Queues a change of what is known of a picture."""
        self._run({"type": "SetPictureInfo", "value": change})

    def measures(self) -> Measures:
        """The page and text sizes, in points."""
        self._look()
        found = self._call("Measures")["value"]
        return Measures(**found)

    @property
    def selection(self) -> Selection:
        """What is selected. If your script opened the document itself, nothing is."""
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
        """Every place where this text occurs, in order.

        Pass ``case=True`` to match capitals, and ``whole_words=True`` to skip matches inside longer words.
        """
        self._look()
        query = {"words": words, "match_case": case, "whole_words": whole_words}
        found = self._call("Find", query=query)["value"]
        matches = []
        for span in found:
            matches.append(Match(self, span, self._words_at(span) or words))
        return matches

    def entries(self) -> list[Entry]:
        """The entries in the document's bibliography files, in file order (read only)."""
        self._look()
        found = self._call("BibEntries")["value"]["entries"]
        return [
            Entry(one["key"], one["kind"], one["title"], list(one["authors"]), one["year"], bool(one["uses"]))
            for one in found
        ]

    def notations(self) -> list[dict[str, Any]]:
        """The document's notations and acronyms, each as a dict (read only)."""
        self._look()
        return [dict(row["entry"]) for row in self._call("Notations")["value"]["rows"]]

    def values(self, file: str | None = None) -> dict[str, dict[str, Any]]:
        """The named values, by name: each is a dict with ``value``, ``unit``, ``digits`` and ``description``, and
        ``compute`` if it's computed from others. ``file`` is the values file of a variant, such as
        ``"values-B.toml"``. Use :meth:`set_value` to change them."""
        self._look()
        rows = [dict(row["value"]) for row in self._call("Values", file=file)["value"]["rows"]]
        return {row.pop("name"): row for row in rows}

    def set_value(
        self,
        name: str,
        value: float | str | None = None,
        *,
        compute: str | None = None,
        unit: str | None = None,
        digits: int | None = None,
        description: str | None = None,
        file: str | None = None,
    ) -> None:
        """Gives a named value a number (or a word), and adds it if it's new. A formula prints it as ``val.D1``, or
        ``num.D1`` without the unit. ``digits`` is the number of significant figures. Anything you leave out stays
        as it was. To compute it from other values instead, give ``compute``. For a variant, give its ``file``::

            document.set_value("D1", 0.25, unit="m", digits=3)
            document.set_value("area", compute="pi * D1^2 / 4", unit="m^2", digits=3)
            document.set_value("D1", 0.30, file="values-B.toml")
        """
        if (value is None) == (compute is None):
            raise ValueError("Give a value, or compute.")
        if isinstance(value, bool) or not isinstance(value, (int, float, str)):
            # A number of NumPy gives its own; anything else is refused by Python.
            value = float(value or 0)
        before = self.values(file).get(name)
        kept = before or {"unit": "", "digits": None, "description": ""}
        given = {"unit": unit, "digits": digits, "description": description}
        after = {**kept, **{field: one for field, one in given.items() if one is not None}, "name": name, "value": value, "compute": compute or ""}
        change = {"old": name if before else None, "value": after}
        self._call("ChangeValues", file=file, change={"type": "Put", "value": change})
        self._invalidate()

    def remove_value(self, name: str, file: str | None = None) -> None:
        """Deletes a named value. With the ``file`` of a variant, that variant prints the main value again."""
        self._look()
        self._call("ChangeValues", file=file, change={"type": "Remove", "value": {"name": name}})
        self._invalidate()

    def add_variant(self) -> str:
        """Makes a variant and returns its values file, such as ``"values-B.toml"``. Each of the document's editions
        gets one that prints this file: the edition ``key`` gets ``key-b``."""
        self._look()
        before = self._call("Values", file=None)["value"]["files"]
        self._call("ChangeValues", file=None, change={"type": "NewVariant"})
        self._invalidate()
        made = [name for name in self._call("Values", file=None)["value"]["files"] if name not in before]
        return str(next(name for name in made if name != "values.toml"))

    def value_files(self) -> list[str]:
        """The files of values: ``values.toml``, and one for each variant, such as ``values-B.toml``."""
        self._look()
        return [str(name) for name in self._call("Values", file=None)["value"]["files"]]

    def editions(self) -> list[dict[str, Any]]:
        """The editions you can export, the document's own first. Each is a dict with ``id``, ``name``, ``shows``
        (tags), ``values`` (its file of values, ``values.toml`` if it doesn't say), ``answers`` (``"space"``,
        ``"booklet"`` or ``"none"``) and ``points``, the total it prints, or ``None``."""
        self._look()
        found = self._call("Editions")["value"]
        return [
            {
                "id": one["id"],
                "name": one["name"] or one["id"],
                "shows": list(one["shows"]),
                "values": one["values"] or "values.toml",
                "answers": one["exam"]["answers"],
                "points": found["points"].get(one["id"]),
            }
            for one in found["editions"]
        ]

    def questions(self) -> list[dict[str, Any]]:
        """The exercises and numbered questions, in order. Each is a dict like those of :func:`decker.questions`,
        with also ``block``, its first block, ``number`` as it's printed (``"3"``, ``"Exercise 2"``), and
        ``printed``: for each edition that prints it, by id, a dict with ``points`` and ``has_solution``."""
        self._look()
        found = []
        for one in self._call("PaperQuestions")["value"]:
            printed = {own["edition"]: {"points": own["points"], "has_solution": own["has_solution"]} for own in one["printed"]}
            found.append({**one["question"], "block": self._handle(one["block"]), "number": one["number"], "printed": printed})
        return found

    def diagnostics(self) -> list[Diagnostic]:
        """The problems decker finds in the document, the most serious first. Waits until the pages are
        typeset."""
        return [Diagnostic.of(one) for one in self.settle()["diagnostics"]]

    @property
    def page_count(self) -> int:
        """How many pages the document has. Waits until the pages are typeset."""
        return int(self.settle()["page_count"])

    def settle(self) -> dict[str, Any]:
        """Waits until the pages are typeset and up to date. Returns a dict with ``revision``, ``page_count`` and
        ``diagnostics``, which are plain records; :meth:`diagnostics` gives them as objects."""
        self._look()
        return dict(self._call("Settle")["value"])

    def update_numbers(self) -> None:
        """Updates the section, equation, figure and table numbers. You only need this if the document numbers on
        demand (``doc.set_metadata(numbers_on_demand=True)``); otherwise they're always up to date. Exported
        files always have the right numbers."""
        self._flush()
        self._call("UpdateNumbers")

    # --- editing ----------------------------------------------------------------------

    def step(self, name: str = "Script") -> Step:
        """Groups changes into one step of undo: ``with doc.step("Update"):``.

        If anything in the block raises, decker undoes all of it and the exception goes on. You can nest steps;
        only the outermost one counts.
        """
        return Step(self, name)

    def append_markdown(self, markdown: str) -> list[Block]:
        """Adds Markdown at the end, written as in ``document.md``: headings, ``$formulas$``, ``[@citations]``,
        ``@cross-references``, tables. Returns the new blocks."""
        order, _ = self._model()
        return self.insert_markdown(markdown, after=order[-1] if order else None)

    def insert_markdown(self, markdown: str, after: Block | int | None = None) -> list[Block]:
        """Like :meth:`append_markdown`, but adds it after a block (or a block's id). Pass ``None`` to put it at
        the start. Returns the new blocks."""
        self._flush()
        reply = self._call("InsertMarkdown", after=_id_of(after), markdown=markdown)
        self._invalidate()
        return [self._handle(block_id) for block_id in reply["value"]]

    def insert_questions(
        self, bank: str | os.PathLike[str], questions: Iterable[dict[str, Any] | int], after: Block | int | None = None
    ) -> list[Block]:
        """Copies questions from another document, with their solutions, answer spaces, pictures and named values.
        ``questions`` are some of those :func:`decker_kit.questions` gives, in the order you want them. They go after a
        block, or at the end. Returns the first block of each."""
        self._flush()
        ranks = [one if isinstance(one, int) else int(one["rank"]) for one in questions]
        order, _ = self._model()
        place = _id_of(after) if after is not None else (order[-1] if order else None)
        reply = self._call("BringQuestions", path=str(Path(bank).resolve()), questions=ranks, after=place)
        self._invalidate()
        return [self._handle(block_id) for block_id in reply["value"]["blocks"]]

    def insert_document(
        self, path: str | os.PathLike[str], after: Block | int | None = None, *, show_in: Iterable[str] = ()
    ) -> list[Block]:
        """Copies the whole text of another document, with its pictures, named values, notations and references: a
        first page, for instance. It goes after a block, or at the start. ``show_in`` gives its blocks tags, so that
        only the editions that show one of them print it. The other document's title and layout don't come. Returns
        the new blocks, without those inside another, such as the parts of an exercise."""
        self._flush()
        reply = self._call("BringDocument", path=str(Path(path).resolve()), after=_id_of(after), only=list(show_in))
        self._invalidate()
        return [self._handle(block_id) for block_id in reply["value"]["blocks"]]

    def append_paragraph(self, words: str) -> Block:
        """Adds a paragraph of plain text at the end. This doesn't read Markdown: ``*`` stays ``*``."""
        return self._append([_block("Paragraph", {"text": runs(words)})])[0]

    def append_heading(self, words: str, level: int = 1, label: str | None = None) -> Block:
        """Adds a heading at the end."""
        value = {"level": level, "text": runs(words), "numbered": True, "appendix": False}
        return self._append([_block("Heading", value, label)])[0]

    def append_equation(self, source: str, label: str | None = None, numbered: bool = True) -> Block:
        """Adds an equation on its own line at the end. ``source`` is Typst math: ``"a^2 + b^2 = c^2"``."""
        return self._append([_block("Equation", {"source": source, "numbered": numbered}, label)])[0]

    def append_table(
        self,
        rows: Any,
        header_rows: int = 0,
        caption: str = "",
        label: str | None = None,
        align: Sequence[str] | None = None,
    ) -> Table:
        """Adds a table at the end.

        ``rows`` is a list of rows, each a list of cells, or a pandas ``DataFrame``, whose column names become
        the header row. Cells can be anything that prints as text. ``align`` has ``"left"``, ``"center"`` or
        ``"right"`` for each column.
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
        """Adds a figure at the end. As in :meth:`decker_kit.blocks.Figure.set_picture`, ``picture`` is a path, bytes
        with a ``name``, or a matplotlib figure. ``width`` is a fraction of the text width."""
        source = self._put_picture(picture, name or (label or "figure").replace(":", "-"))
        if width is None:
            width = getattr(picture, "_decker_width", None)
        value = {"pictures": [new_picture(source)], "caption": runs(caption), "width": width}
        made = self._append([_block("Figure", value, label)])[0]
        assert isinstance(made, Figure)
        return made

    def add_comment(self, target: Block | Match, words: str) -> None:
        """Adds a comment on a whole block, or on text you've found."""
        if isinstance(target, Match):
            target.comment(words)
            return
        span = target._comment_span()
        self._run({"type": "AddComment", "value": {"span": span, "words": words}})

    def replace_all(self, words: str, with_: str, case: bool = False, whole_words: bool = False) -> None:
        """Replaces every occurrence of a text, in one step."""
        query = {"words": words, "match_case": case, "whole_words": whole_words}
        self._run({"type": "ReplaceAll", "value": {"query": query, "with": with_}})

    def import_notations(self, latex: str, replace: bool = False) -> dict[str, str]:
        """Adds the ``\\newcommand`` and ``\\newacronym`` lines in a LaTeX preamble to the document's notations, as
        one step of undo. ``latex`` is the preamble's text.

        Returns the names it left out, each with the reason: decker can't turn it into a notation, or the
        document already uses that name for something else. Pass ``replace=True`` to replace those."""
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
        """Gives chapters their own files, such as ``chapters/tank.md``, named after each chapter's label or title.
        Without arguments, does this for all of them. Chapters that already have a file keep it. The files are
        written when you call :meth:`save`."""
        self._run({"type": "KeepInFiles", "value": {"chapters": [_heading_of(one) for one in chapters]}})

    def keep_in_main(self, *chapters: Chapter | Block) -> None:
        """Moves chapters back into the main file. Without arguments, moves all of them."""
        self._run({"type": "KeepInMain", "value": {"chapters": [_heading_of(one) for one in chapters]}})

    def undo(self) -> None:
        """Undoes the last step, like Undo in the app."""
        self._flush()
        self._call("Input", input={"type": "Undo"})
        self._invalidate()

    def redo(self) -> None:
        """Redoes the last step you undid."""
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
        edition: str | None = None,
        values: str | None = None,
        metadata: Mapping[str, Any] | None = None,
    ) -> None:
        """Exports the document as a PDF.

        These options are for this file only. For anything you leave out, decker uses what the document says:

        - ``standard``: ``"a-2b"`` (PDF/A, for archives), ``"ua-1"`` (PDF/UA, for screen readers), another
          PDF/A level, or ``""`` for a plain PDF. :meth:`check_pdf` tells you what's missing.
        - ``pages``: only these pages, counting from 1: ``"1-3, 7"``.
        - ``chapter``: only this chapter, if it has its own file, with the numbers it has in the full document:
          ``"chapters/tank.md"``, ``"tank"``, or its heading's label.
        - ``tagged=False`` leaves out the accessibility tags.
        - ``anonymous=True`` leaves the title, author, subject, keywords and date out of the metadata, and
          removes camera data from pictures. ``hide_authors=True`` leaves the authors off the pages. Use both
          for a blind review.
        - ``edition``: the edition to print, by its id, such as ``"key"``. ``"all"`` leaves nothing out.
        - ``values``: another file of values in the document folder, such as ``"values-B.toml"``, for a variant of
          the document. Without it, you get the edition's own values.
        - ``metadata``: any of ``title``, ``authors`` and ``keywords`` (lists), ``subject``, and ``date``
          (``"2026-12-24"``, a ``datetime.date``, ``"none"`` or ``"automatic"``). Pass ``""`` or ``[]`` to leave
          a field empty, or ``None`` to use the title block's.
        """
        if pages and chapter:
            raise ValueError("Give pages or a chapter, not both.")
        self.settle()
        asked = choices(self.metadata["file"], standard=standard, pages=pages, chapter=chapter, tagged=tagged, anonymous=anonymous, hide_authors=hide_authors, edition=edition, values=values, metadata=metadata)
        self._call("ExportPdf", path=str(Path(path).resolve()), choices=asked)

    def check_pdf(
        self,
        *,
        standard: str | None = None,
        pages: str | None = None,
        tagged: bool = True,
        anonymous: bool | None = None,
        hide_authors: bool | None = None,
        edition: str | None = None,
        values: str | None = None,
        metadata: Mapping[str, Any] | None = None,
    ) -> list[Diagnostic]:
        """Lists what stops the document from being the PDF you ask for with these options (the same as in
        :meth:`export_pdf`), such as a picture without alt text or a missing title. An empty list means decker
        found nothing, but Typst may still refuse when it writes the file."""
        asked = choices(self.metadata["file"], standard=standard, pages=pages, tagged=tagged, anonymous=anonymous, hide_authors=hide_authors, edition=edition, values=values, metadata=metadata)
        return [Diagnostic.of(one) for one in self._call("PdfCheck", choices=asked)["value"]["problems"]]

    def export(self, path: str | os.PathLike[str], format: str, *, edition: str | None = None, values: str | None = None) -> list[Diagnostic]:
        """Exports to another format: ``"latex"``, ``"pandoc"`` or ``"typst"`` (a folder), or ``"word"`` (a file).
        ``edition`` is the id of an edition (``"all"`` leaves nothing out), and ``values`` another file of values, such as
        ``"values-B.toml"``: both are for this export only. Returns what decker couldn't carry over exactly."""
        if format not in _FORMATS:
            raise ValueError(f"format must be one of: {', '.join(sorted(_FORMATS))}")
        self._look()
        reply = self._call("Export", format=_FORMATS[format], path=str(Path(path).resolve()), edition=edition, values=values)
        return [Diagnostic.of(one) for one in reply["value"]]

    def page_png(self, page: int = 0, dpi: float = 144.0, path: str | os.PathLike[str] | None = None) -> bytes:
        """A picture of a page, as PNG bytes. Pages count from 0, and ``dpi`` is the resolution in dots per inch.
        If you give a ``path``, the picture is saved there too."""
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
        """Sends the queued changes now. decker does this by itself before it reads, saves or exports. Call it
        yourself to find out right here whether decker accepts them."""
        self._flush()

    def _flush(self) -> None:
        """Sends the queued commands as one batch. A command the program refuses raises
        :class:`~decker_kit.errors.Refused`; if the commands were not inside a step, those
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
        """The wire's record of a block; raises :class:`~decker_kit.errors.BlockGone`."""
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
    """The name that signs a script's tracked changes and comments: ``DECKER_AUTHOR`` if it's set, otherwise
    your login name."""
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
    return {"label": label, "continues": False, "landscape": False, "wide": False, "place": None, "revision": None, "language": None}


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
