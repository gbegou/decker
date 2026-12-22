"""What a script adds to slides beyond text and pictures, and the builds of an element.

The kinds of element a slide takes (shapes, ready-made outlines, videos, Typst figures,
tables, the plan and the references) are asked of the program as Stage asks them
(``InsertElement``), so that a script's element is placed and drawn as one made by hand.

A build is a step of an element at a click (``AddStep``): it sets some of how the element
looks (opacity, place, turn, fill, colour of its text) and how it gets there. Each
function here checks what it is given before sending anything, and sends its commands in
one step of undo: if the program refuses one, everything it sent is undone.
"""

from __future__ import annotations

import re
from typing import Any

from ._text import runs

#: The shapes drawn by a kind of their own, by the words a script uses.
SHAPES = {"rectangle": "Rectangle", "ellipse": "Ellipse", "line": "Line", "arrow": "Arrow"}
#: The ready-made outlines, closed paths the program draws (`Polygon` of decker-slides).
POLYGONS = {
    "triangle": "Triangle",
    "diamond": "Diamond",
    "pentagon": "Pentagon",
    "hexagon": "Hexagon",
    "star": "Star",
    "callout": "Callout",
    "block arrow": "BlockArrow",
}
#: The paces of a build, by the words a script uses.
EASINGS = {"ease": "EaseInOut", "linear": "Linear", "ease in": "EaseIn", "ease out": "EaseOut"}


def shape_kind(kind: str) -> dict[str, Any]:
    """What to insert for a shape named ``kind`` (``"star"``, ``"arrow"``…)."""
    key = kind.lower().strip()
    if key in SHAPES:
        return {"type": "Shape", "value": SHAPES[key]}
    if key in POLYGONS:
        return {"type": "Polygon", "value": POLYGONS[key]}
    known = ", ".join([*SHAPES, *POLYGONS])
    raise ValueError(f"No shape is called {kind!r}; the shapes are {known}.")


def check_rows(rows: list[list[str]]) -> tuple[int, int]:
    """The size of a table of texts, checked: a list of rows, each of as many cells."""
    if not rows or not rows[0]:
        raise ValueError("A table needs a row of one cell at least.")
    width = len(rows[0])
    if any(len(row) != width for row in rows):
        raise ValueError(f"Every row of the table needs {width} cells, as the first has.")
    return len(rows), width


def filled(kind: dict[str, Any], rows: list[list[str]], header: bool) -> dict[str, Any]:
    """The kind of a new table (as the program made it, of the right size) with the texts
    of ``rows`` in its cells; the first row a header when ``header``."""
    table = kind["value"]["table"]
    table["rows"] = [[runs(str(cell)) for cell in row] for row in rows]
    table["header_rows"] = 1 if header and len(rows) > 1 else 0
    return kind


def color(value: str | tuple[int, int, int]) -> dict[str, int]:
    """A colour as the program takes one, from ``"#d03030"`` or ``(208, 48, 48)``."""
    if isinstance(value, str):
        found = re.fullmatch(r"#?([0-9a-fA-F]{2})([0-9a-fA-F]{2})([0-9a-fA-F]{2})", value.strip())
        if not found:
            raise ValueError(f"{value!r} is not a colour: write it '#d03030'.")
        red, green, blue = (int(part, 16) for part in found.groups())
    else:
        red, green, blue = value
    if not all(0 <= part <= 255 for part in (red, green, blue)):
        raise ValueError("Each part of a colour is from 0 to 255.")
    return {"red": int(red), "green": int(green), "blue": int(blue)}


def step(at: int, seconds: float, after: bool, easing: str, **changes: Any) -> dict[str, Any]:
    """A build at click ``at``, checked: what it changes, its length, when it starts."""
    if not isinstance(at, int) or at < 0:
        raise ValueError(f"A build happens at a click: 0 (as the slide comes in), 1, 2…, not {at!r}.")
    if seconds < 0:
        raise ValueError("A build takes no time or some seconds, not less.")
    if easing not in EASINGS:
        raise ValueError(f"No pace is called {easing!r}; the paces are {', '.join(EASINGS)}.")
    made = {"rect": None, "rotation": None, "opacity": None, "fill": None, "color": None}
    made.update(changes)
    return {
        "at": at,
        "changes": made,
        "duration": float(seconds),
        "delay": 0.0,
        "easing": EASINGS[easing],
        "trigger": "After" if after else "With",
        "order": 0,
    }


def hidden_at_start(steps: list[dict[str, Any]]) -> bool:
    """Whether an element's builds hide it as the slide comes in."""
    return any(one["at"] == 0 and one["changes"].get("opacity") == 0 for one in steps)


#: What an element can come by, one part a click, and the kinds that have such parts.
REVEALS = {
    "paragraphs": ("Paragraphs", ("text", "shape")),
    "rows": ("Rows", ("table",)),
    "columns": ("Columns", ("table",)),
    "steps": ("Steps", ("typst",)),
}


def reveal(by: str, start: int, steps: int | None, kind: str) -> dict[str, Any]:
    """How an element of a ``kind`` comes part by part (``SetReveal``), checked."""
    if by not in REVEALS:
        raise ValueError(f"An element comes by {', '.join(REVEALS)}, not by {by!r}.")
    name, kinds = REVEALS[by]
    if kind not in kinds:
        raise ValueError(f"A {kind} does not come by {by}: only a {' or a '.join(kinds)} does.")
    if not isinstance(start, int) or start < 0:
        raise ValueError(f"The first part comes at click 0, 1, 2…, not {start!r}.")
    if (by == "steps") != (steps is not None):
        raise ValueError("Say how many steps a Typst figure has, and only for one: steps=3.")
    if steps is None:
        return {"by": {"type": name}, "from": start}
    if not isinstance(steps, int) or steps < 1:
        raise ValueError(f"A figure has 1 step or more, not {steps!r}.")
    return {"by": {"type": name, "value": steps}, "from": start}
