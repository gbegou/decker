"""What can go wrong when a script talks to decker, one class for each way.

All of them are ``DeckerError``, so ``except decker.DeckerError`` catches any.
"""

from __future__ import annotations


class DeckerError(Exception):
    """Anything that goes wrong between the script and decker."""


class Refused(DeckerError):
    """The program said no, with a sentence for a person: a command that does not apply,
    a file that cannot be read. The document is as it was before the call."""


class Abort(DeckerError):
    """Raised by a script to stop on purpose.

    In a ``with doc.step(...)`` block, the step is undone, as for any exception. A macro
    run from the app shows the message without a traceback.
    """


class VersionMismatch(DeckerError):
    """The package and the program do not speak the same messages: they come from
    different versions of decker. Install the same version of both."""


class ProgramNotFound(DeckerError):
    """The ``decker`` program is not where the package looks for it. Set ``DECKER_BIN``
    to its path, or put it on ``PATH``."""


class ConnectionLost(DeckerError):
    """The program ended while the script was waiting for it."""


class StaleMatch(DeckerError):
    """A match from ``find`` was used after the document changed: its places mean nothing
    any more. Search again."""


class BlockGone(DeckerError):
    """The block was removed (or never was in this document)."""
