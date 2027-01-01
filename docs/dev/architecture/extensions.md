# Extensions

An extension is a folder that adds something to decker. Two come with decker: Exams, and Everyday documents, which has templates
and no macros. The owner decided on 31 December 2026 that what
is about exams stays out of decker itself: decker keeps the general mechanisms, and an extension makes exams with them. A teacher can
change a macro and cannot change decker; and an extension that uses only the public Python package shows what that package lacks.

Built: macros and templates, found in three places. Not built: the other kinds, installing and a catalog (at the end of this page).

## What an extension can do

It **declares** what it adds, in `extension.toml`, and decker does the adding. There are only two sorts of things it can add:

- **Plain data**: a document to start from, today.
- **Python macros**, which run when the person asks, outside the windows, with one step of Undo, as [every macro does](programs.md).

**No code of an extension runs in the windows**: no JavaScript, no HTML. What it shows goes through `decker.ask` and the Macros panel. Three
reasons. The windows have a content security policy that runs nothing but decker's own code, which protects a person who opens a document
from somebody else, and an exception for extensions would open it for all. The inside of a window changes every week: extensions that reach
into it would break at each version, or stop it from changing. And there is one interface to keep readable with the keyboard, translated
and tested. The price is that an extension cannot have a panel of its own. When one needs more than a form, the answer is a new field of
`decker.ask`, which every macro then has.

## The file `extension.toml`

```toml
id = "exams"                  # lower case letters, digits, hyphens
name = "Exams"
description = "Make an exam, its variants and its marking grid from your questions."
version = "1.0.0"             # three numbers
decker = ">=0.1"              # the versions it works with, such as ">=0.2, <0.5"
author = "The decker project"
license = "MIT OR Apache-2.0"
works_on = "documents"        # or "presentations"; both without it
translated.fr = { name = "Examens", description = "…" }

[[templates]]
path = "templates/exam"
name = "Exam"
description = "A first question to replace, and four copies to print."
translated.fr = { name = "Examen" }

[[macros]]
file = "marking_grid.py"
key = "Mod+Alt+G"             # optional
translated.fr = { name = "Grille de notation" }

[words.fr]                    # what the macros ask and print
"How many" = "Combien"
"{count} question(s) drawn" = "{count} question(s) tirée(s)"
```

`id`, `name` and `version` are required. The code is `decker-host/src/extensions/manifest.rs`.

- **A table or a key that decker does not know is passed over.** So an extension can bring themes to a newer decker and still work with an
  older one, and the `decker` line is only for what it cannot do without.
- A path cannot leave the folder of the extension.
- `translated` has a table for each language, with a name, a description or both. English fills what is missing.
- `words` has a table for each language too, by the English text in the macros. See [Words of a macro](#words-of-a-macro).

### Macros

They show in the **Macros** menu, in a submenu with the extension's name, in the order of the file, and in the command palette. That
submenu is the only place so far: a key for another menu can be added when an extension needs it. A macro says its English name and description at
its own top, as any macro does.

A `key` is written as decker's own are (`Mod` is Ctrl, or Cmd on a Mac). decker's keys come first, then the first extension that has it.
Exams gives none.

A macro is **one file**, since a person copies one and must be able to read it whole. What two macros need alike belongs in the package. What a
macro reads is in a folder of its own name beside it, found with `Path(__file__).with_suffix("")`, and is only read: an installed folder cannot
be written.

### Words of a macro

A macro is written in English, and `[words.fr]` has the same texts in French. `decker.ask` and `decker.Abort` look for theirs without being
told. For what the macro prints, and for a text with a number in it, there is `decker.say("{count} {count|question|questions} drawn", count=3)`: the text
with its holes is what is looked up, so an f-string never finds its translation. `{count|question|questions}` takes the first word for
one, and the second for more. French takes the first for 0 too.

The window says its language when it runs a macro (`Call::RunMacro`). The host reads the table of `fr-CA`, else of `fr`, and gives it to Python in
`DECKER_WORDS`, with the language in `DECKER_LANGUAGE` (`extensions/words.rs`, `decker_kit/_words.py`). A person's own copy finds its words through its line `# Copied from`. A
missing text, or one with a wrong hole, shows in English. So does everything in a terminal and for an assistant. One table is at most 30,000
letters, because Windows takes no more in a variable.

What a macro writes **in the document** goes by the language of the document, not of the window: `marking_grid.py` shows how.

### Templates

They show in **File, New from template** and on the start screen of decker Write. A template is a `.dkw` file or a folder, and
the folder can have one document for each language (`fr`, `en`): the language of the computer chooses, then English. The
new title takes the place of the word `TITLE` in that of the template. The new document gets the language of the person's country and its
paper, unless the template is on another paper than A4 or US Letter (`decker-session/src/template.rs`). Python has the same:
`decker.create(path, title, template="exams/exam")`. A template needs no Python.

A template with chapters in files works when they are in `chapters/`. Templates of presentations are not built.

## Where extensions are

| Place | Folder | Trust |
|---|---|---|
| With decker | `extensions` in the Python package (`kit/python/decker_kit/extensions`) | runs without a question |
| The person's | `extensions` in the settings folder | asks before the first macro, and again when a file changed |
| A document's | `extensions` in the document's folder; saved in the `.dkw`, in versions and when shared | the same, for each extension; its `macros` folder is another question |

One loader reads the three (`find.rs`), each time a window asks for its macros. Those of decker are in the Python package so that every installer
and `pip` carry them, always of the same version as the program.

**An id counts once**: the person's extension takes the place of decker's, and a document's takes the place of none, so that opening a
document never changes what a menu of yours does. The one left out is listed with the reason. So is one whose file cannot be read, or that needs
another decker. The templates of a document's extension are not offered, since New is about another document.

The Macros panel lists all of them, with a switch. Those that are off are in `extensions_off` in `settings.toml`.

The yes is kept in `extensions_agreed` in `settings.toml`: for the folder of the extension, the fingerprint of all its files (`agreed.rs`). When
one changes, comes or goes, the next macro asks again, a new version included. An extension of a `.dkw` file goes by the path of that
file. Two things are not seen: what is in `__pycache__`, where Python writes by itself, and what is behind a link to another folder.

## A person's own copy

**Make my own copy** (`Call::CopyMacro`) writes the macro and its folder in the person's macros folder. Under its description goes one line:

```python
# Copied from exams/marking_grid.py, version 1.0.0 (6b1f0c2d9e8a7f35). It is yours: decker never changes it.
```

The word in brackets is the fingerprint of the original. When the list is made, a copy whose original has another fingerprint by now
is marked (`MacroEntry::is_outdated`), and the panel says so. Nothing is replaced or merged: the person makes a new copy when
they want one.

## Asking the person

`decker.ask(title, …)` takes one field, or several with names (`decker_kit/fields.py`). The macro's call `AskPerson` waits in the thread of its
connection (`decker-host/src/macros/ask.rs`); the window gets `MacroEvent::Asks`, shows the form at the top of the panel, and answers with
`AnswerMacro`. **Cancel** raises `decker.Abort` in the macro, so that the run is taken back. **Stop** ends the wait too. A window that opens
meanwhile finds the question in `MacroList::asking`.

An assistant that runs a macro (`run_macro`) cannot answer for the person: a macro that asks is refused there, and extensions are not in the
list of macros that assistants see. In a terminal, `python -m decker_kit run` asks with `input`, and `--answer name=value` answers in advance, which is
how the tests run the macros.

## The Exams extension, and what is built in

Four pieces are in decker itself, and work without Python. The extension has the same four, so that the owner can decide whether they stay.

| | Built in | In the extension | What the extension's lacks |
|---|---|---|---|
| New exam | **New exam…** | template `exams/exam` | Nothing: it is the same document, and needs no Python either |
| Questions from bank | Insert menu | `pick_questions` | The last bank is not remembered, there is no list of the banks beside it, and it does not add up the points while you check. Renamed values and what is missing are not told |
| New variant | Notations | `new_variant` | Nothing: it asks for the numbers in one form, which the built-in does not |
| Points and check | `$val.points$`, `$val.exercisePoints$`, Problems | `points_totals`, `check_answer_key` | They do not follow a change: run them again. `$val.total$` is the same in every edition, where `$val.points$` is that of the edition. The check does find questions without any solution, which Problems leaves out |

The extension alone has: questions drawn at random, first page, several drawn variants, marking grid, every copy exported.

What goes into the document is in English or French, by the document's language. What a macro is called, asks and prints is in both, by the
language of the window. A test fails when one of its texts has no French.

## Write one

1. Write the macro in your own macros folder first, with `import decker_kit as decker`, until it works.
2. Make a folder in `extensions` of your settings folder, with the macro and an `extension.toml`.
3. For one that comes with decker, move the folder to `kit/python/decker_kit/extensions`. **It uses the public package and nothing else.** What it cannot do
   is something the package lacks: add it there, with a method that makes sense for any script, and a call of the host if need be.
   `test_extensions.py` fails when a macro uses a name that starts with `_`, or a module of decker other than the package and its `fields`.
4. Add a test there: it runs the macro on invented material with the answers a person would give.
5. Add its line to the table of [Extensions](../../manual/src/macros.md#extensions) in the manual.

## Later kinds

Each is plain data that decker reads already from somewhere else, so a kind is a list of tables in the file and the few lines that add its
folder to where decker looks: layouts and themes, layouts of journals, citation styles (CSL), Typst definition files, translations of the
interface (`.po`), question banks, pictures. A Typst definition is code that Typst runs shut in, without files or network, so it counts as data here.

## Installing, and a catalog

Not built. Today a person puts a folder in the right place by hand. The owner suggests plain GitHub repositories for all of
it: an extension is a repository, or a folder of one, its versions are its tags, and the catalog is one more repository. That asks for no server of
decker's own. What each step would need:

**From a folder, a zip or a git address.**

- *Reading it safely*: a limit on size and number of files, no path or link that leaves the folder, the file checked before anything
  is put in place, then the folder moved in one step so that a failure leaves nothing.
- *One question at the installation*, which says who made it, from where, its license, and whether it has macros. An extension of data alone needs
  no warning. With macros, the question is as serious as for a program: a macro has the person's rights, and no promise of the file can limit it.
- *A note of what was installed*: address, version or commit, fingerprint of the files. The fingerprint is there already, with the yes.
- *Updates*: only when the person asks, never in silence; what changes is shown, and new macros in an extension that had none ask again. The
  version before is kept, to go back.
- *Removal*, and what becomes of documents made with it: nothing, since a template and a macro leave plain content behind. A theme or a citation
  style must be copied into the document that uses it, or the document looks different elsewhere.
- *Python packages from outside*: an extension that needs numpy can only say so. [Python](python.md#packages-from-outside-design) has a design for it.
- *Privacy*: the address is asked only when the person installs or updates.

**A public catalog**, besides:

- *An index*: one signed file, with for each version its address and fingerprint. A git repository that takes proposals is enough to begin, with
  no server to keep.
- *Signing*: the index signed with a key built into decker, so that a changed file is refused. Keys for authors can come later, if there are many. The
  key must be kept safe and be replaceable.
- *Review*: a person reads each new version that has macros before it is in the index, and somebody must have the time for it. Automatic checks help (the
  file is right, names are not those of others, no network call that is not declared) and do not replace that.
- *Taking one back*: a list of versions that decker turns off, with the reason.
- *Names*: who owns an id, and what happens when its author leaves.
- *Versions of the package*: from then on `decker_kit` cannot change a name without breaking somebody. It needs a version of its own and a time
  during which old names still work.
