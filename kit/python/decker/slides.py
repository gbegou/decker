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

from . import _builds
from ._text import plain, runs
from .errors import DeckerError

if TYPE_CHECKING:
    from .pictures import Picture
    from .presentation import Presentation

#: What the program calls where a slide is shown, by the words a script uses.
_VISIBILITY = {"everywhere": "Everywhere", "talk": "TalkOnly", "handout": "HandoutOnly", "draft": "Draft"}
_VISIBILITY_BACK = {value: key for key, value in _VISIBILITY.items()}

#: What the program calls where a credit is printed, by the words a script uses.
_CREDIT_PLACES = {"under": "Under", "corner": "Corner", "footer": "Footer", None: "Hidden"}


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
        raise ElementGone(f"The element #{self.id} is no longer on the slide.")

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
            model = old[0] if old else {"text": [], "align": None, "bullet": None, "numbers": None, "start": None, "mark": None, "rtl": None, "size": None, "font": None}
            value["body"]["paragraphs"] = [{**model, "text": runs(line)} for line in words.split("\n")]
        elif kind["type"] in ("Formula", "Typst"):
            value["source"] = words
        else:
            raise TypeError(f"Could not set the text of a {kind['type'].lower()}: scripts do not support it.")
        self._act({"type": "ChangeElement", "value": kind})

    @property
    def alt(self) -> str:
        """What a picture shows, or what a formula says, for people who do not see it. Settable. A
        formula without any has the words decker makes from it in a PDF."""
        return str(self._described(self._data()["kind"])["alt"])

    @alt.setter
    def alt(self, words: str) -> None:
        kind = copy.deepcopy(self._data()["kind"])
        self._described(kind)["alt"] = words
        self._act({"type": "ChangeElement", "value": kind})

    @staticmethod
    def _described(kind: dict[str, Any]) -> dict[str, Any]:
        """The part of an element that holds its description."""
        if kind["type"] == "Picture":
            return kind["value"]["picture"]  # type: ignore[no-any-return]
        if kind["type"] == "Formula":
            return kind["value"]  # type: ignore[no-any-return]
        raise TypeError(f"A {kind['type'].lower()} has no description.")

    @property
    def picture(self) -> Picture:
        """What is known of the picture of a picture element wherever it is used: its caption,
        its credit (see :class:`decker.Picture`)."""
        if self.kind != "picture":
            raise TypeError(f"A {self.kind} has no picture.")
        return self._presentation.picture(self.source)

    @property
    def credit_place(self) -> str | None:
        """Where the credit of a picture is printed: ``"under"`` it, in the ``"corner"`` of the
        slide, in its ``"footer"``, or ``None`` for nowhere. Settable."""
        place = self._described(self._data()["kind"]).get("credit", "Hidden")
        return None if place == "Hidden" else str(place).lower()

    @credit_place.setter
    def credit_place(self, place: str | None) -> None:
        if place not in _CREDIT_PLACES:
            raise ValueError(f"{place!r} is not a place for a credit. Use \"under\", \"corner\", \"footer\" or None.")
        kind = copy.deepcopy(self._data()["kind"])
        if kind["type"] != "Picture":
            raise TypeError(f"A {self.kind} has no credit.")
        kind["value"]["picture"]["credit"] = _CREDIT_PLACES[place]
        self._act({"type": "ChangeElement", "value": kind})

    def remove(self) -> None:
        """Takes the element off its slide."""
        self._act({"type": "Delete"})

    # --- builds ----------------------------------------------------------------------

    @property
    def steps(self) -> list[dict[str, Any]]:
        """Its builds, as the program holds them: ``at`` (the click), ``changes``,
        ``duration``, ``delay``, ``easing``, ``trigger``, ``order``. Read only; use
        :meth:`appear`, :meth:`disappear`, :meth:`move_to`, :meth:`color_at`."""
        return copy.deepcopy(self._data()["attrs"]["steps"])  # type: ignore[no-any-return]

    def appear(self, at: int, seconds: float = 0.3, after: bool = False, easing: str = "ease") -> None:
        """Hidden as the slide comes in, it fades in at click ``at`` (from 1)."""
        if not isinstance(at, int) or at < 1:
            raise ValueError(f"{at!r} is not a click. Use 1, 2…")
        show = _builds.step(at, seconds, after, easing, opacity=1.0)
        with self._presentation.step("Appear"):
            if not _builds.hidden_at_start(self.steps):
                self._act({"type": "AddStep", "value": _builds.step(0, 0, False, "ease", opacity=0.0)})
            self._act({"type": "AddStep", "value": show})

    def disappear(self, at: int, seconds: float = 0.3, after: bool = False, easing: str = "ease") -> None:
        """Fades out at click ``at``."""
        self._add_step(_builds.step(at, seconds, after, easing, opacity=0.0))

    def move_to(
        self,
        at: int,
        x: float | None = None,
        y: float | None = None,
        width: float | None = None,
        height: float | None = None,
        rotation: float | None = None,
        seconds: float = 0.6,
        after: bool = False,
        easing: str = "ease",
    ) -> None:
        """Goes, at click ``at``, to a place (what is not given stays as it is then) and,
        with ``rotation``, to an angle in degrees."""
        if (x, y, width, height, rotation) == (None, None, None, None, None):
            raise ValueError("Give at least one of x, y, width, height or rotation.")
        now = self.rect
        for step in self.steps:
            if step["at"] <= at and step["changes"].get("rect"):
                found = step["changes"]["rect"]
                now = Rect(found["x"], found["y"], found["width"], found["height"])
        place = Rect(now.x if x is None else x, now.y if y is None else y, now.width if width is None else width, now.height if height is None else height)
        if place.width < 0 or place.height < 0:
            raise ValueError("The width and the height cannot be negative.")
        moved = None if place == now else {"x": place.x, "y": place.y, "width": place.width, "height": place.height}
        self._add_step(_builds.step(at, seconds, after, easing, rect=moved, rotation=rotation))

    def color_at(
        self,
        at: int,
        color: str | tuple[int, int, int],
        fill: bool = False,
        back_at: int | None = None,
        seconds: float = 0.3,
    ) -> None:
        """Its text (or, with ``fill``, its fill) takes a color at click ``at``, the emphasis
        of a slide; with ``back_at``, it takes its own color back at that later click.

        ``color`` is ``"#d03030"``, ``(208, 48, 48)``, or a color of the theme by its name:
        ``"accent"``, ``"quiet"``, ``"text"``, ``"background"``, ``"color1"`` to ``"color5"``."""
        made = _builds.color(color)
        if back_at is not None and back_at <= at:
            raise ValueError("The click where the color ends must come after the click where it starts.")
        key = "fill" if fill else "color"
        with self._presentation.step("Color"):
            self._add_step(_builds.step(at, seconds, False, "ease", **{key: made}))
            if back_at is not None:
                own = self._own_color(fill)
                self._add_step(_builds.step(back_at, seconds, False, "ease", **{key: own}))

    @property
    def revealed(self) -> dict[str, Any] | None:
        """How it comes part by part, as the program holds it (``by``, ``from``); ``None``
        when it comes whole. Read only; use :meth:`reveal`."""
        return copy.deepcopy(self._data()["attrs"]["reveal"])  # type: ignore[no-any-return]

    def reveal(self, by: str | None, start: int = 1, steps: int | None = None) -> None:
        """Comes part by part, one part a click, the first at click ``start`` (0: there when
        the slide comes in): a text by ``"paragraphs"``, a table by ``"rows"`` or
        ``"columns"``, a Typst figure by ``"steps"`` (how many: ``steps``; its markup reads
        the step it is at in the variable ``step``). ``None`` makes it come whole."""
        if by is None:
            self._act({"type": "SetReveal", "value": None})
            return
        made = _builds.reveal(by, start, steps, self.kind)
        self._act({"type": "SetReveal", "value": made})

    def _own_color(self, fill: bool) -> str | dict[str, int]:
        """The color an element has of itself (the theme's, for one that has none)."""
        value = self._data()["kind"].get("value") or {}
        found = value.get("fill") if fill else value.get("color")
        if isinstance(found, str):
            return found
        if isinstance(found, dict) and {"red", "green", "blue"} <= set(found):
            return {"red": found["red"], "green": found["green"], "blue": found["blue"]}
        return "background" if fill else "text"

    def _add_step(self, step: dict[str, Any]) -> None:
        """Queues one build; it is sent with the next read or at the end of the step."""
        self._act({"type": "AddStep", "value": step})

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
        """The layout it uses. Settable (a name from ``presentation.layouts``): its boxes go to
        their new places, except those that were moved; the layout it has, set again, puts them all back."""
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
            raise ValueError(f"visibility must be one of: {', '.join(_VISIBILITY)}")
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
        raise KeyError(f"The slide has no placeholder {name!r}. It has: {', '.join(known) or 'none'}.")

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
                raise ValueError("Give the picture a file name with an extension, such as 'decay.svg'.")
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

    def add_math(self, source: str, x: float = 72, y: float = 72, width: float = 300, height: float = 80) -> Element:
        """The same as :meth:`add_formula`: a formula in Typst math."""
        return self.add_formula(source, x, y, width, height)

    def add_shape(self, kind: str, x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Puts a shape on the slide: ``"rectangle"``, ``"ellipse"``, ``"line"``, ``"arrow"``,
        or a ready-made outline (``"triangle"``, ``"diamond"``, ``"pentagon"``, ``"hexagon"``,
        ``"star"``, ``"callout"``, ``"block arrow"``). Placed where Stage puts one unless
        a place is given."""
        return self._insert(_builds.shape_kind(kind), _place(x, y, width, height))

    def add_image(self, picture: str | os.PathLike[str] | bytes, name: str | None = None, **place: float) -> Element:
        """The same as :meth:`add_picture`."""
        return self.add_picture(picture, name, **place)

    def add_video(self, video: str | os.PathLike[str], x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Puts a video (or an animated GIF) on the slide, copied into the presentation's
        folder unless it is there. It plays when the slide is shown, in decker Talk."""
        path = Path(video)
        if not path.is_file():
            raise FileNotFoundError(f"Could not find the video {path}.")
        source = self._presentation._take_picture(path)
        return self._insert({"type": "Video", "value": {"source": source}}, _place(x, y, width, height))

    def add_figure(self, source: str, x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Puts Typst markup on the slide, as Insert › Typst drawing does: a CeTZ drawing, a
        plot of cetz-plot, any figure. Its markup can read ``step``, the click shown, and
        the colors of the theme: ``theme.accent``."""
        return self._insert({"type": "Typst", "value": {"source": source}}, _place(x, y, width, height))

    def add_table(self, rows: list[list[str]], header: bool = True, x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Puts a table of texts on the slide: a list of rows, each of as many cells; the
        first row is a header unless ``header`` is false."""
        count, columns = _builds.check_rows(rows)
        with self._presentation.step("Table"):
            made = self._insert({"type": "Table", "value": {"rows": count, "columns": columns}}, _place(x, y, width, height))
            made._act({"type": "ChangeElement", "value": _builds.filled(copy.deepcopy(made._data()["kind"]), rows, header)})
        return made

    def add_outline(self, x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Puts the outline of the presentation (its sections, the current one marked) on the slide."""
        return self._insert({"type": "Outline"}, _place(x, y, width, height))

    def add_references(self, x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Puts the list of the entries cited in the presentation on the slide."""
        return self._insert({"type": "References"}, _place(x, y, width, height))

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
            raise ElementGone("Could not add the element.")
        return new[-1]

    def _act(self, command: dict[str, Any]) -> None:
        """Queues a command with this slide selected."""
        self._presentation._act({"type": "Slides", "value": [self.id]}, command)

    def __repr__(self) -> str:
        return f"<Slide #{self.id} {self.title!r}>"


def _place(x: float | None, y: float | None, width: float | None, height: float | None) -> Rect | None:
    """A place when all four numbers are given; ``None`` (where the program puts one) when none is."""
    given = [value is not None for value in (x, y, width, height)]
    if not any(given):
        return None
    if not all(given):
        raise ValueError("Give x, y, width and height together, or none of them.")
    return Rect(float(x or 0), float(y or 0), float(width or 0), float(height or 0))


def picture_bytes(data: bytes) -> str:
    """Bytes as the base64 the program takes pictures in."""
    return base64.b64encode(data).decode("ascii")
