"""Slides and what is on them, for scripts and macros.

A :class:`Slide` and an :class:`Element` are handles on what the program has: they hold an
identity, and read the presentation as it is *now* each time they are asked. Changing one
queues one command, as the mouse does in decker Stage (see :class:`decker.Presentation`).
"""

from __future__ import annotations

import base64
import copy
import os
from dataclasses import dataclass
from pathlib import Path
from typing import TYPE_CHECKING, Any

from ._text import plain, runs
from .errors import DeckerError

if TYPE_CHECKING:
    from .presentation import Presentation

#: What the program calls where a slide is shown, by the words a script uses.
_VISIBILITY = {"everywhere": "Everywhere", "talk": "TalkOnly", "handout": "HandoutOnly", "draft": "Draft"}
_VISIBILITY_BACK = {value: key for key, value in _VISIBILITY.items()}


class ElementGone(DeckerError):
    """The slide or element was removed (or never was in this presentation)."""


@dataclass(frozen=True)
class Rect:
    """Where an element stands on its slide, in points: from the left and the top."""

    x: float
    y: float
    width: float
    height: float


class Element:
    """Something on a slide: a text box, a picture, a formula, a table, a shape."""

    def __init__(self, presentation: Presentation, slide: int, element: int) -> None:
        self._presentation = presentation
        self._slide = slide
        self.id = element
        """Its identity: it lives as long as the presentation is open."""

    def _data(self) -> dict[str, Any]:
        """The program's record of the element."""
        for element in self._presentation._slide_data(self._slide)["elements"]:
            if element["id"] == self.id:
                return element  # type: ignore[no-any-return]
        raise ElementGone(f"The element #{self.id} is not on its slide any more.")

    @property
    def kind(self) -> str:
        """What it is: ``"text"``, ``"picture"``, ``"video"``, ``"shape"``, ``"table"``,
        ``"formula"``, ``"typst"``, ``"outline"`` or ``"group"``."""
        return str(self._data()["kind"]["type"]).lower()

    @property
    def name(self) -> str:
        """The name the person gave it (empty for none). Settable."""
        return str(self._data()["attrs"]["name"])

    @name.setter
    def name(self, words: str) -> None:
        attrs = copy.deepcopy(self._data()["attrs"])
        attrs["name"] = words
        self._act({"type": "ChangeAttrs", "value": attrs})

    @property
    def placeholder(self) -> str | None:
        """The placeholder of the slide's layout this box fills (``"title"``, ``"body"``…),
        ``None`` for a box of its own or another kind."""
        kind = self._data()["kind"]
        found = kind["value"].get("placeholder") if kind["type"] == "Text" else None
        return None if found is None else str(found)

    @property
    def source(self) -> str:
        """The file of a picture or a video, as the presentation names it
        (``figures/decay.svg``)."""
        kind = self._data()["kind"]
        if kind["type"] == "Picture":
            return str(kind["value"]["picture"]["source"])
        if kind["type"] == "Video":
            return str(kind["value"]["source"])
        raise TypeError(f"A {kind['type'].lower()} has no file.")

    @property
    def rect(self) -> Rect:
        """Where it stands. Settable (a ``Rect``)."""
        found = self._data()["attrs"]["rect"]
        return Rect(found["x"], found["y"], found["width"], found["height"])

    @rect.setter
    def rect(self, where: Rect) -> None:
        attrs = copy.deepcopy(self._data()["attrs"])
        attrs["rect"] = {"x": where.x, "y": where.y, "width": where.width, "height": where.height}
        self._act({"type": "ChangeAttrs", "value": attrs})

    @property
    def text(self) -> str:
        """The words of a text box, a shape or a formula (its source), a paragraph to a line.
        Settable for a text box (a line to a paragraph) and for a formula."""
        kind = self._data()["kind"]
        value = kind["value"]
        if kind["type"] in ("Text", "Shape"):
            return "\n".join(plain(paragraph["text"]) for paragraph in value["body"]["paragraphs"])
        if kind["type"] in ("Formula", "Typst"):
            return str(value["source"])
        raise TypeError(f"A {kind['type'].lower()} has no text.")

    @text.setter
    def text(self, words: str) -> None:
        kind = copy.deepcopy(self._data()["kind"])
        value = kind["value"]
        if kind["type"] == "Text":
            old = value["body"]["paragraphs"]
            # Every new paragraph looks as the first old one did: bullet, alignment, size.
            model = old[0] if old else {"text": [], "align": "Left", "bullet": None, "size": None, "font": None}
            value["body"]["paragraphs"] = [{**model, "text": runs(line)} for line in words.split("\n")]
        elif kind["type"] in ("Formula", "Typst"):
            value["source"] = words
        else:
            raise TypeError(f"The text of a {kind['type'].lower()} cannot be set from a script.")
        self._act({"type": "ChangeElement", "value": kind})

    def remove(self) -> None:
        """Takes the element off its slide."""
        self._act({"type": "Delete"})

    def _act(self, command: dict[str, Any]) -> None:
        """Queues a command with this element selected."""
        selection = {
            "type": "Elements",
            "value": {"container": {"type": "Slide", "value": self._slide}, "elements": [self.id]},
        }
        self._presentation._act(selection, command)

    def __repr__(self) -> str:
        return f"<Element #{self.id} {self.kind}>"


class Slide:
    """A slide of the presentation."""

    def __init__(self, presentation: Presentation, slide: int) -> None:
        self._presentation = presentation
        self.id = slide
        """Its identity: it lives as long as the presentation is open."""

    def _data(self) -> dict[str, Any]:
        """The program's record of the slide."""
        return self._presentation._slide_data(self.id)

    # --- reading ---------------------------------------------------------------------

    @property
    def index(self) -> int:
        """Its rank among the slides, from 0."""
        return self._presentation._slide_ids().index(self.id)

    @property
    def name(self) -> str:
        """The name the person gave it (empty for none). Settable."""
        return str(self._data()["attrs"]["name"])

    @name.setter
    def name(self, words: str) -> None:
        self._act({"type": "ChangeSlides", "value": {"type": "Name", "value": words}})

    @property
    def title(self) -> str:
        """Its name when it has one, else the words of its title box, else ``""``."""
        if self.name:
            return self.name
        for element in self.elements:
            if element.placeholder == "title":
                return element.text.replace("\n", " ")
        return ""

    @property
    def layout(self) -> str | None:
        """The layout it uses. Settable (a name from ``presentation.layouts``)."""
        found = self._data()["attrs"]["layout"]
        return None if found is None else str(found)

    @layout.setter
    def layout(self, name: str | None) -> None:
        self._act({"type": "UseLayout", "value": name})

    @property
    def section(self) -> str | None:
        """The section the slide starts, or ``None``. Settable."""
        found = self._data()["attrs"]["section"]
        return None if found is None else str(found)

    @section.setter
    def section(self, name: str | None) -> None:
        self._act({"type": "ChangeSlides", "value": {"type": "Section", "value": name}})

    @property
    def visibility(self) -> str:
        """Where it is shown: ``"everywhere"``, ``"talk"``, ``"handout"`` or ``"draft"``.
        Settable."""
        return _VISIBILITY_BACK[self._data()["attrs"]["visibility"]]

    @visibility.setter
    def visibility(self, where: str) -> None:
        if where not in _VISIBILITY:
            raise ValueError(f"visibility is one of {', '.join(_VISIBILITY)}")
        self._act({"type": "ChangeSlides", "value": {"type": "Visibility", "value": _VISIBILITY[where]}})

    @property
    def notes(self) -> str:
        """The speaker's notes, as plain words. Settable."""
        return plain(self._data()["notes"])

    @notes.setter
    def notes(self, words: str) -> None:
        self._act({"type": "SetNotes", "value": runs(words)})

    @property
    def elements(self) -> list[Element]:
        """What is on the slide, the first at the back."""
        return [Element(self._presentation, self.id, found["id"]) for found in self._data()["elements"]]

    def placeholder(self, name: str) -> Element:
        """The text box that fills a placeholder of the slide's layout (``"title"``,
        ``"body"``…). Raises ``KeyError`` with the placeholders there are when none does."""
        known = []
        for element in self.elements:
            if element.placeholder == name:
                return element
            if element.placeholder:
                known.append(element.placeholder)
        raise KeyError(f"No box of this slide fills {name!r}; it has {', '.join(known) or 'none'}.")

    # --- editing ---------------------------------------------------------------------

    def add_text(self, words: str, x: float = 72, y: float = 72, width: float = 400, height: float = 60) -> Element:
        """Puts a box of text on the slide (a paragraph to a line of ``words``)."""
        made = self._insert({"type": "Text"}, Rect(x, y, width, height))
        made.text = words
        return made

    def add_picture(
        self,
        picture: str | os.PathLike[str] | bytes,
        name: str | None = None,
        x: float | None = None,
        y: float | None = None,
        width: float | None = None,
        height: float | None = None,
    ) -> Element:
        """Puts a picture on the slide: a file (copied into the presentation's folder unless
        it is there), or bytes with a ``name`` that ends as a picture does (``"decay.svg"``;
        a picture of that name is replaced). It is placed where the program puts a new
        picture, unless a place is given."""
        if isinstance(picture, (bytes, bytearray)):
            if not name or "." not in name:
                raise ValueError("Give the picture a name that ends as a picture does: 'decay.svg'.")
            source = self._presentation._put_picture(bytes(picture), name)
        else:
            source = self._presentation._take_picture(Path(picture))
        where = None
        if None not in (x, y, width, height):
            where = Rect(float(x or 0), float(y or 0), float(width or 0), float(height or 0))
        return self._insert({"type": "Picture", "value": {"source": source}}, where)

    def add_formula(self, source: str, x: float = 72, y: float = 72, width: float = 300, height: float = 80) -> Element:
        """Puts a formula (Typst math: ``"E = m c^2"``) on the slide."""
        return self._insert({"type": "Formula", "value": {"source": source}}, Rect(x, y, width, height))

    def duplicate(self) -> Slide:
        """Copies the slide; the copy follows it. Gives the copy."""
        before = self._presentation._slide_ids()
        self._act({"type": "Duplicate"})
        return self._presentation._new_slide(before)

    def move(self, to: int) -> None:
        """Moves the slide to a rank (from 0; past the end puts it last)."""
        self._act({"type": "MoveSlides", "value": {"to": to}})

    def remove(self) -> None:
        """Takes the slide away. A presentation keeps one slide at least."""
        self._act({"type": "Delete"})

    def _insert(self, what: dict[str, Any], where: Rect | None) -> Element:
        """Queues the insertion of an element and gives its handle."""
        presentation = self._presentation
        before = {element.id for element in self.elements}
        rect = None if where is None else {"x": where.x, "y": where.y, "width": where.width, "height": where.height}
        selection = {"type": "Elements", "value": {"container": {"type": "Slide", "value": self.id}, "elements": []}}
        presentation._act(selection, {"type": "InsertElement", "value": {"what": what, "rect": rect}})
        presentation._flush()
        new = [element for element in self.elements if element.id not in before]
        if not new:
            raise ElementGone("The program did not add the element.")
        return new[-1]

    def _act(self, command: dict[str, Any]) -> None:
        """Queues a command with this slide selected."""
        self._presentation._act({"type": "Slides", "value": [self.id]}, command)

    def __repr__(self) -> str:
        return f"<Slide #{self.id} {self.title!r}>"


def picture_bytes(data: bytes) -> str:
    """Bytes as the base64 the program takes pictures in."""
    return base64.b64encode(data).decode("ascii")
