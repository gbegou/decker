# Python: which one runs a macro, decker's own, and packages

Macros are Python, and a computer may have no Python, or five. This page says how decker finds one, how it brings its own,
and how macros could use packages from outside. The last part is a design: nothing of it is built.

| Where | What it does |
|---|---|
| `kit/crates/decker-host/src/macros/pythons.rs` | every Python of the computer, for the list |
| `kit/crates/decker-host/src/macros/python.rs` | which one runs a macro; tries it; the `decker_kit` package |
| `kit/crates/decker-host/src/macros/component.rs` | decker's own: gets it, updates it, removes it |
| `kit/apps/ui/src/macros/pythons.svelte.ts` and `parts/macros/PythonPicker.svelte` | the list in the window |
| `kit/installer/python.mjs`, `pack_python.py` | make the file of decker's own Python |

## Which one runs a macro

1. The one chosen for this document, then the one chosen for all, then `DECKER_PYTHON`. If it doesn't work, decker says why
   and takes no other: a macro that needs the packages of one environment would fail in a stranger way on another.
2. decker's own, when it is there.
3. Otherwise a window asks, once: `RunMacro` answers `MacroNeedsPython`, the list opens, and the macro runs on what is chosen.

The panel, `decker doctor` and an assistant, which cannot ask, take the first of: a `.venv` beside a document whose macros the
person trusts, the conda environment decker was started from, `python3` on the `PATH`, any other of the list.

The choice for a document is in the settings of the person (`document_pythons`), never in the document. A path means nothing on
another computer, and a document from somebody else must not say which program is started here.

## The list

Files are read rather than programs started: a conda environment says its version in `conda-meta`, a virtual environment in
`pyvenv.cfg`, pyenv in the names of its folders. Only the Pythons of the system are started, all at once, and each once in the
life of the program (`Tried`). The two calls go aside of the others (`backend/aside.ts`), so the window never waits.

**A virtual environment beside a document is never started before it is chosen.** It may have come with the document, and its
`python` can be any program. The list reads its version in a text file; clicking it is what says that it is trusted.

## decker's own

It is one zip file for each system, 15 to 25 MB, unpacked in `python-runtime` in the folder of settings. No administrator is needed, and
removing it is removing a folder. Its version, address, size and SHA-256 are compiled into decker
(`DECKER_BUILT_PYTHON_COMPONENT`), so a server that is broken into cannot give another file, and a decker that was updated
knows by itself that the Python there is older than its own. The list then offers the update.

An installer can carry the file (`DECKER_PACKAGE_PYTHON=carry`): it is unpacked when the first macro needs it, without a
question and without a network. With `offer`, the list has **Get decker's Python** and fetches it from `DECKER_PYTHON_URL`.

**Source.** python-build-standalone for the three systems: one layout, pip inside, and it reads `PYTHONPATH`, which is how a
macro finds `decker_kit`. The package that python.org makes to embed is smaller, but it exists for Windows only, has no pip, and its
`._pth` file makes it ignore `PYTHONPATH`.

**A newer Python.** When a release closes a security fault: change the version and the hashes at the top of `python.mjs`, taken
from the `SHA256SUMS` file of that build. The next decker offers the update.

**What publishing needs.** A place for the file that doesn't move, such as a GitHub Release of a public repository, with the address of
its folder in `DECKER_PYTHON_URL` when the installers are built. The file must be published before the installers that name it, and
kept as long as a decker that names it is in use. Changing what is packed changes the hash: raise `PACKING` in `python.mjs`,
which changes the name of the file, and never replace a file that is out.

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
