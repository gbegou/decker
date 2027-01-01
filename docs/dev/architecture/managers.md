# The managers and decker Library

A person has a bibliography and a set of notations for all their documents: the **libraries**. A document has its own
copy of what it uses. The managers inside decker Write are described with [the apps](apps.md#the-bibliography-manager);
this page is about a library open **by itself**, in a window of decker Library, and about what comes from outside: a
DOI, files, an assistant.

## One path for both

A presentation answers the calls about notations as a document does (`slides/notations.rs` beside `open/notations.rs`; what
changes the file is the same code). A new name goes in the formulas, the texts, the tables, the notes and the layouts. Entries
of a presentation are only added, by a file, a paste or from decker Library.

## One base for three libraries

`OpenLibrary` (`decker-session/src/manager/`) is a `.bib` file, a notation file or the `pictures.toml` of [a library of
pictures](pictures.md#the-library) with undo, without a document. It uses the
same pieces as a document's manager:

| | A document or a presentation | A library |
|---|---|---|
| The file, kept as written | `BibSource`, `NotationSource` | the same |
| A change | `BibChange`, `NotationChange`, made by `open/apply.rs` | the same |
| What the window asks | `Call::BibEntries`, `ChangeBibEntries`, `Notations`, `ChangeNotations` | the same calls, with the number of the library |
| Undo | the history of the document or the presentation: a step holds what the file was and what follows it in the text | texts of the file, in `OpenLibrary` |

What is held differs from one kind to another, and `LibraryContent` (`manager/content.rs`) is where that is said: how the text is read,
which change it takes, what a window is shown, what goes to a document. `OpenLibrary` has the rest once, and asks its content.

The three windows have one list, `ui/src/parts/library/ManagedList.svelte`: the search, the keywords, choosing with the mouse and
the keyboard. A window gives it what was found, how an entry looks, and one of three shapes: rows, cards, or sections under
titles.

The pictures have one call of their own to list them and one to change them (`ManagerCall::Pictures`, `ChangePictures`), since a document has
no manager of pictures. All the rest is shared: `LibraryKind` in the settings and on the command line, the reading and the writing, undo, the
watch, the errands, the frame of the window. In the interface, what differs from one kind to another is a table, `ui/src/library/kinds.ts`:
a new kind is an entry there, a window for its content, and its words.

A library has a number like a document (`SessionId`): the host looks for it among its libraries first
(`decker-host/src/manager/mod.rs`, `manager_call`), so the lists and the forms (`ui/src/parts/bibliography`,
`parts/notations`) work on either. What only a library has goes through `Call::Manager` (`ManagerCall`, in `decker-host/src/manager/messages.rs`).

| Folder | |
|---|---|
| `decker-session/src/manager/` | the file, export, attached files and their folder, profile, proposals |
| `decker-host/src/manager/` | the calls, the errands between programs, the watch |
| `decker-papers/` | PDF text, identifiers, the lookup of a DOI |
| `apps/library/` | the windows; what they share with Write is in `ui/src/library/` and `ui/src/parts/library/` |
| `decker-mcp/src/link/neighbors.rs` | finding and starting decker Library |
| `decker-mcp/src/tools/library/` | the tools of an assistant |

## Writing the file

Every change is written at once: read again, changed, written beside the file, renamed over it. If the file changed
since it was read, the change is made on the new text; a change that no longer applies (its entry is gone) is refused
with a sentence. `kept_text.rs` keeps the encoding (UTF-8, with or without its mark, or Windows-1252): a character that
the old encoding lacks is refused, not replaced.

`watch.rs` looks at the dates of the open files once a second and tells the windows (`Event::Library`), those of the
documents that show the library too. A date and a length, not the notifications of the system: these miss files in
synced folders and on network drives, which is where these files are.

A window keeps a form that is being filled in when the file changes under it. The form is applied to the new text when
it is saved.

## One window for a file

The windows belong to one app, decker Library, which runs once. A program for each manager was considered
and left: each would carry the same 70 MB (Typst, its fonts), and a person with two open would have two
processes for one task. The two entries in the menu of the system start the same program with a word, `bibliography` or
`notations`, and each has its icon. **Picture from library…** starts it with `pictures`, which has no entry and no icon of its own yet. A window has the icon of what it shows. On Windows and in some Linux desktops the
windows of both are grouped under one button of the task bar; on a Mac there is one application, whose first window
offers the two.

`neighbors::take_turn` is the first thing the program does. It takes a lock on `library.lock`, in the folder where the
programs of a person leave their doors (see [the assistants](programs.md)). Who has the lock is the one. Another start
asks the running one, through its door, to show the file (`Errand::Show`), then ends. If the first is still starting,
the second waits. The system gives the lock back however the program ends.

So a button of decker Write only has to *start* decker Library with the file and `--from` the document. The window comes to
the front if it is there, and is told which document asked. `apps/library/e2e/app.smoke.mjs` does all this with the
real programs.

In a browser (`decker serve`) there is no second program: a page is a window.

## With an open document

`errands.rs` has what a program does for another: say what it has open (`Places`), what a document uses (`Used`), take
entries (`Give`), say where keys are cited (`Cited`), take other keys (`Follow`), show a library (`Show`). A program first asks its own host, then the others through their doors
(`Neighbors`). Citing from decker Library is `Give`: the document's session makes one step of undo of it, with the
entry copied and the citation at the caret, as from the docked panel. The entry travels as text, without the person's
own fields and with its abbreviations written out. A key the document has with another content comes back as a clash,
and the person chooses (`OnClash`): leave it, replace it, or keep both, the newcomer under a key that tells it apart. The
same entry is then found again by its content, whatever its key, so it is never copied twice.

## Keys

Every key is made by one function, `BibSource::key_for` in `bib/patterns.rs`, from the person's `KeyRule`: a pattern, and
what is done when the key is taken. A new entry, a record looked up, a PDF dropped, an import, a paste in a document and the
button of the form all go through it; the window asks for a key (`MakeKey`) and makes none.

- **The default has a word of the title** (`roe1981approximate`), so keys clash rarely.
- **A clash is told apart by the next telling word of the title**, a letter only when there is none left (or when the
  person prefers letters). `roe2001b` says nothing in a document that cites only that one.
- **The entry that is there never changes.** `TellApart` renames it when the person asks.

A key is not only the library's: it is written in every document that cites it. So before keys are made again the window
asks what would change (`NewKeys`) and where it is cited (`citing.rs`), in every program that runs; so it does when a key
that is cited is typed over in the form, when one an assistant proposes is taken, and when a merge makes one disappear
(`NewKeys.before`). A document that is open
can follow, its citations and its copy in one step of undo (`RenameMany`). A presentation cannot: it can take entries, but
a change of its bibliography file is not in its undo yet. It keeps the old keys, which its own copy still has. Where a
document reads the library itself instead of a copy, the box says that citations with an old key will find nothing.

## The person's own fields

Two fields of an entry are the person's: the summary and the paths of the files (`bib/personal.rs`, `PRIVATE_FIELDS`). They
stay out of a document's copy and of an export unless asked.

The summary is in **`comment`**. The choice was made by looking at what others do with it: JabRef shows it as the comments of
the entry, on several lines, and reads Markdown; Zotero imports it as a note; BibTeX styles ignore it. An invented
field would be kept by JabRef and lost by Zotero. A summary already in `annotation`, `annote` or `review` is read and
rewritten where it is. `abstract` is another field: the publisher's.

## Attached files

They are in `file` (`bib/attached.rs`), as JabRef and Zotero write it: `description:path:type`, several between `;`, with a
backslash before `:`, `;` and `\`. The bare paths Zotero writes for BibLaTeX and a drive without its backslash
(`C:\papers\a.pdf`) are read too. Only the file that changes is written anew. A path is relative to the library when the file is below
its folder.

Where each file is (`manager/files.rs`) is asked for the entry shown only, never for a whole library:

- **A missing file stays**, shown as such, until the person says where it is.
- **A shared folder of the network** (`\\server\papers`) is not looked at before the person opens the file: Windows would
  send their name to a server that somebody else may have written in the library.
- **What is opened.** A library comes from anyone. Only documents, data, pictures and films are opened (`OPENED`, a list of
  endings); a program, a script, an archive, an Office file with macros or a file without an ending is only shown in its folder, on every
  system. A list of what is refused would never be complete.
- **Links.** `OpenPage` takes `https://` and `http://` only, so a `file:` in `url` opens nothing. A DOI goes to doi.org, an `eprint` to arXiv
  or HAL. This is the person's browser, not a connection of decker.

**One folder for all** (`manager/storing.rs`, `FileRule` in the settings) is off by default. When it is on, a file dropped
or attached is stored under a name made by a pattern (`bib/file_names.rs`), in the language of the key patterns, which is
JabRef's; `:snake` and `:ascii` are ours. A name is made good for Windows on every system, since a library travels.

- A PDF an assistant proposes stays where it is until the person takes the proposal; it is then stored like one they
  attached (`store_new`).
- Copying is the default: a file in Zotero's storage or in the downloads may be another program's.
- Nothing is written over, and no file of the person's is deleted. The same bytes are not stored twice for one name.
- The files go first, then the library. When it cannot be written they go back. Undo moves back what was moved
  (`Step::moved`); copies stay.
- A file in the folder already is left with the name it has. "Rename by pattern" and "Store in folder" say first
  how many files and which names.

It is for `.bib` files, a person's own or the one in the folder of a document. A document in one file (`.dkw`, `.dks`) has no
folder beside its bibliography that travels with it: papers stored outside would be named by paths that mean nothing to a co-author, and
inside they would be sent to everyone the document goes to. So nothing is attached there.

**Many at once.** The window sends one call for each file (`apps/library/src/batch.svelte.ts`), so it can show how far it is, stop, and be
used meanwhile. The calls have a number in common, and the steps of undo with the same number are one
(`OpenLibrary::together`). A PDF whose bytes an entry has already is not taken again; sizes are compared first. Of a folder,
the PDF files in it are taken, not those of the folders inside: a drop of the wrong folder should not bring a disk.

## The network

**decker makes no connection to the internet except these, each for an action of the person:**

| Action | To | What is sent | Allowed by |
|---|---|---|---|
| Look up DOI, Complete from DOI | `https://doi.org/`, which redirects to the publisher's registry (Crossref, DataCite…) | the DOI, or the arXiv number as a DOI; the name `decker` | a question the first time, naming this; then Options |
| Get or update decker's Python | the release of python-build-standalone on GitHub ([Python](python.md#deckers-own)) | nothing but the address of the file | clicking the button |
| Share, Send, Receive changes | the git address the person wrote ([sharing](sharing.md)) | the versions of the document | writing the address |

A new one needs: its line here and in the manual, an action that names it, a question that says what is sent and to whom,
and tests against a server of their own. It is never made in the background.

`decker-papers/src/lookup.rs` has the only code for the first. It checks nothing about consent: the host does
(`answers.rs`, `may_look_up`), and refuses the call when it was not given, whatever the window does. It never tries twice and
gives up after 20 seconds. The answer is a record like a file from a reference manager: it goes through the same reader, and
is shown field by field; nothing is written before the person takes it. For several entries at once only fields that are empty are
written, one entry after the other, as one step of undo. Tests name a server of this computer in
`DECKER_DOI_REGISTRY`; an address of any other computer there is ignored. No test, and nothing in the CI, asks doi.org.

Why `ureq` and `rustls` with `ring`: [third-party material](../third-party.md#papers-and-dois-decker-papers).

## Papers

`pdf.rs` reads the text of a PDF with `hayro-interpret`: the letters with their places, put back in words, lines
and paragraphs. The title and the authors are those the file says of itself; many say nothing. No title is guessed from
the first page: a DOI found there is worth more, since "Complete from DOI" then gives a record that is right. An entry is
**Incomplete** when a needed field is missing: no field of decker's own is written for it. A PDF
that is a scan has no text, and gives an entry named after its file.

## Assistants

`decker mcp` has six tools for the libraries, which need no document: `search_library`, `read_entries`, `read_paper`,
`research_profile`, `propose_entry`, `propose_notation`; and a prompt, `summarize_paper`, which gathers the person's
profile, the rules of a good summary and the order of the tools. The person's own libraries are read without a question,
since they named them in decker; another file is asked for.

**An assistant never writes in a library.** A proposal goes to a file of the settings folder, `proposals/`, one for each
library, so it can be left while no window is open. The window shows each value beside what is there *now*
(`proposals.rs` fills it in when the proposal is shown). What the person takes is an ordinary change, undone like any.

The profile (`profile.rs`) is in `settings.toml`: a text, and one for each keyword the person chose.

## Tests

| | |
|---|---|
| `decker-science`, `bib/` | files kept byte for byte, abbreviations, personal fields |
| `decker-session/tests/manager.rs` | changes, undo, another program writing, encodings, merging, export, PDF, proposals |
| `decker-session/tests/library_files.rs` | files attached, missing, stored, moved and undone; many dropped at once |
| `decker-host/tests/` | the calls, the consent, errands between two hosts |
| `decker/tests/mcp_library.rs` | a stub assistant, from the PDF to the entry the person took |
| `apps/library/e2e/*.test.mjs` | the windows in a browser, alone and beside decker Write; a registry of the test's own |
| `apps/library/e2e/app.smoke.mjs` | the real program: one process, one window for a file, beside decker Write |
