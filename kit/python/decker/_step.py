"""The context manager behind ``doc.step(...)`` and ``pres.step(...)``: a block of changes
that is one step of undo, undone whole if the block raises.

A document and a presentation both have it, so it is written once against what they share.
"""

from __future__ import annotations

from types import TracebackType
from typing import Any, Protocol

from .errors import DeckerError


class Steppable(Protocol):
    """What a step needs of the thing it groups changes of."""

    _step_depth: int
    _pending: list[dict[str, Any]]

    def _call(self, kind: str, **fields: Any) -> dict[str, Any]:
        """Sends a call about this document and waits for the reply."""
        ...

    def _flush(self) -> None:
        """Sends the changes that are queued."""
        ...

    def _invalidate(self) -> None:
        """Forgets what was read, so that the next question is asked again."""
        ...


class Step:
    """The context manager of ``step``.

    Steps may be nested (a function with a step of its own, called inside another): only the
    outermost one is a step for the program, which is what ``_step_depth`` counts.
    """

    def __init__(self, owner: Steppable, name: str) -> None:
        self._owner = owner
        self._name = name

    def __enter__(self) -> Any:
        owner = self._owner
        owner._flush()
        if owner._step_depth == 0:
            owner._call("BeginStep", name=self._name)
        owner._step_depth += 1
        return owner

    def __exit__(self, kind: type[BaseException] | None, error: BaseException | None, trace: TracebackType | None) -> None:
        owner = self._owner
        keep = kind is None
        refused: DeckerError | None = None
        if keep:
            try:
                owner._flush()
            except DeckerError as failure:
                keep, refused = False, failure
        else:
            # What was queued and never sent is dropped with the step.
            owner._pending.clear()
        owner._step_depth -= 1
        if owner._step_depth == 0:
            owner._call("EndStep", keep=keep)
            owner._invalidate()
        if refused is not None:
            raise refused
