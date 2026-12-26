# The bibliography

**View, Bibliography** opens the manager, in a window of its own. **Dock** puts it in the main window
instead.

![The bibliography manager](../images/write-bibliography.png)

On the left, the entries of this document; on the right, the one you edit. The entries you cite are
printed at the end of the document, in the style of the [layout](layout.md).

## Adding entries

The quickest ways need no manager:

- **Paste** the BibTeX of a paper in the sentence where you cite it: the entry goes into the bibliography and the
  citation at the cursor.
- **Drop** a `.bib` file on the page, or choose it with **Insert, Entries from .bib file…**: all its entries can be
  cited with **@**.

From a DOI or an arXiv number, [your library](../library/bibliography.md#looking-up-a-doi) can fetch the entry.

In the manager:

- **Paste BibTeX**: copy the BibTeX of a paper from the site of the journal, paste, **Add entries**.
- **Import file…**: a whole `.bib` file. Entries you already have are not added twice.
- **New entry**: fill in the form. The fields with a star are needed. Leave the key empty, or click
  **Generate key**: it is made of the author, the year and a word of the title ([other patterns](../library/bibliography.md#keys)).

While a form is open, click **Save** or **Cancel** before you edit another entry.

## Citing

In the text, type **@** and a few letters of the key, or click **Cite** in the manager. See
[Cross-references and citations](references.md).

The manager says how often each entry is cited, and marks those that are not. **Remove uncited entries**
removes these from the document. If you change a key, the citations follow.

## Keywords

Add keywords to an entry at the bottom of its form. The **Keywords** button, at the top right, shows them
all: **Show entries** that have one, **Rename** it everywhere, or **Merge into…** another when you
have both "wave" and "waves".

## Your library

Most people keep one `.bib` file with everything they have read. Click **Library**, then **Choose
library…**, and pick it. decker remembers it for all your documents.

From the library, **Cite** puts a citation in the text and copies it into the document, so that your
co-authors have it. **Add to document** only copies it. If the document has that key for another entry, you choose the
one to keep, or **Keep both**: the entry of your library then gets another key in this document.

You can also type **@** in the text: once a library is chosen, the list has its entries too, after those of the document.
The one you choose is copied into the document in the same way.

What you change in the library is written to its file at once, and is not undone by Ctrl+Z.

**Open library** shows the library in [its own window](../library/bibliography.md), with filters, summaries,
duplicates and exports. When you put the cursor on a citation, the panel on the right shows your summary of it.
