"""How :func:`decker.ask` gets its answers: from the Macros panel of the window that runs the macro, or from the
terminal when ``python -m decker_kit run`` does."""

from __future__ import annotations

import sys
from types import SimpleNamespace
from typing import Any

from . import _attach
from ._words import say
from .errors import Abort
from .fields import Choice, Choices, Field

#: The answers given on the command line (``--answer points=20``), by the name of the field.
given: dict[str, str] = {}


def ask(title: str, /, *field: Field, **fields: Field) -> Any:
    """Asks the person something in the Macros panel, and waits for the answer.

    With one field, you get its answer. With several, name them, and you get an object with the answers under
    those names::

        copies = decker.ask("Variants", fields.Number("How many", 2, least=1, whole=True))

        answers = decker.ask("Draw questions", tag=fields.Text("Tag"), points=fields.Number("Points", 20))
        print(answers.tag, answers.points)

    :mod:`decker_kit.fields` has the kinds of fields. If the person clicks **Cancel**, the macro ends there and its
    changes are undone. When you run the macro with ``python -m decker_kit run``, it asks in the terminal.
    """
    if bool(field) == bool(fields) or len(field) > 1:
        raise TypeError("Give one field, or several with their names.")
    asked = fields or {"answer": field[0]}
    document = _attach.attach()
    if getattr(document, "_attached", False):
        answers = _in_window(document, title, asked)
    else:
        answers = _in_terminal(title, asked)
    return SimpleNamespace(**answers) if fields else answers["answer"]


def _in_window(document: Any, title: str, asked: dict[str, Field]) -> dict[str, Any]:
    """Asks in the window. What the macro changed before is sent first, so that the person sees it."""
    document.flush()
    form = {
        "title": say(title),
        "fields": [{"label": say(one.label), "help": say(getattr(one, "help", "")), "kind": one._wire()} for one in asked.values()],
    }
    answers = document._call("AskPerson", form=form)["value"]
    if answers is None:
        raise Abort("Canceled.")
    return {name: one._value(answer["value"]) for (name, one), answer in zip(asked.items(), answers, strict=True)}


def _in_terminal(title: str, asked: dict[str, Field]) -> dict[str, Any]:
    """Takes the answers of the command line, and asks for the others in the terminal."""
    if any(name not in given for name in asked):
        print(title)
    return {name: _one(name, field) for name, field in asked.items()}


def _one(name: str, field: Field) -> Any:
    """The answer to a field: given, typed, or the one it starts with when nobody can type."""
    if name in given:
        try:
            return field._value(field._read(given[name]))
        except ValueError as error:
            raise Abort(f"--answer {name}: {error}") from error
    start = field._start()
    if not sys.stdin or not sys.stdin.isatty():
        return _unanswered(name, field, start)
    if isinstance(field, (Choice, Choices)):
        for number, option in enumerate(field.options, 1):
            print(f"  {number}. {field.name(option)}")
    while True:
        try:
            typed = input(f"{field.label}{f' [{start}]' if start else ''}: ").strip()
        except EOFError:
            # Nobody is there after all. On Windows the empty input a program gets when it is run by
            # another one (NUL) says it is a terminal, so isatty() above cannot be trusted alone.
            return _unanswered(name, field, start)
        if not typed and start is None:
            continue
        try:
            return field._value(field._read(typed or start or ""))
        except ValueError as error:
            print(error)


def _unanswered(name: str, field: Field, start: str | None) -> Any:
    """The answer when nobody can type: what the field starts with, and without that the macro stops."""
    if start is None:
        raise Abort(f"No answer for {field.label}. Add --answer {name}=…")
    return field._value(field._read(start))
