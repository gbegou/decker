# Files and formats

| File | What it is |
|---|---|
| `.dkw` | a document of decker Write |
| `.dks` | a presentation of decker Stage |
| `.dkl` | layouts and themes, without slides |
| `.bib` | a [bibliography library](library/bibliography.md), which other programs read too |
| `.toml` | a [notation library](library/notations.md) |

Each holds everything it needs: send that one file and nothing is missing.

While a file is open, decker keeps a working copy of it on your computer. If the computer stops, that copy is
offered when you open the file again. If somebody else changed the file meanwhile, decker asks before it writes over
their version. Unsaved work in a drawing is offered when you open the drawing: **View, Problems** says which. The same file or folder cannot be opened in two windows at once: decker says that it is
already open.

**File, Close** (**Ctrl+W**) goes back to the start screen. When the file has unsaved changes, decker asks what to do with
them; it asks too before it opens or makes another file in the same window. With **Don't save** they are lost: they are not
offered again. **File, Quit** (**Ctrl+Q**, **Cmd+Q** on a Mac) closes all the windows of the document, and asks in each that has
unsaved changes.

## A folder instead of a file

Any document can also be a folder: **File, Save as folder…**. The apps, the command line and Python
open both. A folder is handy with git, or to edit the text with another program.

A `.dkw` file is in fact a zip archive of such a folder. If decker is not at hand, any program that opens
zip files gets your text and your pictures out.

| In the folder | |
|---|---|
| `document.md` or `presentation.toml` | the text, or the slides |
| `chapters/` | the chapters, when they are [kept in files](write/chapters.md) |
| `references.bib` | the bibliography, in BibTeX |
| `notations.toml` | notations and acronyms |
| `figures/`, `media/` | pictures, drawings, videos |
| `definitions.typ` | [Typst definitions](write/typst.md) of your own, if you made some |
| `macros/` | [macros](macros.md) kept with the document |

## The header of a document

`document.md` is Markdown as pandoc reads it. It starts with a header between two lines of `+++`:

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

A picture with a caption or a credit has a table too, in a presentation as well:

```toml
[[pictures]]
file = "figures/tank.jpg"
caption = "The wave tank."
credit = "Ana Le Gall, Ifremer"
license = "CC BY 4.0"
link = "https://example.org/tank"
```

In the text, `![The wave tank.](figures/tank.jpg){credit="under"}` prints the credit under the figure, and `::: {.credits}` with
`:::` on the next line makes the list of all of them.

`affiliations = [1]` in an author means the first institution of the list. You can edit this in decker Write
too, with **View, Source**.

The text then looks like this:

```markdown
# The exact period {#sec:theory}

For small swings the period is

$$ T_0 = 2 pi sqrt(ell / g) $$ {#eq:small}

as @eq:small says, and as others measured [@nelson1986].
```

Formulas are in Typst's math.

## Your settings

| | |
|---|---|
| Windows | `%APPDATA%\decker` |
| Linux | `~/.config/decker` |
| macOS | `~/Library/Application Support/decker` |

Your macros and the logs are there, and `settings.toml` with where your libraries are, your research profile, and
whether [looking up a DOI](library/bibliography.md#looking-up-a-doi) is allowed.

decker uses the internet for two things only, each when you ask for it: looking up a DOI, and
[sharing a document](write/versions.md) at the address of a git repository that you give. Removing decker leaves this folder.
