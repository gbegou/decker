"""How a macro file is run by the app: ``python -m decker_kit._macro macro.py``.

The app starts this instead of the file itself, for three reasons. What a script queued and did
not read is sent when it ends. A ``decker.Abort`` ends the run quietly, with only its message
(exit code 3). Any other error shows the traceback of the macro's own lines, without the lines
of this runner. Everything else is as if the person had run ``python macro.py``: the macro's
folder is first on ``sys.path`` (so that ``from _helpers import ...`` works), ``__name__`` is
``"__main__"`` and ``sys.argv`` holds the file.
"""

from __future__ import annotations

import os
import runpy
import sys
import traceback
from types import TracebackType

from . import _attach
from ._words import say
from .errors import Abort

#: The exit code that says the macro stopped itself with ``decker.Abort``.
ABORTED = 3


def _own_lines(trace: TracebackType | None) -> TracebackType | None:
    """The traceback without its first lines that are the runner's and the standard library's."""
    skipped = {os.path.normcase(getattr(runpy, "__file__", "")), os.path.normcase(__file__)}

    def ours(frame_file: str) -> bool:
        """Whether a frame belongs to the runner: this file, or runpy (a frozen module in
        recent Pythons)."""
        return os.path.normcase(frame_file) in skipped or frame_file.startswith("<frozen runpy")

    while trace is not None and ours(trace.tb_frame.f_code.co_filename):
        trace = trace.tb_next
    return trace


def run(path: str) -> int:
    """Runs the macro in ``path``; gives the exit code."""
    sys.argv = [path]
    sys.path.insert(0, os.path.dirname(os.path.abspath(path)))
    try:
        runpy.run_path(path, run_name="__main__")
        _attach.flush()
    except Abort as stop:
        print(say(str(stop)) or "The macro stopped.", file=sys.stderr)
        return ABORTED
    except SystemExit as leaving:
        code = leaving.code
        if code in (None, 0):
            _attach.flush()
            return 0
        print(code if isinstance(code, str) else f"The macro ended with the code {code}.", file=sys.stderr)
        return 1
    except BaseException as error:  # a script's error is shown, whatever it is
        traceback.print_exception(type(error), error, _own_lines(error.__traceback__))
        if isinstance(error, ModuleNotFoundError) and error.name == "decker":
            print("The package is called decker_kit. Write: import decker_kit as decker", file=sys.stderr)
        return 1
    finally:
        _attach.leave()
    return 0


def main() -> None:
    """The entry point: one argument, the macro's file."""
    if len(sys.argv) != 2:
        print("usage: python -m decker_kit._macro macro.py", file=sys.stderr)
        sys.exit(2)
    sys.exit(run(sys.argv[1]))


if __name__ == "__main__":
    main()
