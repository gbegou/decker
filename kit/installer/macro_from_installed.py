r"""Runs one macro through the installed `decker host`, to see which Python package it imports.

Usage: python3 macro_from_installed.py <decker program> <installed package folder> [--own]

The program is the installed `decker` (`<prefix>/usr/bin/decker` on Linux,
`%LOCALAPPDATA%\Programs\decker\decker.exe` on Windows), the package folder the installed
`decker_kit` Python package (`<prefix>/usr/lib/decker/python/decker_kit`, `...\decker\python\decker_kit`).
The macro prints where `decker_kit` was imported from; it must be the installed package, not the
source checkout. This is the lookup the apps use too (decker-host/src/macros/python.rs).
The macro runs with the Python that runs this script: in CI on Windows, that of the active conda
environment, as on the owner's computer. With --own nothing is chosen and no Python is on the PATH: the
macro must run on decker's own, unpacked from the file the installer carries. The settings are those of
nobody, in a new folder. Plain Python, so it runs on Linux and Windows alike.
"""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

program, package = sys.argv[1], sys.argv[2]
folder = Path(tempfile.mkdtemp(prefix="decker-macro-"))
(folder / "document.md").write_text("# Tank\n\nThree words here.\n", encoding="utf-8")
macro = folder / "where.py"
macro.write_text("import decker_kit as decker\nimport sys, ssl\nprint('IMPORTED-FROM', decker.__file__)\nprint('RAN-ON', sys.executable)\n", encoding="utf-8")

own = "--own" in sys.argv
settings = Path(tempfile.mkdtemp(prefix="decker-settings-"))
environment = {**os.environ, "DECKER_SETTINGS_FOLDER": str(settings)}
if own:
    environment["PATH"] = str(folder)
    for name in ("CONDA_PREFIX", "CONDA_PYTHON_EXE", "DECKER_PYTHON", "PYTHONHOME", "PYTHONPATH"):
        environment.pop(name, None)
# UTF-8 whatever the system says: on Windows Python would read the messages as cp1252.
host = subprocess.Popen([program, "host"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8", env=environment)


def send(number, call):
    """Writes one call, one JSON message to a line."""
    host.stdin.write(json.dumps({"id": number, "call": call}) + "\n")
    host.stdin.flush()


send(1, {"type": "Open", "value": {"path": str(folder), "author": "Ana"}})
if not own:
    send(3, {"type": "SetMacroInterpreter", "value": {"path": sys.executable}})
send(2, {"type": "RunMacro", "value": {"session": 1, "path": str(macro), "consent": True}})
heard = []
for line in host.stdout:  # answers and pushes, one to a line, until the macro has finished
    heard.append(line)
    if '"Finished"' in line or '"id":2,' in line.replace(" ", "") and '"Done"' not in line:
        break
host.stdin.close()
host.wait(timeout=30)
text = "".join(heard)
found = [word for word in text.replace('\\\\', '/').split('"') if "IMPORTED-FROM" in word]
print("macro said:", found[:1] or text[-600:])


def plain(path):
    """A path compared the same way on every system: forward slashes, and on Windows in lower
    case and without the `//?/` prefix of a full path (Windows does not tell case apart)."""
    path = path.replace("\\", "/").removeprefix("//?/")
    return path.lower() if sys.platform == "win32" else path


inside = any(plain(package).rstrip("/") + "/" in plain(word.replace("\\n", " ")) for word in found)
if own and "python-runtime" not in text:
    sys.exit("the macro did not run on decker's own Python")
sys.exit(0 if inside and '"Done"' in text else 1)
