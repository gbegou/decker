"""Runs one macro through the installed `decker host`, to see which Python package it imports.

Usage: python3 macro_from_installed.py <decker program> <installed prefix>

The program is `<prefix>/usr/bin/decker`. The macro prints where `decker` was imported from; it
must be inside the prefix (the installed layout), not in the source checkout. This is the
lookup the apps use too (decker-host/src/macros/python.rs).
"""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

program, prefix = sys.argv[1], sys.argv[2]
folder = Path(tempfile.mkdtemp(prefix="decker-macro-"))
(folder / "document.md").write_text("# Tank\n\nThree words here.\n", encoding="utf-8")
macro = folder / "where.py"
macro.write_text("import decker\nprint('IMPORTED-FROM', decker.__file__)\n", encoding="utf-8")

host = subprocess.Popen([program, "host"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)


def send(number, call):
    """Writes one call, one JSON message to a line."""
    host.stdin.write(json.dumps({"id": number, "call": call}) + "\n")
    host.stdin.flush()


send(1, {"type": "Open", "value": {"path": str(folder), "author": "Ana"}})
send(2, {"type": "RunMacro", "value": {"session": 1, "path": str(macro), "consent": True}})
heard = []
for line in host.stdout:  # answers and pushes, one to a line, until the macro has finished
    heard.append(line)
    if '"Finished"' in line:
        break
host.stdin.close()
host.wait(timeout=30)
text = "".join(heard)
found = [word for word in text.replace('\\\\', '/').split('"') if "IMPORTED-FROM" in word]
print("macro said:", found[:1] or text[-600:])
inside = any(prefix.rstrip("/") + "/usr/lib/decker/python/decker/" in word.replace("\\n", " ") for word in found)
sys.exit(0 if inside and '"Done"' in text else 1)
