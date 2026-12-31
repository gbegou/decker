"""``python -m decker_kit``: run a macro without the app.

    python -m decker_kit run macro.py folder [--dry-run] [--answer name=value]

Opens the document or presentation in ``folder``, runs the macro on it as if it were the one
open in a window (``decker.current()`` gives it), and saves it, unless ``--dry-run``.
What the macro asks (``decker.ask``) is asked in the terminal, but for what ``--answer`` gives.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from . import _ask, _attach, _macro, open as open_folder
from .errors import DeckerError


def main(argv: list[str] | None = None) -> int:
    """Runs the command; gives the exit code."""
    parser = argparse.ArgumentParser(prog="python -m decker_kit", description="Run decker macros from a terminal.")
    commands = parser.add_subparsers(dest="command", required=True)
    run = commands.add_parser("run", help="run a macro on a document or presentation")
    run.add_argument("macro", help="macro file (.py)")
    run.add_argument("folder", help="document or presentation: a .dkw or .dks file, or a folder")
    run.add_argument("--dry-run", action="store_true", help="do not save the changes of the macro")
    run.add_argument("--answer", action="append", default=[], metavar="NAME=VALUE", help="answer to a field the macro asks for")
    arguments = parser.parse_args(argv)
    if wrong := [one for one in arguments.answer if "=" not in one]:
        parser.error(f"--answer {wrong[0]}: write it as name=value")
    _ask.given.update(one.split("=", 1) for one in arguments.answer)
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
