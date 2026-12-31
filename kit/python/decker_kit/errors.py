"""What can go wrong when your script talks to decker.

Every error here is a ``DeckerError``, so ``except decker.DeckerError`` catches them all.
"""

from __future__ import annotations


class DeckerError(Exception):
    """Anything that goes wrong between the script and decker."""


class Refused(DeckerError):
    """decker refused, and says why: a command that doesn't apply, for example, or a file it can't read. The
    document is as it was before the call."""


class Abort(DeckerError):
    """Raise this to stop your script on purpose.

    In a ``with doc.step(...)`` block it undoes the step, like any exception. In a macro run from the app, the
    person sees your message without a traceback.
    """


class VersionMismatch(DeckerError):
    """The package and the program come from different versions of decker and can't work together. Install the same
    version of both."""


class ProgramNotFound(DeckerError):
    """The package can't find the ``decker`` program. Set ``DECKER_BIN`` to its path, or put it on your
    ``PATH``."""


class ConnectionLost(DeckerError):
    """The program stopped while your script was waiting for it."""


class StaleMatch(DeckerError):
    """You used a match from ``find`` after the document changed, so it no longer points to the right place. Search
    again."""


class BlockGone(DeckerError):
    """The block has been removed, or was never in this document."""
