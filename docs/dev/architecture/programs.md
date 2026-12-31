# Python and assistants

Two ways for a program to edit a document: the Python package, through `decker host`, and an assistant,
through `decker mcp`. Both use the commands of the windows, so what they do can be undone like the rest.

## Python

`decker host` is the host over stdin and stdout (`decker-cli/src/host.rs`): one JSON frame
per line, the same frames as `decker serve` (both use `decker-host/src/frame.rs`), one host
per process. Scripts get calls the windows do not need, in `decker-host/src/scripting.rs`
(`Hello` with a schema fingerprint, `Batch`, steps, `Blocks`, `Settle`, Markdown, PNG,
`Measures`). The wire types also derive `schemars::JsonSchema`; `kit/python/decker_kit/_wire/`
holds the schema and the Python types generated from it, and tests fail when they are
stale. The package `kit/python` is a thin client: it keeps no model of its own. See
[python](../python.md).

**Macros** (`decker-host/src/macros/`) are Python files run by the host, not by the window. The window
sends `Call::RunMacro`; the host opens a step on the session, starts the person's Python on
`python -m decker_kit._macro file` with a one-time token, and the script connects back over a loopback
socket (`decker.current()` then talks to that same session). Exit 0 ends the step as one undo
step; any other end rolls it back. The window only hears `Event::Macro` pushes (started, printed
lines, a question for the person, finished) and, while a macro runs, the host refuses the window's own edits to that session.
The window code is `kit/apps/ui/src/macros` and `parts/macros`. `decker.ask` is a call on that socket
(`Call::AskPerson`) that waits in `macros/ask.rs` for the window's `Call::AnswerMacro`. The macros that come with decker are in
[extensions](extensions.md).

## Assistants

A program that runs an assistant (the person's choice, with the model of its choice) starts
`decker mcp` and talks to it over standard input and output, in the Model Context Protocol
(MCP): JSON-RPC 2.0, a message to a line. The page for the person is [in the manual](../../manual/src/assistant.md). The crate
is `decker-mcp`; its `lib.rs` has a table of the modules.

Six of the tools are about the person's libraries and need no document: see [the managers](managers.md#assistants).

**The tools are made for their reader.** They are some thirty, not the hundred and twenty calls of a
window. An assistant has little room and asks once for all it wants: `edit_document` and
`edit_presentation` take a list of edits, made one after the other on a draft
(`edit::Draft` of `decker-doc` and `decker-slides`: a copy, with the operations that made
it), then as one step of undo named after the program ("Helper: Split slide 4"), or not at
all. An answer names things by the ids the other tools take, is cut at about four pages with
the place to go on from, and says what to do next. Blocks travel as the Markdown of
`document.md`, slides and elements as the fields of `presentation.toml`
(`decker_slides::format::fields`), so that there is no third way to write a document. The
schemas of the arguments are generated from the Rust types (`schema.rs`). What is wrong with a call is said by the tool, in words the assistant can act
on, not by an error of the protocol.

**What the list of the tools may take.** A program gives its assistant the whole list, with every
schema, at the start of a conversation, and it stays there: what it takes is taken from the
person's text. We allow it **58,500 letters**, some 14,500 tokens at four letters to a token. That number
is ours: it is no limit of a program or of the protocol, which gives none. It is the size the list had
in December 2026, when we stopped it from growing. It is measured on the JSON of `tools/list`, answers' schemas
included, by the test `every_tool_is_described_within_reason` (`tools/mod.rs`), and stood at 52,400
when this was written. To make room, in this order:

1. **Words for an assistant are not comments for a maintainer.** The arguments of a tool are types of
   `decker-mcp`, whose comments are written for the assistant and sent. The fields of a slide, an element, a
   title block or the metadata of a file are types of the documents: their comments are not
   sent, and their words are in `decker-mcp/src/words_of_fields.rs`. A field without an entry there
   fails a test.
2. **What few calls need is told when asked.** An element has some seventy fields:
   `edit_presentation` describes the sixteen usual ones and names the others, which the tool `describe_fields`
   describes. The same can be done for any long list.
3. **A type is described once**; the other places name it in words ("as for `add_elements`"), since some
   programs do not follow a `$ref`.

**The tools are given the open document itself**, on the thread of its session
(`decker-host/src/inside.rs`): they are Rust beside the host, and what they do does not fit in
one call of `messages.rs`.

**Two forms of the protocol.** The revision of 2026-07-28 did away with the handshake: each
request says who sends it. Most programs still shake hands (2025-11-25, 2025-06-18). Both are served
(`protocol.rs`); a tool does not know which.

**Our own protocol layer.** The official Rust SDK (`rmcp`, Apache-2.0) was looked at and not
taken. It rests on an async runtime (tokio, futures, tracing and what they bring), where the
Kit has threads and channels everywhere; what we use of the protocol is three requests and one
question. That is `rpc.rs`, `protocol.rs` and `server.rs`, some 900 lines with their tests, nothing new
to build on Windows, and the official schema was used to check every kind of answer. If the server
ever needs resources, prompts or HTTP, look at the SDK again.

**On the open window.** Before it opens a file, `decker mcp` asks the running apps whether
they have it open (`decker-mcp/src/link`). If one has, the *call of the tool* goes there, not
the calls of the host it is made of: the tool runs in the app beside the session, with the
same code, so an edit is one step of undo in the window and travels to it as any other.

- *Finding each other.* Write and Stage open a **door** when they start: a Unix socket, or a
  named pipe on Windows (the crate `interprocess`), and a file that says where, in a folder only
  the person can enter (`$XDG_RUNTIME_DIR/decker/run`, else `run` beside the working folders).
  Several apps have a file each; `decker mcp` asks them all, every time, so that a document
  opened or closed meanwhile is found where it is. The file of an app that crashed is removed
  by whoever finds nobody there.
- *Who may come in.* Whoever can read that file: the person's own programs. Never a port. The
  first line must repeat a random word from the file, which matters on Windows, where the
  names of pipes can be listed.
- *One mechanism.* The frames and `pipes::Remote` are those between Stage and Talk;
  `Remote::call_while` lets a caller give up, which takes a question off the screen.
- *What the person sees* is kept by the host (`decker-host/src/assistants.rs`) and pushed whole
  as `Event::Assistant` each time it changes; `parts/assistants/AssistantBar.svelte` draws it. The
  answers are calls (`AnswerAssistant`, `StopAssistant`), which an assistant has no way to make:
  the door takes tools only.
- decker Talk only shows a presentation, and has no door. `decker serve --assistants` opens
  one, for the browser tests.

## Comments and proposed changes on slides

A presentation is reviewed as a document is: the same `Comment`, signed changes, the same
`Decision` (accept or reject), a panel with the same words (`parts/slides/SlideReview.svelte`).
One thing differs, on purpose: **where a change that waits is kept**. In a document the
words added and removed both stay in the text. Two states of a slide cannot lie one over
the other and be read, and every output, number and search would have to leave one out. So
the slides are always those agreed on, and `Presentation::review` holds beside them
(`decker-slides/src/review.rs`):

- `comments`, each about a slide, an element, or the whole;
- `proposals`, each about one slide: add, remove, move, or change. A change keeps the slide as
  it was and as it would be. What the person did since is told apart element by element
  (`merged`): it is kept, unless both changed the same element; the proposal then no longer
  applies and says so.

An assistant's edits with `propose` are made on a draft of the presentation *as proposed*
(`Presentation::as_proposed`), and what differs from the slides becomes the proposals
(`Editor::propose`): a second request builds on the first. A change of a layout or a theme is
proposed too, field by field ([Proposing changes of the design](design-proposals.md)), and so are the title block of a
talk and the layout of a document. The file has `[[comments]]` and `[[proposals]]`, which name slides and elements by
their rank (`format/review.rs`). `Call::SlidesProposed` typesets a slide as it would be, for the
panel. No tool accepts or refuses.

## What an assistant must not be able to do

An assistant acts on what it reads, and what it reads may be written by someone else. Assume
its model has been talked into helping an attacker; then:

- **It must not run code.** No tool takes code. `run_macro` runs only a file that is already
  among the person's or the document's macros, after the person agreed to that file's very
  text (the yes is void when the text changes, and does not mark the document's macros as
  trusted). No tool writes a macro: an export must have the ending of its format and Typst's own
  sandbox keeps Typst code off the disk and the network.
- **It must not read or write elsewhere.** Every path is resolved, links followed, and
  compared with the folders the person gave (`access.rs`); outside, the person is asked about
  that one path. Inside a document, a name (a picture, a bibliography) cannot lead out of its
  folder (`Folder::inside`, Typst's `Files`).
- **It must not answer for the person.** Questions go to the person through the window or
  the program (`consent.rs`, `server.rs`), never through an argument. An answer comes back with a
  ticket that is random, good once, for fifteen minutes, and only for the call it was given
  to. It cannot accept its own proposals, nor undo the person's steps; restoring a version keeps the
  state before as a version.

What is left: the text of the document goes to the model, that is the point of it; a link the
person (or a repository they cloned) put inside a document's folder is followed, since
people link their figures; and a
document in the folders given can be spoilt, which undo and versions repair. A program that
runs an assistant usually has tools of its own (a shell, files): decker cannot limit those.
