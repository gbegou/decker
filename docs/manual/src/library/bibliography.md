# Your bibliography library

Most people keep one `.bib` file with everything they've read, and cite a few entries from it in each paper. **decker
Bibliography** is where you look after that file. You don't need to have a document open.

![A bibliography library](../images/library-bibliography.png)

Filters are on the left, your entries in the middle, and the selected entry on the right. In a narrow window, a **Filter**
button above the search box opens the filters. It says which one is on.

## Opening it

- From the system menu, choose **decker Bibliography**. On a Mac, open **decker Library**, then **Bibliography**.
- In decker Write or decker Stage, choose **Insert, Bibliography library**, or use the button in the toolbar or on the start
  screen.
- In a terminal, run `decker bibliography`, or `decker bibliography other.bib` for a different file.
- In your file manager, right-click a `.bib` file and look under "Open with". decker doesn't change which program opens
  `.bib` files when you double-click them.

The first time, choose your `.bib` file or make a new one. That becomes **your library** for all your documents.

You can open other `.bib` files too, with **Open file…** at the top. They say **Other file** next to their name; click
**Use as my library** to switch to one. Each file has a single window, so if you open a file again, its window comes to
the front.

**Notations** and **Pictures**, also at the top, take you to your [notation library](notations.md) and your
[picture library](pictures.md).

## Finding

Type in the search box. decker finds the entries that contain every word you type, in any field or in your summaries,
and ignores accents. To search in one field only:

| | |
|---|---|
| `author:roe` | the authors |
| `year:2001` | the year |
| `title:bore` | the title |
| `keyword:tides` | a keyword |
| `type:book` | the entry type |
| `key:roe2001` | the citation key |

You can also click a filter on the left: a keyword, a type, **Incomplete** entries, entries with a **PDF without summary**,
or **Duplicates**. Under **Cited in**, you'll find the entries cited in an open document, or in any other document you
choose.

## Keyboard

| | |
|---|---|
| `/` or Ctrl+F | search |
| ↓ ↑ | next, previous entry; add Shift to select several |
| Enter | edit |
| Ctrl+Enter | cite in the document |
| Ctrl+N | new entry |
| Ctrl+O | open another file |
| Delete | delete |
| Ctrl+Z, Ctrl+Y | undo, redo |
| Ctrl+, | settings |
| F1 | show every shortcut |

## Adding entries

- **Paste** BibTeX, RIS, CSL-JSON (the JSON that Zotero exports) or a DOI anywhere in the window.
- **Drop** files on the window: `.bib`, `.ris`, or PDFs of papers, even a hundred or two at once.
- **Import…** gives you a box to paste the same things into, and a button to choose files.
- **New entry** opens an empty form. Required fields have a star.

decker won't add an entry you already have a second time.

### From PDFs

Drop a PDF above the list, or on an empty part of it. (On an entry, it's only [attached](#files).) decker makes a new entry
from what it finds: the title and authors stored in the file, and a DOI in the first pages. The entry is marked
**Incomplete**. If there's a DOI, click **Complete from DOI** to fill in the rest. If you already have an entry with that DOI,
decker attaches the PDF to it instead.

You can also drop a folder. decker takes the PDFs in it, but doesn't look in the folders inside.

If you drop many PDFs, you can keep working while decker goes through them. **Cancel** stops it and keeps what it's added
so far. At the end, decker tells you how many PDFs it added, attached to entries you had, already knew, found no DOI in, or
couldn't read. The new entries are selected, so you can click **Complete from DOI** right away: it fills in missing
fields and never replaces a value. A single **Undo** reverses the whole drop.

## Looking up a DOI

Click **Look up DOI…** and type a DOI or an arXiv number. decker fetches the record and shows it to you. Check the fields you
want, correct any mistakes, and click **Add entry**.

For an entry you already have, click **Complete from DOI**. You'll see your values next to the ones decker found, and it
only replaces yours where you check the box.

This needs the internet, so the first time, decker asks whether you want to allow it. If you do:

- decker only looks things up when you ask, for the entries you've selected;
- it sends the DOI or arXiv number and the word "decker" to `doi.org`, which passes the request on to the publisher's
  registry (Crossref or DataCite);
- it never sends your name, your library or your documents.

You can turn this off again in **Settings**.

## Summaries

An abstract says what the authors want everyone to know. A **summary** is what the paper means to you: what question it
answers, what to compare it with, what you don't trust. To add one, click **Write summary** on the entry.

![Writing a summary](../images/library-summary.png)

You write it in Markdown: `*emphasis*`, lists with `-`, formulas between `$` signs. `[@key]` makes a link to another
entry in the library.

You'll see your summary again in decker Write, in the panel on the right, whenever the cursor is on a citation of
that paper.

Summaries are private. They stay in your library, and decker **doesn't** copy them to documents or export them unless you
ask. They're stored in the `comment` field, which JabRef shows under Comments and Zotero imports as a note.

An assistant can write a first draft for you: see [With an assistant](#with-an-assistant).

## Keeping it in order

**Edit keywords** lists all your keywords. You can rename one everywhere, and decker shows you the ones that look alike,
such as "wave" and "waves", so you can merge them.

To merge **duplicates**, select both entries, click **Merge…**, and choose field by field. The entry you selected first
keeps its key. If an open document cites the other one, decker asks before it merges and can update the document
for you.

## Files

You can attach any number of files to an entry: the paper, its supplement, your notes, some data. Click **Attach
file…**, or drop a file on the entry, in the list or on the right.

To attach several files at once, drop them on the entry's **Files**. Anywhere else, decker takes several PDFs for new papers,
and [makes an entry for each](#from-pdfs).

For each file:

- **Open** opens it in its usual program, and **Show in folder** shows you where it is. For programs, scripts and archives,
  decker only shows the folder, because a library may come from someone else.
- The pencil lets you add a description, such as "Supplement".
- The cross detaches it from the entry. decker never deletes the file itself.
- **Missing** means decker can't find the file anymore. Click **Locate…** to show where it is now.

**Open link** opens the paper's web page in your browser, from the entry's web address or DOI, or on arXiv or HAL.

decker stores the file paths in the `file` field, as JabRef and Zotero do. They're never copied to a document.

### Keeping files in one folder

decker can keep all your papers in one folder and name them for you. In **Settings**, under **Attached files**, check
**Keep in folder**. From then on, every file you drop, attach or accept from an assistant is copied to a `papers` folder next
to your library, or to a folder you choose. Its name comes from the entry:

| Pattern | Gives |
|---|---|
| `[key]` | `roe1981approximate.pdf` |
| `[year]_[auth:ascii]_[title:snake:ascii]` | `1981_Roe_Approximate_Riemann_solvers_parameter_vectors_and_difference_schemes.pdf` |
| `[auth] [year] - [title:truncate80]` | `Roe 1981 - Approximate Riemann solvers, parameter vectors, and difference schemes.pdf` |

The word in brackets says what to take from the entry. After a `:`, you say how to write it:

| | |
|---|---|
| `:snake` | puts `_` between words |
| `:ascii` | keeps only digits and letters without accents: "Müller" becomes `Muller` |
| `:lower`, `:upper` | lowercase, uppercase |
| `:truncate40` | at most 40 characters, cut after a word |

If the entry has no year or author, you get a name like `undated_anonymous_…`. To sort files into folders, set a
**Subfolder pattern** such as `[year]` or `[journal]/[year]`.

- decker never replaces a file. If the name is taken, the new file gets `-2` at the end.
- **Copying** leaves the original where it is. **Moving** doesn't, but **Undo** moves it back.
- If you undo an attachment, the copy stays in the folder.
- To bring in files you attached earlier, select their entries and choose **Store in folder**.
- When you complete an entry or change its key, its files keep their names. Choose **Rename by pattern** to update
  them.

This works for any `.bib` file, including one in a document folder. It doesn't work for a document kept in a single file
(`.dkw`, `.dks`), because your papers would go to everyone you send it to.

## Citation keys

decker makes citation keys from the first author, the year and a word from the title. Roe's 1981 paper "Approximate Riemann
solvers…" becomes `roe1981approximate`. You can choose another pattern in **Settings**, or write your own:

| Pattern | Gives |
|---|---|
| `[auth:lower][year][veryshorttitle:lower]` | `roe1981approximate` |
| `[auth:lower][year]` | `roe1981` |
| `[auth][year][shorttitle]` | `Roe1981ApproximateRiemannSolvers` |
| `[auth:lower]_[veryshorttitle:lower]_[year]` | `roe_approximate_1981` |

If your pattern has a title word, two entries almost never get the same citation key. When it does happen, the entry you already
have keeps its key, and the new one gets another word from its title: `roe1981` is taken, so you get `roe1981riemann`.
decker tells you which key was taken. **Rename both** adds a title word to the older entry too, as long as no open
document cites it.

decker doesn't add `a` or `b`, because those mean nothing in a document that cites only one of the two. If you like
them better, choose **Add letter** in **Settings**.

### Changing citation keys

Your existing keys never change by themselves. To update some, select the entries and choose **Regenerate citation keys**. If an
open document cites one of them, or the document you chose under **Cited in** does, decker shows you where and how often, and
you choose:

- **Change all**. If you also check **Update open documents**, the citations and the document's own entries get the new
  keys too, and you can undo that there in one step. If you don't, or if it's a presentation, the old keys stay and still
  work.
- **Change uncited only**.
- **Cancel**.

You get the same question when you edit a cited key by hand.

decker can't check closed documents, but you won't break them: they have their own copies of the entries, so their
citations still work with the old keys.

## With a document

When a document is open in decker Write or decker Stage, its name is at the top of the window.

- **Cite** puts a citation at the document's cursor and copies the entry into the document.
- **Add to document** only copies the entry.

Because the document has its own copy, your co-authors get everything they need, and later changes in your library
don't affect it. If the document already uses that key for something different, decker asks whether to keep the document's
entry, yours, or both. If you keep both, yours gets a new citation key.

To copy entries from a document to your library, open the [document's bibliography](../write/bibliography.md#your-library).
**Send missing to library** copies all the ones your library doesn't have yet, and **Send to library** copies a single one.

## Exporting

**Export…** saves entries to a new `.bib` file, or copies them. You can export the selected ones, the ones in the list,
or all of them. decker writes abbreviations out in full, so the file works by itself. It leaves out your summaries and
file paths unless you check the box. The message at the bottom has **Open** and **Show in folder** for the new file.

## What happens to your file

decker only touches what you change. Everything else in the file stays exactly as it was: comments, `@string` lines, the order
of entries and fields, fields and types decker doesn't know, line endings, even an old encoding.

If you edit an entry, the fields you didn't touch stay as they were. In a field you did change, abbreviations and parts
joined with `#` become plain text.

If decker can't read an entry, because of a missing brace or a comment inside it for example, it leaves the entry in the file
but can't list it. A line at the top tells you which one.

If another program changes the file while you have it open, the window updates. If you're filling in a form at that moment,
you don't lose what you've typed: decker applies it to the new file.

## With an assistant

If you've [connected an AI assistant](../assistant.md) to decker, it can read your papers and fill in your library. Nothing
is saved until you accept it. For example:

1. In **Settings**, describe your work in a few sentences under **Research profile**: "I model tidal bores in shallow
   channels. In a paper I look for the friction law, the range of Froude numbers, and whether the data can be
   downloaded." Under **Focus**, add what matters for a particular keyword: for `numerics`, "the scheme's order and the test
   cases".
2. Drop a paper's PDF above the list. You get an entry marked **Incomplete**.
3. In your assistant's program, choose decker's **Summarize paper** request and give it the key. Or ask in your own words:
   "Complete and summarize roe2001 in my library".
4. The entry now says **Changes proposed by**, followed by your assistant's name. Click **Review**.

   ![An assistant's proposal](../images/library-proposal.png)

5. You'll see each proposed value next to yours. Uncheck the ones you don't want, correct the summary, and click **Apply**.

Read the paper yourself too. An assistant can misread a formula or miss the point. The summary gives page numbers, so check
its figures there.

**What leaves your computer.** decker itself sends nothing, but your assistant's program does. The paper's text, your
profile, the entries it reads and your library's keywords go to the company that runs the model, unless the model runs on your
own computer. Don't give it a paper you're reviewing, or anything your publisher or co-authors wouldn't want
shared.
