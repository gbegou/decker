# Your bibliography library

Most people keep one `.bib` file with everything they have read, and each paper cites a few entries of it. **decker
Bibliography** is the window of that file. It needs no document.

![A bibliography library](../images/library-bibliography.png)

On the left, filters; in the middle, the entries; on the right, the one selected.

## Opening it

- From the menu of the system: **decker Bibliography**. On a Mac: **decker Library**, then **Bibliography**.
- From decker Write or decker Stage: **Insert, Bibliography library**, the button of the toolbar, or the start screen.
- From a terminal: `decker bibliography`, or `decker bibliography other.bib` for another file.
- From the file manager: "Open with" on a `.bib` file. decker does not change which program opens these files when you
  double-click them.

The first time, choose your `.bib` file or make a new one. It is then **your library**, for every document.

At the top of the window, **Notations** shows the [library of notations](notations.md), and **Open file…** another file.

Each file has one window. Asked for a second time, from anywhere, the window comes to the front.

A file you opened that is not your library says **Other file** beside its name. **Use as my library** makes it yours.

## Finding

Type in the search box. Every word must be found, in any field, and in your summaries; accents do not matter. To look
in one place:

| | |
|---|---|
| `author:roe` | the authors |
| `year:2001` | the year |
| `title:bore` | the title |
| `keyword:tides` | a keyword |
| `type:book` | the kind of entry |
| `key:roe2001` | the citation key |

The filters on the left do the same with a click: a keyword, a type, the entries **Incomplete**, those **No summary**, the **Duplicates**, and under **Cited in** the entries that an open document cites (or any other
document you choose).

## Keyboard

| | |
|---|---|
| `/` or Ctrl+F | search |
| ↓ ↑ | next, previous entry; Shift extends the selection |
| Enter | edit |
| Ctrl+Enter | cite in the document |
| Ctrl+N | new entry |
| Ctrl+O | open another file |
| Delete | delete |
| Ctrl+Z, Ctrl+Y | undo, redo |
| F1 | all the keys |

## Adding entries

- **Paste** BibTeX or RIS anywhere in the window, or a DOI.
- **Drop** files on the window: `.bib`, `.ris`, or the PDF of a paper, one or two hundred.
- **Import…** does the same with a box to paste in and a button to choose files.
- **New entry** opens an empty form. What a type of entry needs has a star.

A PDF gives an entry with the title and the authors written in the file, if any, and the DOI found in its first pages.
It is marked **Incomplete**: with a DOI, **Complete from DOI** does the rest.
If the DOI is one you have, the PDF is attached to that entry instead.

Several PDFs dropped together are added one after the other. You can go on working, or **Cancel**: what was added stays. At the
end decker says how many were added, attached to entries you had, already there, without a DOI, or not readable. The new
entries are selected: **Complete from DOI** fills in what they lack, and never replaces a value. One **Undo** takes the whole drop back.

You can drop a folder: decker takes the PDFs in it, not those of the folders inside.

An entry you already have is not added twice.

## Looking up a DOI

**Look up DOI…** asks for a DOI or an arXiv number, fetches the record and shows it: tick what you want, correct a
value, **Add entry**. **Complete from DOI** does it for an entry you have, with what you have beside what was found; a
value of yours is replaced only if you tick it.

This uses the internet, which decker otherwise does not. So it is off until you allow it, the first time you ask, and:

- it happens only when you ask, for the entries you selected;
- what is sent is the DOI (or the arXiv number) and the word "decker", to `doi.org`, which passes the request on
  to the registry of the publisher (Crossref or DataCite);
- your name, your library and your documents are never sent.

**Options** turns it off again.

## Summaries

The abstract says what the authors want to tell everyone. A **summary** is what the paper is for you: what it answers,
what to compare with, what to distrust. Click **Write summary** on an entry.

![A summary being written](../images/library-summary.png)

It is written in Markdown: `*emphasis*`, lists with `-`, formulas between `$`, and `[@key]` for another entry of the
library, which becomes a link.

When you put the cursor on a citation in decker Write, the panel on the right shows your summary of it.

The summary stays in your library, in the field `comment` (JabRef shows it under Comments, Zotero imports it as a
note). It is **not** copied to a document nor exported, unless you ask.

An assistant can write a first version for you: see [With an assistant](#with-an-assistant).

## Keeping it in order

- **Keywords**: **Edit keywords** lists them all, renames one everywhere, and shows those that look like the same
  ("wave", "waves") to merge.
- **Duplicates**: select two entries, **Merge…**, and choose field by field. The first one selected keeps its key; when an
  open document cites the other, decker asks before merging, and can update the document.
- **Keys**: a new entry gets its key by the pattern in **Options**: see [Keys](#keys).
- **Files**: see [Files](#files).

## Files

An entry can have any number of files: the paper, its supplement, your notes, a table of data. **Attach file…**, or drop a
file on the entry. To attach a PDF to an entry you choose, drop it on its **Files**; elsewhere a PDF finds its entry by itself.

For each file:

- **Open** opens it with your program for it, and **Show in folder** shows where it is. A program, a script or an archive is only shown in its
  folder: a library may come from someone else.
- The pencil gives it a description, such as "Supplement".
- The cross removes it from the entry. The file itself is never deleted.
- **Missing** means the file is not where it was. **Locate…** says where it is now.

**Open link** opens the page of the entry in your browser: its address, its DOI, or its page on arXiv or HAL.

The files are written in the field `file`, as JabRef and Zotero do. A document never gets it.

### Keeping files in one folder

If you keep your papers in one folder, decker can put them there. In **Options**, under **Attached files**, tick **Keep in folder**.
Every file you drop, attach or accept from an assistant is then copied to the folder `papers` beside your library, or to one you choose, and named from
its entry:

| Pattern | Gives |
|---|---|
| `[key]` | `roe1981approximate.pdf` |
| `[year]_[auth:ascii]_[title:snake:ascii]` | `1981_Roe_Approximate_Riemann_solvers_parameter_vectors_and_difference_schemes.pdf` |
| `[auth] [year] - [title:truncate80]` | `Roe 1981 - Approximate Riemann solvers, parameter vectors, and difference schemes.pdf` |

Between the brackets is what to take from the entry; after `:`, how to write it:

| | |
|---|---|
| `:snake` | `_` between the words |
| `:ascii` | only letters without accents and digits: "Müller" gives `Muller` |
| `:lower`, `:upper` | small letters, capitals |
| `:truncate40` | 40 characters at most, cut after a word |

What an entry lacks is named so: `undated_anonymous_…`. **Subfolder pattern** sorts the files in folders: `[year]`, or
`[journal]/[year]`.

- If the name is taken by another file, the new one gets `-2`. No file is ever replaced.
- **Copying** leaves the original where it is. **Moving** does not, and **Undo** moves it back.
- **Undo** does not remove a copied file from the folder.
- For files you attached before, select the entries and choose **Store in folder**.
- When an entry is completed or its key changes, its file keeps its name. **Rename by pattern** gives it the new one.

This works for any `.bib` file, also the one in the folder of a document. The entries of a document kept in one file
(`.dkw`, `.dks`) have no files: they would go to everyone you send it to.

## Keys

A key is made of the first author, the year and a word of the title: the paper of Roe in 1981, "Approximate Riemann
solvers…", is `roe1981approximate`. **Options** has other patterns ready, and you can write yours:

| Pattern | Gives |
|---|---|
| `[auth:lower][year][veryshorttitle:lower]` | `roe1981approximate` |
| `[auth:lower][year]` | `roe1981` |
| `[auth][year][shorttitle]` | `Roe1981ApproximateRiemannSolvers` |
| `[auth:lower]_[veryshorttitle:lower]_[year]` | `roe_approximate_1981` |

With a title word in the pattern, two entries almost never get the same key. When they do, the entry you have keeps its
key and the new one gets one more word of its title: `roe1981` is taken, so `roe1981riemann`. There is no `a` or `b`,
which would mean nothing in a document that cites only one of the two; if you prefer letters, choose **Add letter** in
**Options**. decker says which key was taken, and **Rename both** gives a title word to the other entry too, when no open
document cites it.

A key you have never changes by itself. To change some, select the entries and **Regenerate keys**. If one is cited in a
document that is open, or in the one chosen under **Cited in**, decker first shows where and how many times, and you
choose:

- **Change all**. With **Update open documents**, the citations and the document's own entries get the new keys too, in
  one step that you can undo there. Without it, and in a presentation, the old keys stay, and still work.
- **Change uncited only**.
- **Cancel**.

decker asks the same when you type another key over one that is cited.

decker cannot check documents that are closed. They have their own copy of the entries, so their citations keep working
with the old keys.

## With a document

When a document is open in decker Write or decker Stage, its name is at the top of the window.

- **Cite** puts the citation where the cursor is and copies the entry into the document.
- **Add to document** only copies it.

The document has its own copy, so your co-authors have what they need. If it already has that key with another
content, decker asks which to keep: the one of the document, yours, or both, yours then under a new key. What you then change in your library does not change the document.

## Exporting

**Export…** writes the entries selected, or listed, or all, to a new `.bib` file, or copies them. Abbreviations are
written out, so the file stands alone. Your summaries and the paths of your files are left out unless you tick
the box.

## What happens to your file

decker changes only what you change. The rest of the file stays letter for letter: comments, `@string`, the order of
the entries and of their fields, fields and types it does not know, line ends, even an old encoding.

In an entry that you edit, the fields you did not touch stay as written. In a value you change, an abbreviation or
a `#` between two parts becomes plain text.

An entry that decker cannot read (a brace that never closes, a comment inside the entry) stays in the file as it is, but
is not in the list: a line at the top names it.

If another program changes the file while the window is open, the window follows. If it does so while you fill in a
form, your form stays, and is applied to the new file.

## With an assistant

A program with an AI assistant, connected to decker as explained in
[Working with an AI assistant](../assistant.md), can read your papers and fill in your library. You accept or reject all of
it. An example:

1. In **Options**, write your **Research profile** in a few sentences: "I model tidal bores in shallow channels. In a
   paper I look for the friction law, the range of Froude numbers, and whether the data can be downloaded." Under
   **Focus**, add what matters for one keyword: for `numerics`, "the order of the scheme and the test cases".
2. **Drop the PDF** of a paper on the window. An entry appears, **Incomplete**.
3. In the program of your assistant, choose the request **Summarize paper** of decker and give the key; or say: "Complete
   and summarize roe2001 in my library".
4. The entry now says **Your assistant proposes changes**. Click **Review**.

   ![A proposal of an assistant](../images/library-proposal.png)

5. Each value is beside yours. Untick what you do not want, correct the summary, **Apply**. Until then
   nothing is written.

Read the paper too: an assistant can misread a formula, or miss the point. The numbers in a summary are to be checked
on the page it names.

**What leaves your computer.** decker sends nothing. The program of your assistant does: the text of the paper, your
profile, the entries it reads and the keywords of your library go to the company that runs its model, unless the model
runs on your computer. Do not give it a paper you review, or one your publisher or your co-authors would not want
there.
