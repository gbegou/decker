"""What a macro can ask for with :func:`decker.ask`: one class for each kind of answer.

Each takes a ``label`` first, and ``help``, a sentence shown under it.
"""

from __future__ import annotations

import os
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Callable, Iterable, Sequence


@dataclass(frozen=True)
class Field:
    """What every field has. Use one of the classes below."""

    label: str
    """What the field is called."""

    def _wire(self) -> dict[str, Any]:
        """The kind of the field, as the program has it."""
        raise NotImplementedError

    def _value(self, answer: Any) -> Any:
        """What the macro gets for the answer of the window."""
        return answer

    def _start(self) -> str | None:
        """The answer it starts with, as one types it in a terminal; ``None`` when there isn't one."""
        raise NotImplementedError

    def _read(self, typed: str) -> Any:
        """The answer typed in a terminal, as the window would give it. Raises ``ValueError`` with what to type."""
        return typed


@dataclass(frozen=True)
class Text(Field):
    """A line of text. You get a ``str``. ``optional=False`` insists on an answer."""

    value: str = ""
    help: str = ""
    optional: bool = True

    def _wire(self) -> dict[str, Any]:
        return {"type": "Text", "value": {"value": self.value, "may_be_empty": self.optional}}

    def _start(self) -> str | None:
        return self.value if self.value or self.optional else None

    def _read(self, typed: str) -> Any:
        if not typed and not self.optional:
            raise ValueError("Type something.")
        return typed


@dataclass(frozen=True)
class Number(Field):
    """A number, between ``least`` and ``most`` if you give them. You get a ``float``, or an ``int`` with
    ``whole=True``."""

    value: float | None = None
    help: str = ""
    least: float | None = None
    most: float | None = None
    whole: bool = False

    def _wire(self) -> dict[str, Any]:
        return {"type": "Number", "value": {"value": self.value, "least": self.least, "most": self.most, "whole": self.whole}}

    def _value(self, answer: Any) -> Any:
        return int(answer) if self.whole else float(answer)

    def _start(self) -> str | None:
        return None if self.value is None else f"{self.value:g}"

    def _read(self, typed: str) -> Any:
        number = float(typed.replace(",", "."))
        if self.whole and number != int(number):
            raise ValueError("Type a whole number.")
        if self.least is not None and number < self.least:
            raise ValueError(f"Type {self.least:g} or more.")
        if self.most is not None and number > self.most:
            raise ValueError(f"Type {self.most:g} or less.")
        return number


@dataclass(frozen=True)
class Check(Field):
    """Yes or no, as a check box. You get a ``bool``."""

    value: bool = False
    help: str = ""

    def _wire(self) -> dict[str, Any]:
        return {"type": "Check", "value": {"value": self.value}}

    def _start(self) -> str | None:
        return "yes" if self.value else "no"

    def _read(self, typed: str) -> Any:
        if typed.lower() not in ("yes", "y", "no", "n"):
            raise ValueError("Type yes or no.")
        return typed.lower().startswith("y")


@dataclass(frozen=True)
class Choice(Field):
    """One thing from a list. ``options`` can hold anything: you get back the one that was chosen, not its name.
    ``name`` and ``about`` are functions that say what to show for an option, and a smaller line under it."""

    options: Sequence[Any] = ()
    value: Any = None
    help: str = ""
    name: Callable[[Any], str] = str
    about: Callable[[Any], str] | None = None

    def _wire(self) -> dict[str, Any]:
        return _listed(self, [self.options.index(self.value)] if self.value in self.options else [0], several=False)

    def _value(self, answer: Any) -> Any:
        return self.options[answer[0]]

    def _start(self) -> str | None:
        return self.name(self.value) if self.value in self.options else None

    def _read(self, typed: str) -> Any:
        return [_rank(self, typed)]


@dataclass(frozen=True)
class Choices(Field):
    """Any number of things from a list. As with :class:`Choice`, but you get a list, in the order of ``options``.
    ``chosen`` are those checked at the start."""

    options: Sequence[Any] = ()
    chosen: Iterable[Any] = ()
    help: str = ""
    name: Callable[[Any], str] = str
    about: Callable[[Any], str] | None = None

    def _wire(self) -> dict[str, Any]:
        chosen = list(self.chosen)
        return _listed(self, [rank for rank, one in enumerate(self.options) if one in chosen], several=True)

    def _value(self, answer: Any) -> Any:
        return [self.options[rank] for rank in answer]

    def _start(self) -> str | None:
        chosen = list(self.chosen)
        return ", ".join(str(rank + 1) for rank, one in enumerate(self.options) if one in chosen)

    def _read(self, typed: str) -> Any:
        if typed == "all":
            return list(range(len(self.options)))
        return sorted({_rank(self, one.strip()) for one in typed.split(",") if one.strip()})


@dataclass(frozen=True)
class Document(Field):
    """A document. You get a ``Path``. With ``new=True``, it's one to make, and the person chooses where."""

    value: str | os.PathLike[str] = ""
    help: str = ""
    new: bool = False

    def _wire(self) -> dict[str, Any]:
        return {"type": "Path", "value": {"value": os.fspath(self.value), "of": "NewDocument" if self.new else "Document"}}

    def _value(self, answer: Any) -> Any:
        return Path(answer).expanduser()

    def _start(self) -> str | None:
        return os.fspath(self.value) or None


@dataclass(frozen=True)
class Folder(Field):
    """A folder. You get a ``Path``. It may not exist yet."""

    value: str | os.PathLike[str] = ""
    help: str = ""

    def _wire(self) -> dict[str, Any]:
        return {"type": "Path", "value": {"value": os.fspath(self.value), "of": "Folder"}}

    def _value(self, answer: Any) -> Any:
        return Path(answer).expanduser()

    def _start(self) -> str | None:
        return os.fspath(self.value) or None


def _listed(field: Choice | Choices, chosen: list[int], several: bool) -> dict[str, Any]:
    """A list to choose from, as the program has it."""
    if not field.options:
        raise ValueError(f"There is nothing to choose from in {field.label!r}.")
    options = [{"name": field.name(one), "about": field.about(one) if field.about else ""} for one in field.options]
    return {"type": "Choice", "value": {"options": options, "chosen": chosen, "several": several}}


def _rank(field: Choice | Choices, typed: str) -> int:
    """The rank of the option typed in a terminal: its name, or its number from 1."""
    names = [field.name(one) for one in field.options]
    if typed in names:
        return names.index(typed)
    if typed.isdecimal() and 1 <= int(typed) <= len(names):
        return int(typed) - 1
    raise ValueError(f"Type a number from 1 to {len(names)}.")


__all__ = ["Field", "Text", "Number", "Check", "Choice", "Choices", "Document", "Folder"]
