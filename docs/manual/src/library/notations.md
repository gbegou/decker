# Your notation library

**decker Notations** keeps all the symbols and acronyms you use in one file. Each document takes the ones it needs
from there. You don't need to have a document open.

![A notation library](../images/library-notations.png)

You open it the same way as the [bibliography](bibliography.md#opening-it): from **decker Notations** in the system
menu, with **Insert, Notation library** in decker Write or decker Stage, or by running `decker notations` in a
terminal.

You fill in a notation here just as you do in a document. [Notations and acronyms](../write/notations.md) explains the
form.

## Keeping it in order

- **Search** looks through names, symbols and descriptions in every language. If your notations have keywords, click one
  under the search to see only the notations that have it.
- **Groups** keep related symbols together. The list and the exports follow their order.
- **Languages** adds a language to the whole library. If you leave a text empty, decker uses the first
  language's.
- **Import from LaTeX…** finds the `\newcommand` and `\newacronym` lines in a preamble. Check the ones you want.
- **Same symbol, different meanings**, at the top, warns you about symbols that print alike. That may be fine, if you never use
  both in the same paper.
- **Used in** marks the entries that the open document uses.

## With a document

When a document is open, its name is at the top. Click **Insert** to put a symbol or an acronym at the document's
cursor. decker copies the entry into the document, along with anything it depends on.

To copy notations from a document to your library, use **Send to library** or **Send missing to library** in the
[document's notations](../write/notations.md#your-library).

## Exporting

**Export…** writes the whole library, or one group, as:

| | |
|---|---|
| decker notations | another library, or a document's `notations.toml` |
| LaTeX preamble | a `\newcommand` for each symbol and a `\newacronym` for each acronym |
| Typst definitions | a `#let` for each |
| LaTeX table, Typst table | symbol, description and unit, ready to use as a nomenclature in a paper |

To paste the result somewhere instead of saving a file, click **Copy**. If you have many files to export, use
[the command line](../command-line.md#your-libraries).
