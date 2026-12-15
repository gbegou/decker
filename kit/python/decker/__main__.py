"""``python -m decker``: run a macro without the app.

    python -m decker run macro.py folder [--dry-run]

Opens the document or presentation in ``folder``, runs the macro on it as if it were the one
open in a window (``decker.current()`` gives it), and saves it, unless ``--dry-run``.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from . import _attach, _macro, open as open_folder
from .errors import DeckerError


def main(argv: list[str] | None = None) -> int:
    """Runs the command; gives the exit code."""
    parser = argparse.ArgumentParser(prog="python -m decker", description="Run decker macros from a terminal.")
    commands = parser.add_subparsers(dest="command", required=True)
    run = commands.add_parser("run", help="run a macro on a document or presentation")
    run.add_argument("macro", help="the macro's .py file")
    run.add_argument("folder", help="the .dkw or .dks file, or the folder, of the document or presentation")
    run.add_argument("--dry-run", action="store_true", help="do not save what the macro changed")
    arguments = parser.parse_args(argv)
    try:
        thing = open_folder(Path(arguments.folder))
    except DeckerError as error:
        print(error, file=sys.stderr)
        return 1
    try:
        _attach.provide(thing)
        code = _macro.run(arguments.macro)
        if code == 0 and not arguments.dry_run:
            thing.save()
        return code
    finally:
        thing.close()


if __name__ == "__main__":
    sys.exit(main())
