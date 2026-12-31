"""The blocks in a document: paragraphs, headings, figures, tables and so on.

A block object is a *handle*, not a copy. When you read a property, you get the document as it is now;
when you set one, you make an edit, as you would in the app. Reading a block that's been removed raises
:class:`~decker_kit.errors.BlockGone`.

Each type of block has its own class: :class:`Paragraph`, :class:`Heading`, :class:`Figure`,
:class:`Table`, :class:`Equation`, :class:`Code`, :class:`AnswerSpace` and so on. Types without one are a plain
:class:`Block`.
"""

from __future__ import annotations

import copy
from typing import TYPE_CHECKING, Any, Iterator, Sequence

from ._text import inlines_in, places, plain, runs

if TYPE_CHECKING:
    from .document import Document
    from .pictures import Picture

#: The words a script may use for the alignment of a column, and what the program calls it.
_ALIGNS = {"left": "Left", "center": "Center", "centre": "Center", "right": "Right"}


class Block:
    """A block in a document: a paragraph, a heading, a figure…

    ``id`` only lasts while the document is open. To find the same block in your next run, use its
    ``label``, the name cross-references use (``fig:tank``).
    """

    #: The name of the kind in the wire; the subclasses say theirs.
    KIND = ""

    def __init__(self, document: Document, block_id: int) -> None:
        self._document = document
        self.id = block_id

    # --- reading -----------------------------------------------------------------

    @property
    def kind(self) -> str:
        """The block type: ``"Paragraph"``, ``"Heading"``, ``"Figure"``…"""
        return str(self._data()["kind"]["type"])

    @property
    def data(self) -> dict[str, Any]:
        """Everything decker knows about the block, as a dict. Use it for what the properties don't cover. It's a
        copy, so changing it does nothing."""
        return copy.deepcopy(self._data()["kind"].get("value") or {})

    @property
    def label(self) -> str | None:
        """The block's label, or ``None``. You can set it. Cross-references to the old label don't change with it:
        use :meth:`Document.replace_all` for those."""
        return self._data()["attrs"]["label"]

    @label.setter
    def label(self, label: str | None) -> None:
        attrs = copy.deepcopy(self._data()["attrs"])
        attrs["label"] = label or None
        self._document._run({"type": "ChangeAttrs", "value": {"block": self.id, "attrs": attrs}})

    @property
    def show_in(self) -> list[str]:
        """The block's tags: only the editions that show one of them print it. Empty if every edition does. You can
        set it. A solution also has the tag ``solution``, which isn't listed."""
        return list(self._data()["attrs"].get("only") or [])

    @show_in.setter
    def show_in(self, tags: Sequence[str]) -> None:
        self._document._run({"type": "SetOnly", "value": {"blocks": [self.id], "only": list(tags)}})

    @property
    def text(self) -> str:
        """The block's text, without formatting. Formulas are between dollar signs and citations look like
        ``[@key]``. Empty if this type of block has no text."""
        return self._words()

    @text.setter
    def text(self, words: str) -> None:
        kind = copy.deepcopy(self._data()["kind"])
        value = kind.get("value")
        if not isinstance(value, dict) or not isinstance(value.get("text"), list):
            raise TypeError(f"A {self.kind} has no text to set.")
        value["text"] = runs(words)
        self._change(kind)

    @property
    def index(self) -> int:
        """The block's position in the document, counting from 0."""
        return self._document._index_of(self.id)

    # --- editing -----------------------------------------------------------------

    def remove(self) -> None:
        """Removes the block, along with anything that belongs to it, such as a theorem's second paragraph."""
        self._document._run({"type": "RemoveBlock", "value": {"block": self.id}})

    def move(self, direction: str) -> None:
        """Moves the block one place ``"up"`` or ``"down"``."""
        if direction not in ("up", "down"):
            raise ValueError('direction must be "up" or "down"')
        self._document._run({"type": "MoveBlock", "value": {"block": self.id, "direction": direction.capitalize()}})

    def style(self, **switches: Any) -> None:
        """Formats the block's whole text.

        Pass ``bold``, ``italic``, ``underline``, ``strike``, ``small_caps`` or ``code`` as ``True`` or ``False``,
        ``link`` as an address (or ``None`` to remove it), or ``clear=True`` to remove all formatting.
        """
        body = self._body_length()
        self._document._restyle(self.id, 0, body, switches)

    # --- for the subclasses ------------------------------------------------------

    def _data(self) -> dict[str, Any]:
        """The program's record of the block, as it is now; not a copy, so not to be changed."""
        return self._document._block_data(self.id)

    def _value(self) -> dict[str, Any]:
        """What the wire has of the block besides its attributes; nothing for a kind that is only a
        name (a page break, the place of a list)."""
        value = self._data()["kind"].get("value")
        return value if isinstance(value, dict) else {}

    def _words(self) -> str:
        """What :attr:`text` says: the plain words of the block's own text; the kinds
        whose words are elsewhere (a caption, a formula) say those."""
        value = self._value()
        return plain(value["text"]) if isinstance(value.get("text"), list) else ""

    def _change(self, kind: dict[str, Any]) -> None:
        """Queues the replacement of the block's kind by another."""
        self._document._run({"type": "ChangeBlock", "value": {"block": self.id, "kind": kind}})

    def _comment_span(self) -> dict[str, Any]:
        """The stretch of text a comment on the whole block is about: its body, or the
        caption of a figure or a table. A block with no words has no place for one."""
        value = self._value()
        for field, part in (("text", "Body"), ("caption", "Caption")):
            if isinstance(value.get(field), list):
                return {"block": self.id, "part": {"type": part}, "start": 0, "end": len(places(value[field]))}
        raise TypeError(f"A {self.kind} has no text to comment on.")

    def _body_length(self) -> int:
        """The length of the block's own text, as the program counts it (see :func:`places`)."""
        value = self._value()
        return len(places(value.get("text", [])))

    def _with(self, **fields: Any) -> dict[str, Any]:
        """The block's kind with some of its fields replaced."""
        kind = copy.deepcopy(self._data()["kind"])
        kind["value"].update(fields)
        return kind

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Block) and other._document is self._document and other.id == self.id

    def __hash__(self) -> int:
        return hash((id(self._document), self.id))

    def __repr__(self) -> str:
        try:
            words = self.text
        except Exception:  # a block that is gone still has a name
            return f"<{type(self).__name__} #{self.id} (removed)>"
        shown = words if len(words) <= 40 else words[:37] + "..."
        label = f" {self.label}" if self.label else ""
        return f"<{type(self).__name__} #{self.id}{label} {shown!r}>"


class Paragraph(Block):
    """An ordinary paragraph."""

    KIND = "Paragraph"


class Heading(Block):
    """A heading. ``level`` is 1 for a section, 2 for a subsection…"""

    KIND = "Heading"

    @property
    def level(self) -> int:
        """The heading level: 1 for a section."""
        return int(self.data["level"])

    @level.setter
    def level(self, level: int) -> None:
        if not 1 <= level <= 6:
            raise ValueError("The level of a heading must be from 1 to 6.")
        self._change(self._with(level=level))


class ListItem(Block):
    """A list item."""

    KIND = "ListItem"


class Quote(Block):
    """A quotation."""

    KIND = "Quote"


class Theorem(Block):
    """A theorem, lemma, definition…"""

    KIND = "Theorem"


class PageBreak(Block):
    """A page break."""

    KIND = "PageBreak"


class AnswerSpace(Block):
    """The room left for the answer to an exam question."""

    KIND = "Answer"

    @property
    def form(self) -> str:
        """``"Lines"``, ``"Blank"``, ``"Box"``, ``"Squares"`` or ``"None"``."""
        return str(self.data["form"])

    @property
    def size(self) -> float:
        """The number of lines if it's ruled, otherwise the height in centimeters."""
        return float(self.data["size"])

    @size.setter
    def size(self, size: float) -> None:
        self._change(self._with(size=float(size)))

    @property
    def points(self) -> float | None:
        """The question's points, or ``None``."""
        points = self.data["points"]
        return None if points is None else float(points)

    @points.setter
    def points(self, points: float | None) -> None:
        self._change(self._with(points=None if points is None else float(points)))


class Equation(Block):
    """An equation on its own line, in Typst's math syntax."""

    KIND = "Equation"

    @property
    def source(self) -> str:
        """The formula, without dollar signs: ``a^2 + b^2 = c^2``."""
        return str(self.data["source"])

    @source.setter
    def source(self, source: str) -> None:
        self._change(self._with(source=source))

    def _words(self) -> str:
        """The formula (the same as :attr:`source`)."""
        return self.source

    @property
    def numbered(self) -> bool:
        """Whether the equation has a number."""
        return bool(self.data["numbered"])

    @numbered.setter
    def numbered(self, numbered: bool) -> None:
        self._change(self._with(numbered=bool(numbered)))

    @property
    def aligned(self) -> bool:
        """Whether the equation is lined up with the one right above it, on the equal sign."""
        return bool(self.data.get("aligned", False))

    @aligned.setter
    def aligned(self, aligned: bool) -> None:
        self._change(self._with(aligned=bool(aligned)))

    @property
    def lettered(self) -> bool:
        """Whether the equation shares its number with those lined up below it, each with a letter: 3a, 3b."""
        return bool(self.data.get("lettered", False))

    @lettered.setter
    def lettered(self, lettered: bool) -> None:
        self._change(self._with(lettered=bool(lettered)))

    @property
    def alt(self) -> str:
        """The equation in words, for a screen reader. If it's empty, decker writes the words itself."""
        return str(self.data["alt"])

    @alt.setter
    def alt(self, words: str) -> None:
        self._change(self._with(alt=words))


class Code(Block):
    """A code listing."""

    KIND = "Code"

    @property
    def source(self) -> str:
        """The code."""
        return str(self.data["source"])

    @source.setter
    def source(self, source: str) -> None:
        self._change(self._with(source=source))

    @property
    def language(self) -> str:
        """The programming language, used to color the code."""
        return str(self.data["language"])

    def _words(self) -> str:
        """The code (the same as :attr:`source`)."""
        return self.source


class Figure(Block):
    """A figure: one or more pictures, with a caption."""

    KIND = "Figure"

    @property
    def caption(self) -> str:
        """The caption, as plain text."""
        return plain(self.data["caption"])

    @caption.setter
    def caption(self, words: str) -> None:
        self._change(self._with(caption=runs(words)))

    @property
    def width(self) -> float | None:
        """The figure's width as a fraction of the text width (0.8 is 80 %), or ``None`` to use the picture's own
        size."""
        return self.data["width"]

    @width.setter
    def width(self, share: float | None) -> None:
        self._change(self._with(width=share))

    @property
    def pictures(self) -> list[str]:
        """The picture files, with the paths the document uses (``figures/tank.svg``)."""
        return [picture["source"] for picture in self.data["pictures"]]

    @property
    def panel_widths(self) -> list[float | None]:
        """The width of each picture in a figure with several, as a fraction of the figure's width. ``None`` lets
        decker share the room. You can set it, with one width per picture: ``[0.3, 0.7]`` puts a narrow picture beside
        a wide one, and pictures that don't fit beside the others start a new row."""
        return [picture.get("width") for picture in self.data["pictures"]]

    @panel_widths.setter
    def panel_widths(self, widths: Sequence[float | None]) -> None:
        pictures = copy.deepcopy(self.data["pictures"])
        if len(widths) != len(pictures):
            raise ValueError(f"The figure has {len(pictures)} pictures: give a list of as many widths.")
        for picture, width in zip(pictures, widths):
            picture["width"] = width
        self._change(self._with(pictures=pictures))

    @property
    def alts(self) -> list[str]:
        """The alt text for each picture, for people who can't see it. You can set it, with one text per
        picture."""
        return [picture["alt"] for picture in self.data["pictures"]]

    @alts.setter
    def alts(self, texts: Sequence[str]) -> None:
        pictures = copy.deepcopy(self.data["pictures"])
        if isinstance(texts, str) or len(texts) != len(pictures):
            raise ValueError(f"The figure has {len(pictures)} pictures: give a list of as many texts.")
        for picture, text in zip(pictures, texts):
            picture["alt"] = text
        self._change(self._with(pictures=pictures))

    def picture(self, index: int = 0) -> Picture:
        """The caption and credit stored with one of the figure's pictures, wherever you use it (see
        :class:`decker_kit.Picture`)."""
        return self._document.picture(self.pictures[index])

    @property
    def shows_credit(self) -> bool:
        """Whether the picture credits are printed under the figure. You can set it."""
        return any(picture["credit"] == "Under" for picture in self.data["pictures"])

    @shows_credit.setter
    def shows_credit(self, shown: bool) -> None:
        pictures = copy.deepcopy(self.data["pictures"])
        for picture in pictures:
            picture["credit"] = "Under" if shown else "Hidden"
        self._change(self._with(pictures=pictures))

    def _words(self) -> str:
        """The caption (the same as :attr:`caption`)."""
        return self.caption

    def set_picture(self, picture: Any, name: str | None = None, width: float | None = None) -> str:
        """Replaces the figure's first picture. Returns the path the document now uses for it.

        ``picture`` is a path to an image file, ``bytes``, or a matplotlib figure, which is saved as SVG. With
        bytes, also give a ``name`` with the right ending, such as ``"decay.svg"``. For a matplotlib figure,
        ``name`` defaults to the figure's label. A picture in ``figures/`` with the same name is replaced.
        ``width`` sets the figure's width too.
        """
        source = self._document._put_picture(picture, name or (self.label or "figure").replace(":", "-"))
        if width is None:
            width = getattr(picture, "_decker_width", None)
        pictures = copy.deepcopy(self.data["pictures"])
        if pictures:
            pictures[0]["source"] = source
        else:
            pictures = [new_picture(source)]
        fields: dict[str, Any] = {"pictures": pictures}
        if width is not None:
            fields["width"] = width
        self._change(self._with(**fields))
        return source


def new_picture(source: str) -> dict[str, Any]:
    """The data for a picture in a figure, for the file ``source``."""
    return {"source": source, "caption": [], "alt": "", "width": None, "crop": None, "label": None, "credit": "Hidden"}


class TableColumn:
    """A table column: its alignment and width."""

    def __init__(self, table: Table, index: int) -> None:
        self._table = table
        self.index = index

    @property
    def align(self) -> str:
        """``"left"``, ``"center"`` or ``"right"``. You can set it."""
        return str(self._table.data["columns"][self.index]["align"]).lower()

    @align.setter
    def align(self, align: str) -> None:
        if align.lower() not in _ALIGNS:
            raise ValueError('align must be "left", "center" or "right"')
        column = copy.deepcopy(self._table.data["columns"][self.index])
        column["align"] = _ALIGNS[align.lower()]
        self._table._document._run(
            {"type": "SetColumn", "value": {"block": self._table.id, "column": self.index, "to": column}}
        )


class Cell:
    """A table cell."""

    def __init__(self, table: Table, row: int, column: int) -> None:
        self._table = table
        self.row = row
        self.column = column

    @property
    def text(self) -> str:
        """The cell's text. You can set it."""
        return plain(self._table.data["rows"][self.row][self.column])

    @text.setter
    def text(self, words: str) -> None:
        rows = copy.deepcopy(self._table.data["rows"])
        rows[self.row][self.column] = runs(str(words))
        self._table._change(self._table._with(rows=rows))

    def __repr__(self) -> str:
        return f"<Cell {self.row},{self.column} {self.text!r}>"


class Table(Block):
    """A table: rows of cells, a caption, header rows and aligned columns."""

    KIND = "Table"

    @property
    def rows(self) -> list[list[str]]:
        """The cells as plain text, row by row."""
        return [[plain(cell) for cell in row] for row in self.data["rows"]]

    @property
    def row_count(self) -> int:
        """How many rows there are."""
        return len(self.data["rows"])

    @property
    def column_count(self) -> int:
        """How many columns there are."""
        return len(self.data["columns"])

    @property
    def header_rows(self) -> int:
        """How many header rows the table has. You can set it."""
        return int(self.data["header_rows"])

    @header_rows.setter
    def header_rows(self, rows: int) -> None:
        self._document._run({"type": "SetHeaderRows", "value": {"block": self.id, "rows": int(rows)}})

    @property
    def caption(self) -> str:
        """The caption, as plain text. You can set it."""
        return plain(self.data["caption"])

    @caption.setter
    def caption(self, words: str) -> None:
        self._change(self._with(caption=runs(words)))

    def cell(self, row: int, column: int) -> Cell:
        """The cell at this row and column, counting from 0."""
        return Cell(self, row, column)

    def column(self, index: int) -> TableColumn:
        """The column at this position, counting from 0."""
        return TableColumn(self, index)

    def __iter__(self) -> Iterator[list[Cell]]:
        for row in range(self.row_count):
            yield [Cell(self, row, column) for column in range(self.column_count)]

    def insert_row(self, at: int) -> None:
        """Inserts an empty row before row ``at``. Use ``row_count`` to add one at the end."""
        self._document._run({"type": "InsertRow", "value": {"block": self.id, "at": at}})

    def insert_column(self, at: int) -> None:
        """Inserts an empty column before column ``at``."""
        self._document._run({"type": "InsertColumn", "value": {"block": self.id, "at": at}})

    def remove_row(self, row: int) -> None:
        """Removes a row."""
        self._document._run({"type": "RemoveRow", "value": {"block": self.id, "row": row}})

    def remove_column(self, column: int) -> None:
        """Removes a column."""
        self._document._run({"type": "RemoveColumn", "value": {"block": self.id, "column": column}})

    def _words(self) -> str:
        """The caption (the same as :attr:`caption`)."""
        return self.caption


#: The class that stands for each kind of block of the wire.
KINDS: dict[str, type[Block]] = {
    cls.KIND: cls
    for cls in (Paragraph, Heading, ListItem, Quote, Theorem, PageBreak, AnswerSpace, Equation, Code, Figure, Table)
}


def make_block(document: Document, block_id: int, kind: str) -> Block:
    """The handle for a block, with the class for its type."""
    return KINDS.get(kind, Block)(document, block_id)


def table_kind(rows: list[list[str]], header_rows: int, caption: str, align: list[str] | None) -> dict[str, Any]:
    """The data for a new table, from plain text."""
    width = max((len(row) for row in rows), default=0)
    aligns = [_ALIGNS[(align[column] if align and column < len(align) else "left").lower()] for column in range(width)]
    return {
        "type": "Table",
        "value": {
            "columns": [{"align": one, "width": None} for one in aligns],
            "rows": [[runs(str(cell)) for cell in row] + [[] for _ in range(width - len(row))] for row in rows],
            "header_rows": header_rows,
            "merges": [],
            "caption": runs(caption),
        },
    }


def mentions(block: Block) -> Iterator[dict[str, Any]]:
    """The cross-references and citations inside a block, as inline elements."""
    for inline in inlines_in(block._data()["kind"]):
        if inline["kind"]["type"] in ("Reference", "Citation"):
            yield inline["kind"]


__all__ = [
    "Block", "Paragraph", "Heading", "ListItem", "Quote", "Theorem", "PageBreak", "Equation", "Code", "Figure",
    "Table", "Cell", "TableColumn",
]
