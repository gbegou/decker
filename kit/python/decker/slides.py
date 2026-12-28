"""Slides and their elements, for scripts and macros.

A :class:`Slide` or an :class:`Element` is a handle, not a copy: each time you read from it, you get the
presentation as it is *now*. When you change one, you make an edit, as you would with the mouse in decker
Stage (see :class:`decker.Presentation`).
"""

from __future__ import annotations

import base64
import copy
import os
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import TYPE_CHECKING, Any

from . import _builds
from ._text import markdown_of, paragraphs_of, plain, runs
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
    """The slide or element has been removed, or was never in this presentation."""


@dataclass(frozen=True)
class Rect:
    """An element's position and size on its slide, in points from the left and the top."""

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
        """The element type: ``"text"``, ``"picture"``, ``"video"``, ``"shape"``, ``"table"``, ``"formula"``,
        ``"typst"``, ``"outline"`` or ``"group"``."""
        return str(self._data()["kind"]["type"]).lower()

    @property
    def name(self) -> str:
        """The name you gave it, or an empty text. You can set it."""
        return str(self._data()["attrs"]["name"])

    @name.setter
    def name(self, words: str) -> None:
        attrs = copy.deepcopy(self._data()["attrs"])
        attrs["name"] = words
        self._act({"type": "ChangeAttrs", "value": attrs})

    @property
    def placeholder(self) -> str | None:
        """Which of the layout's placeholders this box fills (``"title"``, ``"body"``…), or ``None`` if it doesn't
        fill one."""
        kind = self._data()["kind"]
        found = kind["value"].get("placeholder") if kind["type"] == "Text" else None
        return None if found is None else str(found)

    @property
    def source(self) -> str:
        """The picture or video file, with the path the presentation uses (``figures/decay.svg``)."""
        kind = self._data()["kind"]
        if kind["type"] == "Picture":
            return str(kind["value"]["picture"]["source"])
        if kind["type"] == "Video":
            return str(kind["value"]["source"])
        raise TypeError(f"A {kind['type'].lower()} has no file.")

    @property
    def rect(self) -> Rect:
        """The element's position and size. You can set it, with a ``Rect``."""
        found = self._data()["attrs"]["rect"]
        return Rect(found["x"], found["y"], found["width"], found["height"])

    @rect.setter
    def rect(self, where: Rect) -> None:
        attrs = copy.deepcopy(self._data()["attrs"])
        attrs["rect"] = {"x": where.x, "y": where.y, "width": where.width, "height": where.height}
        self._act({"type": "ChangeAttrs", "value": attrs})

    @property
    def text(self) -> str:
        """The text in a text box or a shape, one line per paragraph, or a formula's source. You can set it. The
        words are written as they are: for a formula, a citation or bold in a text, use :attr:`markdown`."""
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
        if kind["type"] in ("Text", "Shape"):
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
    def markdown(self) -> str:
        """The text in a text box or a shape as Markdown, one line per paragraph. You can set it:
        ``box.markdown = "The speed is $u$ [@knuth84].\\n- **First** point"``. A line that starts with ``-`` is a
        bullet, one that starts with ``1.`` is numbered, and two spaces before it make it one level deeper."""
        return markdown_of(self._texts())

    @markdown.setter
    def markdown(self, words: str) -> None:
        self.change(paragraphs=paragraphs_of(words, self._texts()))

    def _texts(self) -> list[dict[str, Any]]:
        """The paragraphs of a text box or a shape, as in ``presentation.toml``."""
        fields = self.fields
        if fields["type"] not in ("text", "shape"):
            raise TypeError(f"A {fields['type']} has no text.")
        return fields.get("paragraphs", [])  # type: ignore[no-any-return]

    @property
    def fields(self) -> dict[str, Any]:
        """Everything about the element, as a dict with the names used in ``presentation.toml``. Read only: use
        :meth:`change`."""
        return self._presentation._fields("Element", self.id)

    def change(self, **fields: Any) -> None:
        """Changes fields of the element, with the names used in ``presentation.toml``: ``box.change(rotation=10,
        locked=True)``. ``None`` gives a field its usual value again."""
        self._presentation._change("Element", self.id, fields)

    @property
    def fill(self) -> str | None:
        """The color inside a text box or a shape, or ``None``. You can set it to ``"#d03030"`` or a theme color:
        ``"accent"``, or ``"accent+40"`` for a lighter one."""
        found = self.fields.get("fill")
        return None if found is None else str(found)

    @fill.setter
    def fill(self, color: str | tuple[int, int, int] | None) -> None:
        self.change(fill=None if color is None else _builds.written(color))

    def outline(self, color: str | tuple[int, int, int] | None, width: float = 1.0, dash: str | None = None) -> None:
        """Draws a line around a text box or a shape, ``width`` points wide. ``dash`` is ``"dashed"`` or
        ``"dotted"``. ``None`` as the color removes the line."""
        if color is None:
            self.change(stroke=None)
            return
        line: dict[str, Any] = {"color": _builds.written(color), "width": float(width)}
        self.change(stroke=line if dash is None else {**line, "dash": dash})

    def replace_picture(self, picture: Any, name: str | None = None) -> None:
        """Shows another picture in the same place: a file, a matplotlib figure, or bytes with a ``name``. The
        builds, the caption and the credit's place stay. If the new picture has other proportions, it's fitted
        inside the old box."""
        if self.kind != "picture":
            raise TypeError(f"A {self.kind} has no picture.")
        self.change(source=self._presentation._picture_file(picture, name), crop=None)

    @property
    def alt(self) -> str:
        """The alt text for a picture or a formula, for people who can't see it. You can set it. If a formula has
        none, decker writes the words itself in a PDF."""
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
        """The caption and credit stored with this element's picture, wherever you use it (see
        :class:`decker.Picture`)."""
        if self.kind != "picture":
            raise TypeError(f"A {self.kind} has no picture.")
        return self._presentation.picture(self.source)

    @property
    def credit_place(self) -> str | None:
        """Where the picture credit is printed: ``"under"`` the picture, in the slide's ``"corner"``, in its
        ``"footer"``, or ``None`` for nowhere. You can set it."""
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
        """Removes the element from its slide."""
        self._act({"type": "Delete"})

    # --- builds ----------------------------------------------------------------------

    @property
    def steps(self) -> list[dict[str, Any]]:
        """The element's builds, as dicts with ``at`` (the click), ``changes``, ``duration``, ``delay``, ``easing``,
        ``trigger`` and ``order``. Read only: to add builds, use :meth:`appear`, :meth:`disappear`,
        :meth:`move_to` and :meth:`color_at`."""
        return copy.deepcopy(self._data()["attrs"]["steps"])  # type: ignore[no-any-return]

    def appear(self, at: int, seconds: float = 0.3, after: bool = False, easing: str = "ease") -> None:
        """Hides the element at first and fades it in at click ``at`` (from 1)."""
        if not isinstance(at, int) or at < 1:
            raise ValueError(f"{at!r} is not a click. Use 1, 2…")
        show = _builds.step(at, seconds, after, easing, opacity=1.0)
        with self._presentation.step("Appear"):
            if not _builds.hidden_at_start(self.steps):
                self._act({"type": "AddStep", "value": _builds.step(0, 0, False, "ease", opacity=0.0)})
            self._act({"type": "AddStep", "value": show})

    def disappear(self, at: int, seconds: float = 0.3, after: bool = False, easing: str = "ease") -> None:
        """Fades the element out at click ``at``."""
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
        """Moves the element at click ``at``. Anything you leave out stays as it is. ``rotation`` also turns it to
        that angle, in degrees."""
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
        """Changes the text color at click ``at``, to emphasize something. Pass ``fill`` to change the fill instead,
        and ``back_at`` to return to the original color at a later click.

        ``color`` is ``"#d03030"``, ``(208, 48, 48)``, or a theme color by name: ``"accent"``, ``"quiet"``,
        ``"text"``, ``"background"``, or ``"color1"`` to ``"color5"``."""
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
        """How the element appears part by part, as a dict with ``by`` and ``from``, or ``None`` if it appears all at
        once. Read only: use :meth:`reveal` to change it."""
        return copy.deepcopy(self._data()["attrs"]["reveal"])  # type: ignore[no-any-return]

    def reveal(
        self, by: str | None, start: int = 1, steps: int | None = None, clicks: Sequence[int] | None = None
    ) -> None:
        """Shows the element part by part, one part per click, starting at click ``start``. With 0, the first part is
        there from the beginning.

        Text appears by ``"paragraphs"``, tables by ``"rows"`` or ``"columns"``, and Typst figures by ``"steps"``.
        For those, say how many ``steps`` there are; the Typst code finds the current one in the variable
        ``step``. ``None`` shows everything at once again.

        With ``clicks``, you choose the click for each paragraph: ``clicks=[0, 1, 1, 3]`` shows the first one with
        the slide, the next two together, and the last one two clicks later."""
        if clicks is not None and by != "paragraphs":
            raise ValueError("Only paragraphs can have clicks of their own.")
        if by is None:
            self._act({"type": "SetReveal", "value": None})
            return
        made = _builds.reveal(by, start, steps, self.kind)
        with self._presentation.step("Reveal"):
            self._act({"type": "SetReveal", "value": made})
            if clicks is not None:
                self._act({"type": "SetRevealClicks", "value": list(clicks)})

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
    """A slide in the presentation."""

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
        """The slide's position, counting from 0."""
        return self._presentation._slide_ids().index(self.id)

    @property
    def name(self) -> str:
        """The name you gave it, or an empty text. You can set it."""
        return str(self._data()["attrs"]["name"])

    @name.setter
    def name(self, words: str) -> None:
        self._act({"type": "ChangeSlides", "value": {"type": "Name", "value": words}})

    @property
    def title(self) -> str:
        """The slide's name if it has one, otherwise the text in its title box, or ``""``."""
        if self.name:
            return self.name
        for element in self.elements:
            if element.placeholder == "title":
                return element.text.replace("\n", " ")
        return ""

    @property
    def layout(self) -> str | None:
        """The slide's layout. You can set it to any name in ``presentation.layouts``. Its boxes then move to where the
        new layout wants them, except any you've moved yourself. Setting the same layout again puts them all
        back."""
        found = self._data()["attrs"]["layout"]
        return None if found is None else str(found)

    @layout.setter
    def layout(self, name: str | None) -> None:
        self._act({"type": "UseLayout", "value": name})

    @property
    def section(self) -> str | None:
        """The section that starts at this slide, or ``None``. You can set it."""
        found = self._data()["attrs"]["section"]
        return None if found is None else str(found)

    @section.setter
    def section(self, name: str | None) -> None:
        self._act({"type": "ChangeSlides", "value": {"type": "Section", "value": name}})

    @property
    def visibility(self) -> str:
        """Where the slide is shown: ``"everywhere"``, ``"talk"``, ``"handout"`` or ``"draft"``. You can set it."""
        return _VISIBILITY_BACK[self._data()["attrs"]["visibility"]]

    @visibility.setter
    def visibility(self, where: str) -> None:
        if where not in _VISIBILITY:
            raise ValueError(f"visibility must be one of: {', '.join(_VISIBILITY)}")
        self._act({"type": "ChangeSlides", "value": {"type": "Visibility", "value": _VISIBILITY[where]}})

    @property
    def fields(self) -> dict[str, Any]:
        """Everything about the slide except its elements, as a dict with the names used in ``presentation.toml``.
        Read only: use :meth:`change`."""
        return self._presentation._fields("Slide", self.id)

    def change(self, **fields: Any) -> None:
        """Changes fields of the slide, with the names used in ``presentation.toml``:
        ``slide.change(background="accent")``. ``None`` gives a field its usual value again."""
        self._presentation._change("Slide", self.id, fields)

    @property
    def notes(self) -> str:
        """The speaker notes, as plain text. You can set them."""
        return plain(self._data()["notes"])

    @notes.setter
    def notes(self, words: str) -> None:
        self._act({"type": "SetNotes", "value": runs(words)})

    @property
    def elements(self) -> list[Element]:
        """Everything on the slide, from back to front."""
        return [Element(self._presentation, self.id, found["id"]) for found in self._data()["elements"]]

    def placeholder(self, name: str) -> Element:
        """The text box that fills one of the layout's placeholders (``"title"``, ``"body"``…). Raises ``KeyError``,
        with the names you can use, if there isn't one."""
        known = []
        for element in self.elements:
            if element.placeholder == name:
                return element
            if element.placeholder:
                known.append(element.placeholder)
        raise KeyError(f"The slide has no placeholder {name!r}. It has: {', '.join(known) or 'none'}.")

    # --- editing ---------------------------------------------------------------------

    def add_text(
        self, words: str, x: float = 72, y: float = 72, width: float = 400, height: float = 60, *, markdown: bool = False
    ) -> Element:
        """Adds a text box. Each line in ``words`` becomes a paragraph. With ``markdown=True``, ``words`` can hold
        formulas, citations, bold and bullets (see :attr:`Element.markdown`)."""
        with self._presentation.step("Text"):
            made = self._insert({"type": "Text"}, Rect(x, y, width, height))
            if markdown:
                made.markdown = words
            else:
                made.text = words
        return made

    def add_picture(
        self,
        picture: Any,
        name: str | None = None,
        x: float | None = None,
        y: float | None = None,
        width: float | None = None,
        height: float | None = None,
    ) -> Element:
        """Adds a picture: a file, a matplotlib figure, or bytes with a ``name`` that has the right ending
        (``"decay.svg"``). decker copies a file into the presentation's folder unless it's already there, and
        replaces a picture that has the same name as your bytes or your figure. If you don't give a position,
        decker chooses one."""
        source = self._presentation._picture_file(picture, name)
        where = None
        if None not in (x, y, width, height):
            where = Rect(float(x or 0), float(y or 0), float(width or 0), float(height or 0))
        return self._insert({"type": "Picture", "value": {"source": source}}, where)

    def add_formula(self, source: str, x: float = 72, y: float = 72, width: float = 300, height: float = 80) -> Element:
        """Adds a formula in Typst math: ``"E = m c^2"``."""
        return self._insert({"type": "Formula", "value": {"source": source}}, Rect(x, y, width, height))

    def add_math(self, source: str, x: float = 72, y: float = 72, width: float = 300, height: float = 80) -> Element:
        """The same as :meth:`add_formula`."""
        return self.add_formula(source, x, y, width, height)

    def add_shape(
        self,
        kind: str,
        x: float | None = None,
        y: float | None = None,
        width: float | None = None,
        height: float | None = None,
        *,
        text: str = "",
        fill: str | tuple[int, int, int] | None = None,
    ) -> Element:
        """Adds a shape: ``"rectangle"``, ``"ellipse"``, ``"line"``, ``"arrow"``, ``"triangle"``, ``"diamond"``,
        ``"pentagon"``, ``"hexagon"``, ``"star"``, ``"callout"`` or ``"block arrow"``. If you don't give a position,
        decker chooses one. ``text`` is Markdown written inside it, and ``fill`` its color."""
        with self._presentation.step("Shape"):
            made = self._insert(_builds.shape_kind(kind), _place(x, y, width, height))
            if text:
                made.markdown = text
            if fill is not None:
                made.fill = fill
        return made

    def add_image(self, picture: str | os.PathLike[str] | bytes, name: str | None = None, **place: float) -> Element:
        """The same as :meth:`add_picture`."""
        return self.add_picture(picture, name, **place)

    def add_video(self, video: str | os.PathLike[str], x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Adds a video or an animated GIF. decker copies it into the presentation's folder unless it's already there.
        In decker Talk, it plays when the slide appears."""
        path = Path(video)
        if not path.is_file():
            raise FileNotFoundError(f"Could not find the video {path}.")
        source = self._presentation._take_picture(path)
        return self._insert({"type": "Video", "value": {"source": source}}, _place(x, y, width, height))

    def add_figure(self, source: str, x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Adds Typst code, like Insert › Typst drawing: a CeTZ drawing, a cetz-plot plot or any other figure. The
        code can use ``step``, the current click, and the theme colors, such as ``theme.accent``."""
        return self._insert({"type": "Typst", "value": {"source": source}}, _place(x, y, width, height))

    def add_table(self, rows: list[list[str]], header: bool = True, x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Adds a table from a list of rows, which must all have the same number of cells. The first row is a header
        unless you pass ``header=False``."""
        count, columns = _builds.check_rows(rows)
        with self._presentation.step("Table"):
            made = self._insert({"type": "Table", "value": {"rows": count, "columns": columns}}, _place(x, y, width, height))
            made._act({"type": "ChangeElement", "value": _builds.filled(copy.deepcopy(made._data()["kind"]), rows, header)})
        return made

    def add_outline(self, x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Adds the presentation outline: its sections, with the current one highlighted."""
        return self._insert({"type": "Outline"}, _place(x, y, width, height))

    def add_references(self, x: float | None = None, y: float | None = None, width: float | None = None, height: float | None = None) -> Element:
        """Adds a list of all the entries cited in the presentation."""
        return self._insert({"type": "References"}, _place(x, y, width, height))

    def duplicate(self) -> Slide:
        """Copies the slide and puts the copy right after it. Returns the copy."""
        before = self._presentation._slide_ids()
        self._act({"type": "Duplicate"})
        return self._presentation._new_slide(before)

    def move(self, to: int) -> None:
        """Moves the slide to this position, counting from 0. Any number past the end puts it last."""
        self._act({"type": "MoveSlides", "value": {"to": to}})

    def remove(self) -> None:
        """Deletes the slide. A presentation always keeps at least one."""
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
    """Bytes as base64, the form in which the program takes pictures."""
    return base64.b64encode(data).decode("ascii")


class SlideMatch:
    """A piece of text found by :meth:`decker.Presentation.find`.

    Use it right away: once the presentation changes, the words may have moved.
    """

    def __init__(self, presentation: Presentation, span: dict[str, Any]) -> None:
        self._presentation = presentation
        self._span = span
        self.slide = Slide(presentation, span["slide"])
        """The slide it is on."""
        site = span["site"]
        self.element = Element(presentation, span["slide"], site["value"]["element"]) if site["type"] == "Element" else None
        """The element it is in, or ``None`` in the speaker notes."""

    def replace(self, words: str) -> None:
        """Replaces the text it found."""
        self._presentation._run_whole({"type": "ReplaceFound", "value": {"span": self._span, "with": words}})

    def __repr__(self) -> str:
        return f"<SlideMatch on {self.slide!r}>"
