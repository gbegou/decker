# The bibliography

decker prints the [entries](../glossary.md#entry) you cite at the end of your document, in the [layout](layout.md)'s style. To see and
edit them, choose **View, Bibliography**. The manager opens in its own window; **Dock**, the button at its top right,
moves it into the main one.

![The bibliography manager](../images/write-bibliography.png)

Your document's entries are on the left, and the one you're editing is on the right.

## Adding entries

The two quickest ways don't need the manager:

- **Paste** a paper's BibTeX right where you want to cite it. decker adds the entry to the bibliography and puts the
  citation in your sentence.
- **Drop** a `.bib` file on the page, or choose **Insert, Entries from .bib file…**. You can then cite any of its
  entries with **@**.

If you only have a DOI or an arXiv number, [your library](../library/bibliography.md#looking-up-a-doi) can look up the rest.

In the manager, you can also use:

- **Paste entries**: copy the BibTeX, RIS or CSL-JSON from the journal's website, paste it, and click **Add entries**.
- **Import file…**: bring in a whole `.bib` file. decker skips the entries you already have.
- **New entry**: fill in the form yourself. Fields with a star are required. If you leave the citation key empty or
  click **Generate citation key**, decker makes one from the author, the year and a word from the title
  ([other patterns](../library/bibliography.md#citation-keys)).

You can only edit one entry at a time: click **Save** or **Cancel** before you go on to the next.

## Citing

In the text, type **@** and a few letters of the citation key, or click **Cite** in the manager. For page numbers and other
options, see [Cross-references and citations](references.md).

The manager shows how often you cite each entry and marks those you don't cite at all. **Remove uncited entries**
takes these out of the document. If you change a citation key, your citations change with it.

## Keywords

You add keywords to an entry at the bottom of its form. To manage them all, click **Keywords** at the top right. There
you can **Show entries** with a keyword, **Rename** it everywhere, or, if you've ended up with both "wave" and
"waves", **Merge into…** one.

## Your library

Most people keep one `.bib` file with everything they've read. To use yours, click **Library**, then **Choose
library…**. decker remembers it for all your documents.

In the library, **Cite** puts a citation in your text and copies the entry into the document, so your
co-authors have it too. **Add to document** only copies it. If the document already uses that citation key for a
different entry, decker asks which one to keep. With **Keep both**, the library's entry gets a new one in this document.

You don't have to open the manager for this: once you've chosen a library, typing **@** in the text lists its
entries too, after your document's own.

You can also go the other way. Entries that your library doesn't have, or has in another version, show **Send to
library**: click it to copy yours there. This replaces the library's version. To copy every entry the library doesn't have yet, click
**Send missing to library** above the list.

Be careful when you edit an entry in the library: decker writes the change to your `.bib` file right away, and Ctrl+Z
won't undo it.

**Open library** opens it in [its own window](../library/bibliography.md), with filters, summaries, duplicates and
exports. If you've written a summary of a paper there, you'll see it in the panel on the right whenever the cursor
is on its citation.
