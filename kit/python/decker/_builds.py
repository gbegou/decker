"""What a script adds to slides beyond text and pictures, and the builds of an element.

The kinds of element a slide takes (shapes, ready-made outlines, videos, Typst figures,
tables, the outline and the references) are asked of the program as Stage asks them
(``InsertElement``), so that a script's element is placed and drawn as one made by hand.

A build is a step of an element at a click (``AddStep``): it sets some of how the element
looks (opacity, place, rotation, fill, color of its text) and how it gets there. Each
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
    raise ValueError(f"{kind!r} is not a shape. Use one of: {known}.")


def check_rows(rows: list[list[str]]) -> tuple[int, int]:
    """The size of a table of texts, checked: a list of rows, each of as many cells."""
    if not rows or not rows[0]:
        raise ValueError("A table needs at least one cell.")
    width = len(rows[0])
    if any(len(row) != width for row in rows):
        raise ValueError(f"Every row of the table needs {width} cells, like the first row.")
    return len(rows), width


def filled(kind: dict[str, Any], rows: list[list[str]], header: bool) -> dict[str, Any]:
    """The kind of a new table (as the program made it, of the right size) with the texts
    of ``rows`` in its cells; the first row a header when ``header``."""
    table = kind["value"]["table"]
    table["rows"] = [[runs(str(cell)) for cell in row] for row in rows]
    table["header_rows"] = 1 if header and len(rows) > 1 else 0
    return kind


#: The colors of a theme, by what they are for: what takes one follows the theme.
ROLES = ("text", "background", "accent", "quiet", "color1", "color2", "color3", "color4", "color5")


def color(value: str | tuple[int, int, int]) -> str | dict[str, int]:
    """A color as the program takes one, from ``"#d03030"``, ``(208, 48, 48)`` or the name of a
    color of the theme (``"accent"``, see :data:`ROLES`), which may be made lighter or darker by a
    percentage (``"accent+40"``, ``"accent-25"``)."""
    if isinstance(value, str) and re.fullmatch(rf"(?:{'|'.join(ROLES)})(?:[+-][1-9][0-9]?)?", value):
        return value
    if isinstance(value, str):
        found = re.fullmatch(r"#?([0-9a-fA-F]{2})([0-9a-fA-F]{2})([0-9a-fA-F]{2})", value.strip())
        if not found:
            raise ValueError(f"{value!r} is not a color. Write it like '#d03030', or use one of: {', '.join(ROLES)}.")
        red, green, blue = (int(part, 16) for part in found.groups())
    else:
        red, green, blue = value
    if not all(0 <= part <= 255 for part in (red, green, blue)):
        raise ValueError("Each part of a color must be from 0 to 255.")
    return {"red": int(red), "green": int(green), "blue": int(blue)}


def written(value: str | tuple[int, int, int]) -> str:
    """A color as ``presentation.toml`` has it, from what :func:`color` takes."""
    found = color(value)
    return found if isinstance(found, str) else "#{red:02x}{green:02x}{blue:02x}".format(**found)


def step(at: int, seconds: float, after: bool, easing: str, **changes: Any) -> dict[str, Any]:
    """A build at click ``at``, checked: what it changes, its length, when it starts."""
    if not isinstance(at, int) or at < 0:
        raise ValueError(f"{at!r} is not a click. Use 0 (when the slide appears), 1, 2…")
    if seconds < 0:
        raise ValueError("The duration of a build cannot be negative.")
    if easing not in EASINGS:
        raise ValueError(f"{easing!r} is not an easing. Use one of: {', '.join(EASINGS)}.")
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
        raise ValueError(f"{by!r} is not a way to reveal an element. Use one of: {', '.join(REVEALS)}.")
    name, kinds = REVEALS[by]
    if kind not in kinds:
        raise ValueError(f"Could not reveal a {kind} by {by}: only a {' or a '.join(kinds)} can.")
    if not isinstance(start, int) or start < 0:
        raise ValueError(f"{start!r} is not a click. Use 0, 1, 2…")
    if (by == "steps") != (steps is not None):
        raise ValueError("Give the number of steps for a Typst figure, and only for that: steps=3.")
    if steps is None:
        return {"by": {"type": name}, "from": start}
    if not isinstance(steps, int) or steps < 1:
        raise ValueError(f"{steps!r} is not a number of steps. Use 1 or more.")
    return {"by": {"type": name, "value": steps}, "from": start}
