# Python: which one runs a macro, decker's own, and packages

Macros are Python, and a computer may have no Python, or five. This page says how decker finds one, how it gets its own,
and how macros could use packages from outside. The last part is a design: nothing of it is built.

| Where | What it does |
|---|---|
| `kit/crates/decker-host/src/macros/pythons.rs` | every Python of the computer, for the list |
| `kit/crates/decker-host/src/macros/python.rs` | which one runs a macro; tries it; the `decker_kit` package |
| `kit/crates/decker-host/src/macros/component.rs` | decker's own: gets it, updates it, removes it |
| `kit/apps/ui/src/macros/pythons.svelte.ts` and `parts/macros/PythonPicker.svelte` | the list in the window |
| `kit/crates/decker-host/src/macros/python-runtime.json` | which Python that is: version, files, sizes, SHA-256 |
| `kit/apps/ui/src/parts/macros/PythonNotice.svelte` and `PythonQuestion.svelte` | what is said and asked when there is no Python |
| `kit/installer/python.mjs`, `pack_python.py` | make a smaller file, for an installer that would carry it |

## Which one runs a macro

1. The one chosen for this document, then the one chosen for all, then `DECKER_PYTHON`. If it doesn't work, decker says why
   and takes no other: a macro that needs the packages of one environment would fail in a stranger way on another.
2. decker's own, when it is there.
3. Otherwise a window asks, once: `RunMacro` answers `MacroNeedsPython`, the list opens, and the macro runs on what is chosen.

**When there is no Python**, decker says so before a macro fails, as VS Code offers what a file needs. A line over the pages has
**Get decker's Python**, **Choose Python…** and **Not now**. It shows when the Macros panel opens, or two seconds after a document
opens if there are macros besides those of decker: the person's, the document's, or an extension's they added. The Exams extension comes with
decker, so it doesn't count, or everybody without Python would see the line in every letter. **Not now** is kept in the storage of the
web view. The status bar then still says **No Python**, and opens the list. A box asks only when a macro is run.

The panel, `decker doctor` and an assistant, which cannot ask, take the first of: a `.venv` beside a document whose macros the
person trusts, the conda environment decker was started from, `python3` on the `PATH`, any other of the list.

The choice for a document is in the settings of the person (`document_pythons`), never in the document. A path means nothing on
another computer, and a document from somebody else must not say which program is started here.

## The list

**Enter path…** is its first line, and nothing moves it while decker looks: a click on it could otherwise land on what has just
taken its place. In the question before a macro, the buttons wait until decker knows what it can offer.

Files are read rather than programs started: a conda environment says its version in `conda-meta`, a virtual environment in
`pyvenv.cfg`, pyenv in the names of its folders. Only the Pythons of the system are started, all at once, and each once in the
life of the program (`Tried`). The two calls go aside of the others (`backend/aside.ts`), so the window never waits.

**A virtual environment beside a document is never started before it is chosen.** It may have come with the document, and its
`python` can be any program. The list reads its version in a text file; clicking it is what says that it is trusted.

## decker's own

It is the archive that python-build-standalone publishes for each system, 24 MB on Windows and macOS and 33 on Linux. decker fetches it
from the GitHub release of that project, at a click, and unpacks it in `python-runtime` in the folder of settings. No administrator is
needed, and removing it is removing a folder. Its version, address, size and SHA-256 are in decker (`python-runtime.json`), so a server that is
broken into cannot give another file, and a decker that was updated knows by itself that the Python there is older than its own.
The list then offers the update.

No installer carries it: the owner decided so (31 December), and the person gets it if they want it.

**Why their file, and not one of ours.** Nothing is to be published, kept or paid for by decker, and it works today. Their releases stay: each has its
date in its address, and `uv` depends on them. The licences allow it, and decker doesn't even pass the file on; the person's computer
fetches it from them. Unpacking takes one small crate, `tar`. A file of ours would be about half as large (17.5 MB on Linux, 13 on macOS), which
saves some seconds, once. Their archive unpacked is 101 MB on Linux; `is_left_out` in `component.rs` skips Tk, IDLE, the C headers and a second copy of
Python for other programs, and about 60 stay.

**Why python-build-standalone.** One layout for the three systems, pip inside, and it reads `PYTHONPATH`, which is how a
macro finds `decker_kit`. The package that python.org makes to embed is smaller, but it exists for Windows only, has no pip, and its
`._pth` file makes it ignore `PYTHONPATH`.

**A newer Python.** When a release closes a security fault: change `python-runtime.json`, with the hashes from the `SHA256SUMS` file of
that build and the sizes of its files. The next decker offers the update.

**Another address**, chosen when decker is built. `DECKER_PACKAGE_PYTHON=offer` makes the smaller file and has decker fetch it from
`DECKER_PYTHON_URL`, the folder of a release. The file must be published before the installers that name it, and kept as long as such a decker is in
use. Raise `PACKING` in `python.mjs` when what is packed changes, and never replace a file that is out.
`DECKER_PACKAGE_PYTHON=carry` puts the smaller file in the installer: it is unpacked when the first macro needs it, without a question and without a
network. CI tries this one on Linux, so that it goes on working.

**For tests**, `DECKER_NO_OTHER_PYTHON=1` makes a computer look as if nobody had installed Python, and `DECKER_PYTHON_COMPONENT` names a
file on a server of the same computer; any other address there is ignored.

**Not an extension.** An [extension](extensions.md) is plain data and macros, the same files for every system, that a person can read, copy and
change, and it may come from anybody. This is a set of programs, one for each system, that nobody edits, and the macros of an extension need it to
run. So the list of extensions could not install it with their own means, and its hash must be in decker, not in a manifest that comes with the
file. What they share is worth sharing when extensions can be installed from an address: `component.rs` fetches, checks, unpacks beside
the final place and renames, which is what an extension from a zip file needs too.

## Packages from outside (design)

A macro that needs numpy fails today with `No module named 'numpy'`, unless the person chose a Python that has it.

**A macro says what it needs** at its top, in the header that Python has for scripts (PEP 723), which `uv` and `pipx` read too:

```python
# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy>=2", "pandas"]
# ///
```

decker reads it with the TOML reader it already has, before starting anything.

**Where they go.** In `python-packages/3.14-<name>` in the folder of settings, one folder for each version of Python and each kind
of Python (a compiled package fits one version only). decker puts it on `PYTHONPATH` after `decker_kit`. It never installs in the
person's own Python or conda environment: a package that decker changed there could break their other work. If the chosen Python
already has what the macro asks for, nothing is installed at all; `importlib.metadata` in that Python answers in a tenth of a second.

**Who installs.** `python -m pip install --target <new folder> --only-binary :all:`, run by the Python that will run the macro. pip is in
decker's own (7 MB unpacked, about 2 MB of the file). A Python without pip is told to use its own tools. `--only-binary` matters: a
source package runs code of its own, any code, while it is installed. The folder is made beside the old one and renamed when pip succeeds,
as for the Python itself, so a lost connection leaves the last set that worked. `--target` cannot add to a folder cleanly, so
the whole set asked for so far is installed again each time; pip has the files in its cache.

**The question.** "This macro needs numpy and pandas. Install them for your macros?" with the names, since a name can be a trap
(`nunpy`). For a macro that came with a document, it is one question with the consent to run it: the code, then the packages. Consent to a
document doesn't cover packages that its macros ask for later; a new name asks again.

**Without a network.** What is there is used. If something is missing, the macro doesn't start and the message names it and says to try again
with a network, or to choose a Python that has it.

**A shipped pack** (Exams, or another extension) lists `dependencies` in its manifest, the same strings. Getting the extension
installs them, with the same question. A pack in the installer should need none, so that it runs without a network.

**`decker_kit` needs nothing**, and must stay so. `decker.plot` imports matplotlib only when it is called; a macro that calls it lists
`matplotlib`.

**Two macros that disagree** (`numpy<2` and `numpy>=2`) can't share a folder. First version: pip refuses, and decker shows which macros
ask for what. A folder for each set of packages would solve it, at 100 MB or more for each; wait until somebody needs it.

**To decide**: whether a lock file with hashes is written after the first install, so that a co-author gets the same versions. It is
cheap (`pip install --report`), but it is one more file beside the document.
