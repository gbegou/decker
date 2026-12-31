"""Packs the Python that runs it as decker's own Python: without what a macro never uses, tried, in one zip file.

Usage: python3 -I pack_python.py <folder of the Python> <empty folder to work in> <zip file> <Apache licence> <version>

Called by python.mjs. The version is `3.14.11+20261215.1`; empty, it is made from that of this Python. The zip file has
no links (each file is there once, under the name decker looks for) and always the same dates, so that the same Python
gives the same file.
"""

import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

whole, small, archive, apache = (Path(name) for name in sys.argv[1:5])
version = sys.argv[5] or "{}.{}.{}+local".format(*sys.version_info[:3])
windows = sys.platform == "win32"

# Of the standard library: the tests, IDLE, Tk and what needs it, the installer of pip (pip itself is there), what
# compiles extensions, and what is only a joke or a demonstration.
LEFT_OUT = {
    "test", "tests", "idle_test", "idlelib", "tkinter", "turtledemo", "turtle.py", "ensurepip", "lib2to3", "pydoc_data",
    "__pycache__", "antigravity.py", "this.py",
}
LEFT_OUT_STARTS = ("config-", "_tkinter", "tcl", "tk8", "tk9", "_test", "_xxtestfuzz", "xxlimited", "_ctypes_test")
# Of site-packages, only pip.
KEPT_PACKAGES = ("pip",)


def left_out(folder, names):
    """The names of a folder that are not copied."""
    if Path(folder).name in ("site-packages", "dist-packages"):
        return {name for name in names if not name.startswith(KEPT_PACKAGES)}
    # Inside pip, `tests` and the like do not exist, and its own names are its business.
    if "pip" in Path(folder).parts:
        return {name for name in names if name == "__pycache__"}
    return {name for name in names if name in LEFT_OUT or name.startswith(LEFT_OUT_STARTS)}


def copy():
    """Copies what is kept; links become the files they lead to."""
    if windows:
        for file in whole.iterdir():
            if file.suffix == ".dll" or file.name == "python.exe" or file.name.upper().startswith("LICENSE"):
                shutil.copy(file, small)
        shutil.copytree(whole / "Lib", small / "Lib", ignore=left_out)
        shutil.copytree(whole / "DLLs", small / "DLLs", ignore=lambda folder, names: {
            name for name in left_out(folder, names) | {name for name in names if name.endswith((".pdb", ".ico"))}
        })
        return
    library = "python{}.{}".format(*sys.version_info[:2])
    (small / "bin").mkdir()
    shutil.copy(whole / "bin" / "python3", small / "bin" / "python3")
    shutil.copytree(whole / "lib" / library, small / "lib" / library, ignore=left_out)
    for file in (whole / "lib").glob("libpython*"):
        shutil.copy(file, small / "lib")


def works():
    """Whether the copy starts, with the modules made of compiled code, and pip."""
    program = small / ("python.exe" if windows else "bin/python3")
    code = (
        "import sys, ssl, sqlite3, ctypes, zlib, bz2, lzma, hashlib, decimal, json, csv, socket, uuid, venv, unicodedata\n"
        "import xml.etree.ElementTree, multiprocessing, asyncio, pip\n"
        f"assert sys.prefix == {str(small)!r}, sys.prefix\n"
    )
    clean = {name: value for name, value in os.environ.items() if not name.startswith("PYTHON")}
    done = subprocess.run([program, "-B", "-c", code], env=clean, capture_output=True, text=True, check=False)
    print(done.stderr.strip()[-600:])
    return done.returncode == 0


small = small.resolve()
copy()
# On Linux and macOS the program may have all of Python inside, and the library beside it, as large, be for others.
library = [file for file in (small / "lib").glob("libpython*")] if not windows else []
aside = small.parent / "library"
shutil.rmtree(aside, ignore_errors=True)
aside.mkdir()
for file in library:
    file.rename(aside / file.name)
if not works():
    for file in aside.iterdir():
        file.rename(small / "lib" / file.name)
    if not works():
        sys.exit("the Python that was packed does not work")

# Windows matches names whatever their capitals, so pip's "licenses" folder comes up too: files only.
licences = [file for file in small.rglob("LICENSE*") if file.is_file() and "PYTHON SOFTWARE FOUNDATION" in file.read_text("utf-8", "replace")]
if not licences:
    sys.exit("the licence of Python is not among the files")
others = Path(__file__).with_name("python-licences.txt").read_text("utf-8")
(small / "LICENCES.txt").write_text(
    others + "\n\n" + "-" * 78 + "\nPython\n" + "-" * 78 + "\n\n" + licences[0].read_text("utf-8", "replace")
    + "\n\n" + "-" * 78 + "\nApache License 2.0 (OpenSSL)\n" + "-" * 78 + "\n\n" + apache.read_text("utf-8"),
    encoding="utf-8",
)
(small / "VERSION").write_text(version + "\n", encoding="utf-8")

archive.parent.mkdir(parents=True, exist_ok=True)
files = sorted(file for file in small.rglob("*") if file.is_file())
with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as packed:
    for file in files:
        name = file.relative_to(small).as_posix()
        entry = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
        entry.create_system = 3  # so that the modes below are read as those of Unix, on Windows too
        entry.external_attr = (0o100755 if name.startswith("bin/") else 0o100644) << 16
        entry.compress_type = zipfile.ZIP_DEFLATED
        packed.writestr(entry, file.read_bytes(), compresslevel=9)

pip = sum(file.stat().st_size for file in files if "site-packages" in file.parts)
total = sum(file.stat().st_size for file in files)
print(f"SIZE python {archive.stat().st_size / 1e6:.1f} MB packed, {total / 1e6:.1f} MB unpacked, of which pip {pip / 1e6:.1f} MB")
