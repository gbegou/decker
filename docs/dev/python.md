# Python: the package and macros

**This is a design note** (15 December), kept for its reasons. What it proposes is built, for documents and slides; the
end of the page says where the code differs. To use the package read [its README](../../kit/python/README.md) or
[the manual](../manual/src/python.md); for how it is made, [Python and assistants](architecture/programs.md).

Python is to decker what Visual Basic is to Office: the way a person automates their own
documents and slides. It must be done better: one model, every scripted edit undoable,
no second copy of the logic, and plain Python that a scientist already knows.

## 1. What the old package and macros offered

The old package (`python/decker/`, 760 lines, PyPI name `decker-slides`, import `decker`)
covered **presentations only**; there was nothing for papers. It read and wrote
`deck.json` itself. Macros were run by `apps/deck-app/src-tauri/src/scripts.rs`.

| Old | What it was | Verdict |
|---|---|---|
| `new`, `load`, `save`, `Deck.data` | Read and write `deck.json` directly, raw dicts as the escape hatch | **change**: open through the host; raw model readable, never written directly |
| `add_slide(layout=)`, `placeholders()` | Python resolved a layout's placeholders against its theme | **change**: the host does it (`Command::AddSlide`) |
| `add_text`, `add_math`, `add_shape`, `add_image`, `add_video`, `add_figure`, `add_table`, `add_outline` | New elements by `x, y, w, h` in points | **keep**, as `Command::InsertElement` |
| `appear`, `disappear`, `move_to`, `color_at`, `steps` | Builds | **keep**, as `AddStep` / `ChangeStep` |
| `text`, `style()`, `rect`, `name`, `notes`, `section`, `duplicate`, `remove` | Element and slide properties | **keep** |
| `add_asset`, `_image_size` | Copy into `assets/`, read picture headers | **drop**: the host does it (`AddPicture`, `AddPictureData`) |
| `add_plot`, `add_bars`, `Series` | Wrote CeTZ source from lists | **drop** for a matplotlib helper (question 3); CeTZ is not bundled now (parity gap 7) |
| matplotlib | No helper: the manual said "save an SVG and `add_image` it" | **new**: `decker.plot`, sized and fonted from the document |
| `current()`, `commit()`, `discard()` | Macro got the deck as a JSON file (`DECKER_DECK`), wrote it back (`DECKER_RESULT`); the app replaced the whole deck as one undo step | **keep** `current()` and one undo step; **change** the mechanism; `commit` goes, `discard` becomes `raise decker.Abort` |
| `DECKER_SLIDE`, `DECKER_SELECTION` | Where the person was | **change**: asked from the session |
| `scripts/*.py`, side-panel list, "Run script…" | Macros stored in the deck folder | **change**: `macros/` and a Macros menu |
| stdout/stderr shown after the run; a raising script left the deck untouched | Output and errors | **keep** the rollback; **change** to a live output panel |
| `DECKER_PYTHON`, `python3`/`python` on `PATH`; package shipped in app resources, `DECKER_PYTHONPATH` | Finding Python | **keep**, plus a setting |
| `python -m decker_kit run macro.py talk.deck [--slide] [--dry-run]`, `info`, `decker-py` | Run a macro without the app | **keep** `run`; **drop** `info` (`decker check` exists) |
| Pure Python, no dependency, 3.9+, `unittest` | Packaging | **keep** pure Python; 3.10+, pytest |

## 2. One mechanism: a thin client of the host protocol

**Recommendation: the Python package is a typed client of the same protocol the windows
use** (`decker-host/src/messages.rs`: `Call`, `Reply`, `Push`). A scripted edit is a
`Call::Run { command }` (documents) or `Call::SlidesRun` (slides), exactly what a panel
sends. So every scripted edit is checked by the editor's commands
(`decker-doc/src/edit`, `decker-slides/src/edit`), is undoable, tracked when tracking is
on, and typeset like a person's. There is one model, in Rust. This holds; it is kept.

Rejected:

- **(a) Bindings compiled from Rust (PyO3, maturin).** Fast and in-process, but a wheel
  per platform and per Python version, a Rust-to-Python build chain to keep alive in CI,
  and a second public API over the libraries. Too much to maintain for one person new to
  Rust; and in a macro it would not reach the session the app has open anyway.
- **(b) Python reading and writing `document.md` and `presentation.toml`.** Simplest to
  start, and what the old package did. But it is a second implementation of the format
  and the commands: it can write files the reader refuses, it cannot typeset, it knows
  nothing of tracked changes, and a macro would replace the whole model (the old way)
  instead of making edits. The old placeholder resolution in Python is an example of logic
  that drifted into the wrong place.

What the client costs:

- **A process.** Standalone, `decker.open` starts the `decker` program once per script
  (loading fonts: well under a second, to verify). In a macro, no new process but Python.
- **A round trip per call** over a pipe or loopback socket (well under a millisecond,
  to verify), and the JSON of what is read. Reading a whole document is one call
  (megabytes for a 300-page document, tens of milliseconds, to verify).
- **Batching keeps it reasonable.** Edits are queued in Python and sent as one
  `Call::Batch` before the next read and at the end. One round trip; the session typesets
  once when its queue is empty (design section 11), not after each edit. Reads are cached
  per revision: unchanged model, no new fetch.

Additions to the protocol (each is the recipe *add a window command*, small):

| Call | Reply | Why |
|---|---|---|
| `Hello { protocol, client }` | `Hello { protocol, decker }` | version handshake (section 5) |
| `Batch { calls }` | `Batch(Vec<Reply>)` | many calls, one round trip; stops at the first `Failed` |
| `BeginStep { session, name }`, `EndStep { session, keep }` | `Done` | everything between is one undo step; `keep: false` undoes it all |
| `Blocks { session }` | `Blocks(Vec<Block>)` | the whole document, as `SlidesModel` is for slides |
| `Selection { session }` | `Selection { from, to }` | where the person is (Write) |
| `Settle { session }` | `Settled { revision, diagnostics, page_count }` | wait until typesetting caught up |
| `InsertMarkdown { session, after, markdown }` | `Done` | add blocks written as Markdown, read by the `document.md` reader; one command |
| `PagePng { session, page, pixels }`, `SlidesPng { session, slide, click, pixels }` | `Png(String)` | pictures of pages (`decker-typeset` `output.rs` already makes PNG) |
| `Measures { session }` | `Measures { text_width, column_width, fonts, size }` | from `ResolvedLayout`, for figures; for a presentation, from the widest body of its layouts |
| `SlideFields { session, of }`, `ChangeSlideFields { session, of, set }` | `SlideFields(…)`, `Done` | a slide or an element by the names of `presentation.toml` (`decker_slides::format`), as assistants have it; `null` is the usual value |

The undo step reuses what `decker-session/src/history.rs` already does for typing
(`History::did` with `continues`): while a step is open, each command joins it. The
windows can use `Batch` too.

## 3. Two ways to run

**Standalone.** `decker.open(path)` starts `decker host` as a child process, which speaks
the protocol on **stdin/stdout**, one JSON message per line, with the frames of
`decker serve` (`{"id", "call"}`, `{"id", "reply"}`, `{"push"}`; moved from
`decker-cli/src/serve.rs` to `decker-host/src/frame.rs` so both share them). stderr is
for logs. Stdio, not a socket: no port, no token, and the child ends when Python ends
(stdin closes; sessions close, unsaved work stays as a recovery copy). The script opens,
edits, settles, exports, saves, closes; a `with` block closes for it. Nothing is saved
unless `save()` is called.

**Macro.** The app already runs the host, so Python cannot be its parent. When the person
runs a macro, the app:

1. opens a listener on `127.0.0.1`, random port, for this run only;
2. starts the interpreter on the macro file with `DECKER_ADDRESS` (`127.0.0.1:port`),
   `DECKER_TOKEN` (random, one use), `DECKER_SESSION` and `DECKER_KIND`
   (`document` or `presentation`) in its environment, and the bundled package first on
   `PYTHONPATH`;
3. accepts one connection whose first message carries the token; it may call only its own
   session (an accident guard, not a security boundary);
4. sends `BeginStep { name: "Macro: <file>" }`; edits appear live in the window at each
   flush, as the person's do;
5. at exit 0, `EndStep { keep: true }`: the whole run is **one undo step**. On an exception,
   a non-zero exit, a lost connection or **Stop**, `EndStep { keep: false }`: the document
   is as before the run, as in the old code.

`decker.current()` reads those variables; the same line in a standalone run raises
`RuntimeError` unless the script is started by `python -m decker_kit run macro.py <folder>`,
which opens the folder and plays the macro's part (and saves unless `--dry-run`).

Output: `print` and the traceback go to stdout/stderr of the child, which the app streams
into a **Macro output** panel (the status and diagnostics panel of `apps/ui`). A
`decker.Abort("message")` shows the message without a traceback. **Stop** ends the
process (terminate, then kill after two seconds). No time limit by default.

Both ways use one framing; the Python side has two small transports (pipe, socket) and
one client.

## 4. The Python API by example

These five scripts are the acceptance tests (`kit/python/tests/test_examples.py` runs each
against a copy of a test folder).

**1. A report from a table of data**

```python
import csv
import decker_kit as decker

rows = list(csv.DictReader(open("runs.csv")))

with decker.create("tank-report", title="Tank runs, March") as doc:
    doc.append_markdown(
        "# Results\n\n"
        f"We ran the tank {len(rows)} times. @tbl:runs lists the runs."
    )
    doc.append_table(
        [["Run", "Speed (m/s)", "Re"]]
        + [[r["run"], f"{float(r['speed']):.2f}", r["re"]] for r in rows],
        header_rows=1, caption="The runs.", label="tbl:runs",
    )                                   # a pandas DataFrame works too
    doc.save()
    doc.export_pdf("tank-report.pdf")   # settles first
    for problem in doc.diagnostics():
        print(problem)                  # "warning: tbl:runs ..."
```

**2. Update every figure from matplotlib**

```python
import numpy as np
import decker_kit as decker
from decker_kit import plot                       # needs matplotlib; imported only here

t = np.linspace(0, 10, 200)
curves = {"fig:decay": np.exp(-t / 3), "fig:growth": 1 - np.exp(-t / 3)}

with decker.open("tank-report") as doc, doc.step("Update figures"):
    for label, y in curves.items():
        fig, ax = plot.figure(doc, width=0.8, aspect=0.6)  # 80 % of the text width
        ax.plot(t, y)
        ax.set_xlabel("$t$ (s)")
        doc.figure(label).set_picture(fig)    # SVG into figures/, width set to 0.8
    doc.save()
```

The old code had no matplotlib helper. The new one reads `doc.measures()`, sets
`figsize` to `width × text_width` in inches, and sets `font.family` to the document's
first font, `font.size` to its body size, `svg.fonttype = "none"` (text stays text), then
`set_picture` writes the SVG with `AddPictureData` and sets the figure's `width` to the
same share. Same width in both places: nothing is scaled, so the labels print at the
document's size. Whether Typst draws SVG text with the document's fonts is to verify;
if not, `svg.fonttype = "path"` with the font set in matplotlib.

**3. Slides from a list**

```python
import decker_kit as decker

topics = [
    ("Why a tank", ["Cheap", "Repeatable", "Visible"]),
    ("What we found", ["Decay time 3 s", "No hysteresis"]),
]

with decker.create_presentation("talk", title="Tank runs", theme="Plain") as pres:
    for title, points in topics:
        slide = pres.add_slide(layout="Title and content")
        slide.placeholder("title").text = title
        body = slide.placeholder("body")
        body.text = "\n".join(points)
        body.appear(at=1)
    pres.save()
    pres.export_pdf("talk.pdf", of="handout")
```

**4. A lint: figures never referred to** (a macro, or standalone with `decker.open`)

```python
import decker_kit as decker

doc = decker.current()                 # the document open in Write
used = {ref.label for ref in doc.references()}
for fig in doc.figures():
    if fig.label and fig.label not in used:
        print(f"{fig.label}: never referred to")
        doc.add_comment(fig, "This figure is never referred to.")
```

**5. Format the selected table** (a macro)

```python
import decker_kit as decker

doc = decker.current()
table = doc.selection.block
if not isinstance(table, decker.Table):
    raise decker.Abort("Put the caret in a table first.")
table.header_rows = 1
for c in range(1, table.column_count):
    table.column(c).align = "right"
for row in table.rows[1:]:
    for cell in row[1:]:
        cell.text = f"{float(cell.text):.3g}"
```

What the scripts imply:

| Object | Reads | Edits (each one command) |
|---|---|---|
| `decker` | `open`, `create`, `create_presentation`, `current`, `import_file(src, folder)` | |
| `Document` | `blocks`, `chapters`, `headings()`, `figures()`, `tables()`, `block(label)`, `figure(label)`, `references()`, `citations()`, `metadata`, `measures()`, `selection`, `find(words, case=, whole_words=)`, `diagnostics()`, `source` | `append_markdown`, `insert_markdown(after=)`, `append_table`, `add_comment`, `replace_all`, `metadata.title = …`, `step(name)`, `undo()`, `keep_in_files()`, `keep_in_main()`, `save()`, `export_pdf` (the options of a PDF: [pdf.md](architecture/pdf.md#the-same-everywhere)), `check_pdf`, `export(path, "latex" \| "word" \| "pandoc" \| "typst")`, `page_png(n, dpi=)` |
| `Block` and kinds `Paragraph`, `Heading`, `Figure`, `Table`, `Equation`, `Code`… | `id`, `label`, `text`, `kind`, `data` (the generated dict, read-only) | `text =`, `label =`, `remove()`, `move(up/down)`; `Figure.set_picture`, `.caption`, `.width`, `.picture()`, `.shows_credit`; `Table.rows`, `.column(i)`, `.header_rows`, `insert_row` |
| `Picture` (`doc.picture(file)`, `figure.picture()`, `element.picture`) | `file`, `caption`, `credit`, `license`, `link` | each `=` |
| `Reference`, `Citation` | `label`, `block` it sits in / `keys` | |
| `Match` (from `find`) | `block`, `text` | `replace(text)`; stale after any other edit (raises) |
| `Presentation` | `slides`, `layouts`, `themes`, `slide(id)`, `selection` | `add_slide(layout=)`, `save()`, `export_pdf(of=)`, `export(format=)`, `slide_png` |
| `Slide` | `id`, `elements`, `layout`, `notes`, `section` | `placeholder(name)`, `add_text/add_math/add_shape/add_image/add_video/add_table/add_figure(..., x, y, w, h)`, `duplicate()`, `remove()` |
| `Element` | `id`, `kind`, `rect`, `text`, `name`, `steps` | `text =`, `style(...)`, `rect =`, `appear/disappear/move_to/color_at`, `remove()` |
| `Selection` | `block`, `text`, `from_`, `to` (Write); `slides`, `elements` (Stage) | |

- **Reading vs editing.** Reading returns values from the cached model. Setting a property
  or calling an edit method queues exactly one `Command`. There is no write of raw dicts.
- **Addressing.** Objects hold the `BlockId`, `SlideId` or `ElementId` given by the
  session; ids live as long as the session, so they are stable for a run. Labels
  (`fig:decay`) are the way to find things across runs. A text place
  (`block, part, offset`) is never kept by the user: `find` returns `Match`es, used at
  once. A slide command acts on the selection, so the client selects
  (`SlidesSelect`) before it runs one, and gives the person's selection back at the end.
- **Text.** Setters take `str` (plain words); rich text is written as Markdown
  (`append_markdown`, `Paragraph.markdown = "…"`), read by the host's reader.
- **Typesetting.** `export_pdf`, `page_png` and `diagnostics()` send `Settle` first.
- **Types.** Fully type-hinted (`py.typed`); `Document` and `Presentation` are context
  managers; `doc.step(name)` is a context manager for one undo step in standalone scripts.
- **Exceptions.** `decker.Refused` (the host said no, with its sentence),
  `decker.Abort` (end a macro, undo it, show the message), `decker.VersionMismatch`,
  `decker.ProgramNotFound`, `decker.ConnectionLost`.

## 5. Keeping Python and Rust in step

- **Generated types.** `ts-rs` writes TypeScript only. Each type that derives `TS`
  (about 175) also derives `schemars::JsonSchema` (schemars 1.x; it reads the same serde
  attributes). `cargo run -p decker-host --example wire` writes, beside the TypeScript,
  `kit/python/decker_kit/_wire/schema.json`. A stdlib-only script,
  `kit/python/tools/wire.py`, turns it into `kit/python/decker_kit/_wire/types.py`
  (`TypedDict`s and `Literal` unions; never edited by hand). The hand-written classes
  wrap those dicts.
- **Stale checks.** `decker-host/tests/wire.rs` already fails when the TypeScript is stale;
  it also compares `schema.json`. A pytest (`tests/test_wire.py`) regenerates `types.py`
  in memory and compares. Both run in CI.
- Rejected: parsing the `.ts` files (ties us to `ts-rs`'s output style); hand-written
  types (drift goes unseen until a user hits it).
- **Versions.** The package version is the app version. `types.py` carries the hash of
  `schema.json`; the host knows the same hash (`include_str!` of the committed file).
  `Hello` is the first call. If the hashes differ, the client asks for the program's schema (`Schema`) and compares
  the two, type by type (`_match.py`): a program that only knows more is used. When something the package sends or reads
  is gone, or a call wants more than it says, `VersionMismatch` names those types, both paths and how to install the two
  from one place, before anything is written. The version number alone tells nothing: two builds of `0.1.0` differ.
  In a macro the
  app puts its own copy of the package first on the path, so they always match.

## 6. Finding Python and installing the package

- **The person's own interpreter, never a bundled one.** A setting, *Python
  interpreter*, in the app's settings (`apps/ui/src/settings/`). If empty: `DECKER_PYTHON`;
  then `.venv/` in the document's folder; then `python3`, `python` (Windows: `py -3`) on
  `PATH`. Apps started from the desktop do not see a shell's `PATH` on macOS (to verify
  for Tauri), so the setting is the reliable way and the first-run message points to it.
  A conda or venv interpreter is chosen by putting its path in the setting. The settings
  show the interpreter found and its version.
- **Pure Python, no compiled part.** `pip install decker-kit` (question 1) from PyPI;
  `pip install -e kit/python` from the repository; the same package is copied into the
  app's resources for macros. One `pyproject.toml`, setuptools, no dependency.
- **Finding the program** (standalone): `DECKER_BIN`; then `decker` on `PATH`; then the
  usual install places of the apps (to verify where the apps put the `decker` program:
  they do not ship it today, see `tauri.conf.json`; shipping it beside the apps is part of
  step 2).
- **Optional dependencies** are extras (`decker-kit[plot]` = matplotlib, numpy) and are
  imported inside the functions that need them: `decker.plot` imports matplotlib;
  `append_table` checks for a pandas `DataFrame` by its type name without importing pandas.

## 7. Where macros live, and safety

- **`macros/`** in the document or presentation folder: shared with co-authors and
  versioned with the document. A **per-user folder** (`macros/` in the app's config
  folder) for one's own tools on any document.
- A **Macros** menu in Write and Stage lists both (the document's first), with *Run*,
  *Open folder*, *Stop*, and *Run file…*. The command registry (`apps/ui/src/commands/`)
  holds them, so the palette finds them. Not in Talk.
- **Never run on open, never automatically.** Only a person's click runs a macro.
- **A macro is the person's own code with their full rights.** It can read and delete
  files, use the network, anything their account can. decker promises no sandbox and says
  so in the manual.
- Before the **first run of a macro from a document's folder** whose content the person
  has not run before (a received document, or a macro a co-author changed), the app shows
  its path and full text and asks: "This macro came with the document. It runs with your
  rights and can change any of your files. Run it?" The hash of an accepted file is kept
  in the user's settings; a changed file asks again. Per-user macros do not ask.

## 8. Later options

**Notebooks — later, cheap.** With `PagePng`, `Document`, `Slide` and a page object get
`_repr_png_`, so Jupyter shows pages inline; `doc.show(page=3)` likewise. A notebook is a
standalone script: nothing else is needed. Do it with the examples (step 5).

**Python code inside a document whose output is a figure — not now; never automatic.**
The old code had none (its plot helpers wrote CeTZ source once, from a script). Running
code at typesetting would run received code on open, make typesetting depend on an
interpreter, and slow every keystroke. The pattern instead: a `macros/figures.py` that
rebuilds the figures (script 2), run on purpose. Revisit only if owners ask for it, as an
explicit "Run figure code" command, never at open.

A **macro recorder** (VBA has one) is possible later, since commands are data: the host
could write the commands of a session as Python. Not planned.

## 9. Plan

| Step | Content | Size | Cheaper model? |
|---|---|---|---|
| 1 | This note approved; decisions copied into the design | small | — |
| 2 | Protocol additions (section 2) in `decker-host`, `frame.rs`, `decker host` subcommand, JSON tests in `decker-host/tests/` | medium | `Hello`, `Blocks`, `Measures`, `PagePng`, `Selection` yes; `BeginStep`/`EndStep`/`Batch` no |
| 3 | `JsonSchema` derives, `schema.json`, `tools/wire.py`, both stale checks | small | derives yes |
| 4 | `kit/python/`: transports, client, `Document`, `Presentation`; standalone read, edit, typeset, export; pytest against a built `decker`; scripts 1, 3, 4 pass | large | the client core no; the breadth of methods yes |
| 5 | `decker.plot` and script 2 | small | yes, after the font check |
| 6 | Macros in Write and Stage: listener and token in the app's Rust, interpreter setting, Macros menu, output panel, Stop, first-run prompt; scripts 4 and 5 as macros; an e2e test | medium | the panels yes; the listener no |
| 7 | Examples, manual chapter, notebook display, PyPI workflow (rewrite `.github/workflows/pypi.yml`) | small | yes |

Out of scope: a sandbox; bindings compiled from Rust; a bundled Python; macros in Talk;
running code inside documents; a macro recorder; reading old `deck.json` macros (old files
need not open, design preamble).

## 10. Questions for the owner

1. **PyPI name `decker-kit`, imported as `decker`?** Recommended: yes (`decker-slides` no
   longer fits). Answered below: `decker-kit`, imported as `decker_kit`.
2. **Minimum Python 3.10?** Recommended: yes.
3. **Drop the CeTZ `add_plot`/`add_bars` for the matplotlib helper?** Recommended: yes.
4. **A macro that fails or is stopped undoes everything it did?** Recommended: yes, as in
   the old code.
5. **Macros in Stage in the same release as Write?** Recommended: yes (Stage was their old
   home; the cost is the same panel twice).

## Decided (15 December)

The owner accepted the five recommended answers:

1. The package is published as `decker-kit` and imported as `decker_kit` (decided 31 December). The name
   `decker` on PyPI belongs to another package, last released in 2021, whose module is also `decker`: with both
   installed, one would overwrite the other without a word. Scripts start with `import decker_kit as decker`, so
   the rest of each example here stays as it is. No module named `decker` is shipped; a macro that still imports
   it is told what to write (`_macro.py`).
2. Python 3.10 at least.
3. The old CeTZ helpers (`add_plot`, `add_bars`) are dropped; a matplotlib helper replaces them.
4. A macro that fails or is stopped undoes everything it did.
5. Macros come to Stage at the same time as to Write.

## Done / Left

### Done

- `decker host`: the host over stdio, one JSON frame per line, one host per process, pushes
  interleaved with answers. The frame code is shared with `decker serve`
  (`decker-host/src/frame.rs`); the command is `decker-cli/src/host.rs`.
- New calls, in their own file and block (`decker-host/src/scripting.rs`, `messages.rs`), each
  tested in `decker-host/tests/scripting.rs`: `Hello`, `Batch`, `BeginStep`/`EndStep`, `Blocks`,
  `Selection`, `Settle`, `InsertMarkdown`, `PagePng`, `SlidesPng`, `Measures`. Two more that
  scripts needed: `InsertBlocks` (blocks built in Python, with their labels) and `PutPicture`
  (writes `figures/<name>`, replacing it, so a plot can be redrawn).
- The schema of the wire: every wire type derives `schemars::JsonSchema` beside `TS`;
  `decker-host/src/wire.rs` writes `kit/python/decker_kit/_wire/schema.json`; the Python types
  (`_wire/types.py`, `TypedDict`s) are generated from it by `kit/python/tools/wire.py`. Two
  tests fail when a file is stale: `decker-host/tests/wire.rs` (schema) and
  `python/tests/test_wire.py` (types). Regenerate with `cargo run -p decker-host --example wire`
  then `python3 python/tools/wire.py`.
- The package `kit/python` (`decker-kit`, import `decker_kit`): documents (blocks, find and
  replace, comments, Markdown, tables, figures, steps, diagnostics, export, PNG), the
  presentations that need no editing (open, settle, export, PNG), the matplotlib helper
  `decker.plot`, four example scripts, and pytest tests that run the real binary
  (skipped with a message when it is not built). `kit/check.sh` runs them as step 6.

- Macros (stage 2, 15 December): `decker.current()` attaches the script to the document or
  presentation open in the launching window. Macros menu, panel, consent, Stop, and the
  interpreter setting in Write and Stage; slide editing; read-only entries and notations; three
  examples in `kit/python/examples/macros/` (offered by "New macro…").

- Extensions and `decker.ask` (31 December): [their page](architecture/extensions.md).

### How macros run (decisions)

- The host starts Python, not the window, so the browser tests exercise it too. The script gets
  `DECKER_ADDRESS`, a one-time `DECKER_TOKEN` (256 bit), `DECKER_SESSION`, `DECKER_KIND` and
  `DECKER_FOLDER`, and connects to a loopback socket (never reachable from the network). Calls
  naming another session, and opening or closing documents, are refused.
- One undo step per run: the host holds the step. `doc.step()` inside a macro only groups, it
  does not make a nested undo step. Failure, `decker.Abort`, Stop or a lost connection roll
  everything back; the panel says the document was restored.
- While a macro runs the window's edits to that session are refused with a message and the pages
  are read-only ("Macro running" bar with Stop); closing the document stops the macro first.
- Interpreter order: setting `python`, `DECKER_PYTHON`, `.venv/bin/python` of the document,
  `python3`/`python`. A chosen one is never replaced silently; version 3.10+ and `import decker_kit`
  are probed and the problem is shown in the panel.
- The package comes from `DECKER_PYTHONPATH`, the `python` folder the installer puts beside the
  program (`INSTALLED_LAYOUTS` in `decker-host/src/macros/python.rs`), or a checkout of the repository.
- Consent is per document folder (`macro_folders` in `settings.toml`), not per file, as the task
  said; the person's own macros never ask, and those of an extension ask by its files
  ([Where extensions are](architecture/extensions.md#where-extensions-are)). No network use by decker itself.

### Where the code differs from the note

- Replies follow the code: `Settle` answers `Settled{revision, page_count, diagnostics}`,
  `Selection` answers the session `Selection` (nothing, text, block), `Blocks` also carries the
  revision, `InsertMarkdown` answers the ids it made (`Inserted`), `PagePng.pixels` is pixels per
  point.
- The fingerprint is FNV-1a 64 bit over `schema.json` (line ends normalised), not a hash from a
  library; the descriptions are stripped from the schema so doc edits do not change it.
- `Run` is checked (failure stops the batch) only inside `Batch`; a bare `Run` stays
  fire-and-forget as the windows use it, and its failure arrives as a `Refused` push.
- Steps are held in the open document, one at a time; Python counts nesting. Edits made without
  a step are queued and sent as one `Batch` wrapped in an implicit step, all or none.
- A push can arrive before the answer that opens its session. The client skips `Delta`
  lines without parsing them.
- Presentations: only `Settle`, `SlidesPng` and the shared calls; steps, checked `Run` and
  `Blocks` answer "This call is for documents".

### Left

- Macros: "Run file…" (a macro from anywhere), nested undo steps inside a macro, Windows stop (a hard kill only).
- Adding entries to the bibliography; `Element.style(...)`. (Slide shapes, tables, videos, Typst
  figures, the outline, the references and the builds `appear`, `disappear`, `move_to`, `color_at`
  are done: `decker_kit/_builds.py`, `tests/test_builds.py`, the macro `curves_one_per_click.py`.)
- PyPI publishing, and whether the name `decker` is free.
- Quieter host: do not send `Delta` pushes to a client that does not want them.
