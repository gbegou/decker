# Versions and working with others

Versions are git commits that the person never sees as such.

A *version* is the folder of a document as it was when the person chose "Save a
version". Underneath it is a git commit (`decker-history`, through the `git2` library:
no git program is needed), but git's words stay in that crate.

| The person does | The host answers (`decker-host`) | Which calls |
|---|---|---|
| Save a version | `versions.rs`: saves the document, then the folder as a version | `Versions::save` |
| Compare | reads the text of the version, sends it to the session | `OpenDocument::show_changes_since` |
| Go back | keeps the present as a version, restores, reads the files again | `Versions::restore` |
| Share, Send | `sharing.rs`: names the shared place, sends the versions | `Versions::share_with`, `send` |
| Receive changes | fetches, asks the session what differs, shows it, saves a version | `Versions::fetch`, `incoming`, `OpenDocument::receive` |

Two things are worth knowing before changing any of it:

- **Comparing and receiving are tracked changes, not a view of their own.** The older
  text (or the co-author's) is read as a document; `decker_doc::diff` gives our
  document with what differs marked; `Editor::rewrite` turns the open document into
  it as one command. The person accepts and rejects in the panel of changes, and one
  undo removes the marks.
- **git never merges `document.md`.** When both sides changed the document,
  `decker_doc::merge` (`diff/merge.rs`) brings their changes into ours block by block;
  where both changed the same paragraph, theirs is shown as a change to ours. Other
  files (pictures) are copied from them unless we changed the same file. A document with
  [chapters in files of their own](chapters.md#versions-and-sharing) is compared and merged as
  one text, the files of the version joined.

Talking to the shared place is done on the thread of the call, around questions put
to the session: the session itself never waits for the network.

## The address of the shared place

It travels with the document, so it may be that of a stranger, or of a private folder of this computer. Nothing is sent or asked before
the person has typed it or agreed to it (`Versions::is_agreed`): the Sharing box shows the address with a button "Use address"
in the place of Send and Receive.

| Address | Taken | Agreed to |
|---|---|---|
| `https://…` | yes | for good, on this computer: `shared_places` in the settings (not when it holds a password) |
| a folder | yes | until decker is closed: a document could name later a folder that holds something else |
| `http://localhost`, `http://127.0.0.1` | yes, for who runs a server of their own | until decker is closed |
| `ssh://`, `user@host:path` | no: the libgit2 of decker is built without SSH, and never starts `ssh` | |
| `http://`, `file://`, `git://`, `ext::…`, others | no | |
