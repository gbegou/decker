# Files and formats

This page says what decker's files are, where your settings are kept, and how to work with a document as a plain folder.

| File | What it is |
|---|---|
| `.dkw` | a document of decker Write |
| `.dks` | a presentation of decker Stage |
| `.dkl` | layouts and themes, without slides |
| `.bib` | a [bibliography library](library/bibliography.md), which other programs read too |
| `.toml` | a [notation library](library/notations.md), or `pictures.toml` in a [picture library](library/pictures.md)'s folder |

A document, a presentation or a layouts file holds everything it needs, so you can send that one file and nothing will be missing.

## Opening, closing and unsaved work

While a file is open, decker keeps a working copy of it on your computer. If the computer crashes or
loses power, decker offers to recover your unsaved work the next time you open the file. For a drawing it asks when
you open the drawing itself; **View, Problems** tells you which drawing has unsaved work.

If somebody else changed the file while you had it open, decker asks before it overwrites their
version. You can't open the same file or folder in two windows at once: decker tells you it's already open.

**File, Close** (**Ctrl+W**) takes you back to the start screen. If you have unsaved changes, decker
asks what to do with them, as it does when you open or create another file in the same window. Choose
**Don't save** and they're gone for good: decker won't offer them again.

**File, Quit** (**Ctrl+Q**, or **Cmd+Q** on a Mac) closes this window and every window you opened from it.
It asks about unsaved changes first.

## A folder instead of a file

You can also keep a document as an ordinary folder: choose **File, Save as folder…**. That's handy if you use git,
or want to edit the text in another program. The apps, the command line and Python open files and folders
alike. If a script draws one of your pictures again in that folder, the open window shows the new one right away.

A `.dkw` file is in fact a zip archive of such a folder. If you ever need your text and pictures on a
computer without decker, any program that opens zip files will get them out.

| In the folder | |
|---|---|
| `document.md` or `presentation.toml` | the text, or the slides |
| `chapters/` | the chapters, if you [keep them in separate files](write/chapters.md) |
| `references.bib` | the bibliography, in BibTeX |
| `notations.toml` | notations and acronyms |
| `values.toml` | [named values](write/values.md) |
| `figures/`, `media/` | pictures, drawings, videos |
| `definitions.typ` | your own [Typst definitions](write/typst.md), if you have any |
| `macros/` | the document's own [macros](macros.md) |

## The document header

`document.md` is written in pandoc's Markdown. It starts with a header between two `+++` lines:

```toml
+++
title = "The period of a pendulum at large amplitude"
language = "en-GB"
keywords = ["pendulum", "non-linear oscillation"]
bibliography = ["references.bib"]
affiliations = ["Department of Physics, University of Brest"]

[[authors]]
name = "Ana Lopes"
affiliations = [1]
email = "ana@example.org"
corresponding = true

[[authors]]
name = "Jonas Weber"
affiliations = [1]
+++
```

`affiliations = [1]` under an author means the first institution in the list. To edit the
header inside decker Write, choose **View, Source**.

When a picture has a caption or a credit, the header has an entry for it. Presentations use the same
entries:

```toml
[[pictures]]
file = "figures/tank.jpg"
caption = "The wave tank."
credit = "Ana Le Gall, Ifremer"
license = "CC BY 4.0"
link = "https://example.org/tank"
```

To print that credit under the figure, write `![The wave tank.](figures/tank.jpg){credit="under"}` in the text. To list
every picture credit in one place, write `::: {.credits}`, with `:::` on the next line.

## The text

After the header comes the text:

```markdown
# The exact period {#sec:theory}

For small swings the period is

$$ T_0 = 2 pi sqrt(ell / g) $$ {#eq:small}

as @eq:small says, and as others measured [@nelson1986].
```

[Writing in the source](source.md) shows how to write everything else: footnotes, figures, tables, lists and the
`notations.toml` file.

## Your settings

decker keeps your settings in a folder:

| | |
|---|---|
| Windows | `%APPDATA%\decker` |
| Linux | `~/.config/decker` |
| macOS | `~/Library/Application Support/decker` |

Your macros and the logs are in there, along with `settings.toml`. That file has your name, your research profile
and where your libraries are, and says whether decker may [look up DOIs](library/bibliography.md#looking-up-a-doi).
If you remove decker, the folder stays.

### Interface language

decker's menus and messages are in English or French. It starts in your computer's language if it has it, and in English
otherwise. To change it, use **Interface language** at the bottom of the start screen, or **File, Settings…** in Write and Stage,
**Settings** in decker Library, or the help (**?**) in decker Talk. The window changes at once, and the other decker programs
follow the next time you start them.

A new document or presentation starts in the interface language. To always start in another one, choose it under **New document
language** in **File, Settings…**. With English (US), new documents are on US Letter paper too. Each document then has
[its own language](write/languages.md), and these settings never change one you already have.

The [commands in a terminal](command-line.md) answer in this language too.

The French is a first draft. Anyone can correct it or add a language: it's one text file, and the developer guide explains how.

## When decker goes online

decker goes online for three things only, and only when you ask: to look up a DOI, to
[share a document](write/versions.md#working-with-others) through a git repository, and to download
[its own Python](macros.md#which-python).
