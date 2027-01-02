# Versions and working with others

Versions are git commits that the person never sees as such.

A *version* is the folder of a document as it was when the person chose "Save a
version". Underneath it is a git commit (`decker-history`, through the `git2` library:
no git program is needed), but git's words stay in that crate.

| The person does | The host answers (`decker-host`) | Which calls |
|---|---|---|
| Save a version | `versions.rs`: saves the document, then the folder as a version | `Versions::save` |
| Compare | `comparison.rs`: works out what changed since the version and opens it as a session of its own | `decker_doc::compare`, `OpenDocument::of_comparison` |
| Go back | keeps the present as a version, restores, reads the files again | `Versions::restore` |
| Share, Send | `sharing.rs`: names the shared place, sends the versions | `Versions::share_with`, `send` |
| Receive changes | fetches, asks the session what differs, shows it, saves a version | `Versions::fetch`, `incoming`, `OpenDocument::receive` |

Two things are worth knowing before changing any of it:

- **What is received is tracked changes in the open document; a comparison is a document of its own.** Both are read
  with `decker_doc::diff`. What was received is accepted and rejected in the panel of changes, and one undo takes it
  back. A comparison changes nothing: it has its own session, its own folder with the pictures of both states, and
  goes away with its view. Each change is signed by who saved the version it first appears in
  (`Versions::since`, `diff/signed.rs`).
- **git never merges `document.md`.** decker does it, by the rules of the next section. A document with
  [chapters in files of their own](chapters.md#versions-and-sharing) is compared and merged as
  one text, the files of the version joined.

Talking to the shared place is done on the thread of the call, around questions put
to the session: the session itself never waits for the network.

## Receive: two copies made one

The rule everything below serves: **no word, entry, notation, comment, reply or mark that either person wrote is
gone unless one of them was asked.** Where `git merge` would join the two files without a conflict, Receive must
do at least as well. `decker-doc/tests/merge_laws.rs` tests both on documents made at random, the second beside
the `git` program itself; `decker-doc/tests/merge.rs` has the cases below, one by one, and
`decker-host/tests/two_people.rs` and `two_people_files.rs` two people who send and receive.

`decker_doc::merge` (`diff/merge/`) reads three documents: the last version both had (the *base*), *ours*, open
here, and *theirs*, received. Ours is the spine. Each change they made since the base is made in ours as a tracked
change with their name; what they had tracked keeps its author and its date. So rejecting all their changes gives
ours back, and nothing is compared a second time. (decker first merged, then compared the result with ours. Our
words were struck under their name, and words with a tracked change of their own came out twice.)

Blocks are matched by their label, then their content, then how alike they are, wherever they stand. Inside a
block the words are compared, and sentences say how far a change reaches.

| Case | Result |
|---|---|
| Changes in different sentences | Both apply. |
| The same sentence, words apart from each other | Both apply, and the answer counts a sentence to read again. |
| The same words, or words next to each other | A choice: ours struck, theirs inserted. Accept takes theirs, reject keeps ours. |
| The same paragraph written by both at the same place, letter for letter | There once. At two places, or written twice by one of them, each stays. `git` writes it twice when the line beside it also changed. |
| A number, or a number and its unit | A choice when both changed it. Never half of each. |
| A table | Rows and columns are matched by content. Their new row is put in our order of columns. A cell both changed is a choice, that cell alone. The rows they added or removed are listed in `revised-rows`: refused, a new one goes, and a blank row they filled is blank again. |
| A section they moved | Moved at once, with what we changed in it. The answer says "Section 3.2 moved after Section 4.1", and one Undo takes it back. |
| They replaced a picture, we changed its caption | The old figure struck, the new one inserted with our caption. |
| One deleted, the other changed or commented | Kept, as a choice. The comment keeps its place. |
| One renamed a label, the other wrote a new reference to it | The reference follows. |
| A tracked change one of us accepted or rejected | Decided for both, unless we decided the opposite: then a choice. |

"Next to each other" means with one word or none between them, in one sentence: `The wave is high` changed to
`The waves are high` here and `The wave was high` there would give "The waves was high". When in doubt, decker asks.

Comments: the replies of both are kept; "resolved" is as whoever changed it left it; a comment one deleted and the
other answered comes back.

What has no words to mark a change in:

| What | Merged by |
|---|---|
| Title block | field; lists (keywords, bibliography files) are united |
| Layout | option; of an option both changed, theirs waits as a proposal (`[[proposals]]`) |
| Captions and credits of pictures (`[[pictures]]`) | picture, then field |
| Bibliography (`.bib`) | entry, found by its key, then field. A key renamed is followed in both texts |
| Notations and acronyms (`notations.toml`) | name; the lists and the languages of the file by theirs |
| Named values (`values.toml`) | name; when both changed the same one, the whole file |
| Chapters in files of their own | with the text |
| `definitions.typ` and `.typ`, macros (`.py`), `.csv`, `.tsv`, `.txt`, `.md`, `.tex`, `.yml`, `.yaml` | line, as git does |
| `presentation.toml` in the folder of a document | line, if the result is still a presentation; otherwise the whole file |
| Pictures, drawings and any other file | the whole file |

A deletion against a change of the same thing is a clash, as two changes are.

When both changed the same one of these, ours stays in use and theirs is kept as a *difference*
(`decker_doc::Difference`), in the header of the document beside `[[proposals]]`: `[[differences]]`. For a file, theirs
is written beside ours with the name of its author, `tank-ben.png`, and the difference names that copy. The Review
panel, `decker check` and the assistants' `read_review` show it until somebody chooses "Keep mine", "Take theirs" or, for
an entry, a notation or a file, "Keep both".

**One name for two things** is no clash: both are wanted. An entry both added under one key with another title, and a
picture both added under one file name, take a free name on their side, and what they wrote that names it follows. The
answer to Receive says which.

Text and files change in one step of the undo list (`decker-session/src/open/receive.rs`): Undo puts back the files too.

The Review panel shows both sides as they are read (`decker-doc/src/readable.rs`, `decker-session/src/receiving/readable.rs`):
a reference as it prints, a symbol drawn, the fields that differ. What the files have is behind "Source".

A notation renamed on one side is renamed in the formulas the other side writes meanwhile.

**git's own marks.** A person who merges with git may leave `<<<<<<<`, `=======` and `>>>>>>>` in `document.md` or a
chapter. `decker_doc::format::read` takes each side as a whole document (`format/two_versions.rs`), and merges them by the rules
above, the base being git's `|||||||` part when it is there. The marks go at the next save; until then `decker check` has the
error `git.two_versions`. In the bibliography, the notations and `definitions.typ`, the error names the line.

**A Word file.** The export keeps the document in the file. When it comes back, `decker_convert::from_docx::back` has
three documents: the one that was sent, the same written to Word and read again (*seen*), and theirs. What theirs has as
it was seen is put back as it was sent (`diff/merge/translated.rs`), so a notation is one again in a sentence they
changed too; the merge then starts from the document that was sent. LibreOffice changes more by itself, and that is taken out
first (`diff/merge/resaved.rs`). Who tracked a change in Word signs it (`diff/signed_words.rs`); the others are signed by who
saved the file.

Three more rules:

- **What you had is saved as a version before each Receive**, as before going back to a version, and the answer says so.
  A Word file that comes back is merged by the same rules, and a version is saved first too.
- **Send is refused while received changes wait**, as they would reach the others as if you had written them. Your own
  tracked changes can be sent, and so can those of a third person that came to you marked. Which marks were made by
  receiving is read in the versions: they are in the version that says "Received changes" and in neither of the two it
  joins (`sharing.rs`, `waiting`).
- **Track changes is a setting of each person.** It does not travel.

Presentations cannot be shared yet. Their notations are in the same file as a document's, so they will merge by name
as they are.

The command line (`decker-cli/src/together/`), Python (`decker_kit/sharing.py`) and the assistants (`decker-mcp/src/tools/share.rs`)
make the calls of the panel, so the rules are the same everywhere. An assistant cannot say where a document is shared: one that
a document misled could send it to anybody. It asks before each Send (`Permission::Share`).

## A folder that is a git repository already

A folder whose `.gitignore` does not start with decker's own line is somebody's repository. A version there has the document's own
files only (`decker-history/src/own.rs`): those with a known name or in a known folder, and those the texts name. What the
person had staged stays staged. An `origin` that leads elsewhere is theirs: the shared place is the remote `decker`.

Each kind of thing merged has its file:

| File of `decker-doc/src/diff/merge/` | What it does |
|---|---|
| `mod.rs` | the merge as a whole, and its answer |
| `pairs.rs` | which block of one copy is which of another |
| `order.rs` | one order out of two, for blocks, rows and columns |
| `blocks.rs`, `fields.rs` | one block that both have: what is not text, field by field |
| `words.rs`, `tokens.rs`, `spots.rs` | a text, word by word: what is a word or a sentence, and which changes touch |
| `table.rs` | a table |
| `comments.rs` | comments and their replies |
| `title.rs` | the title block, and the captions and credits of pictures |
| `layout.rs` | the layout, option by option |
| `renamed.rs` | labels that changed name |
| `moved.rs` | what moved, in a sentence |
| `translated.rs`, `resaved.rs` | a copy that went through Word or LibreOffice, put back in our terms |

What is not text is merged where its format is known, and `decker-session/src/receiving/` brings it together: `mod.rs`
plans what each file becomes, `names.rs` finds the names both used.

| Kind of file | Merged in |
|---|---|
| Bibliography | `decker-science/src/bib/merge.rs` |
| Notations | `decker-science/src/notations/merge.rs` |
| Files by lines | `decker-history/src/received.rs`, with libgit2 |

## The address of the shared place

It travels with the document, so it may be that of a stranger, or of a private folder of this computer. Nothing is sent or asked before
the person has typed it or agreed to it (`Versions::is_agreed`): the Sharing box shows the address with a button "Use address"
in the place of Send and Receive.

| Address | Taken | Agreed to |
|---|---|---|
| `https://…` | yes | for good, on this computer: `shared_places` in the settings (not when it holds a password) |
| a folder | yes | for this document, on this computer: `shared_folders` in the settings has "document \| folder" |
| `http://localhost`, `http://127.0.0.1` | yes, for who runs a server of their own | until decker is closed |
| `ssh://`, `user@host:path` | no: the libgit2 of decker is built without SSH, and never starts `ssh` | |
| `http://`, `file://`, `git://`, `ext::…`, others | no | |
