# From a key to the page

What happens between a key press and the page that changes, and the four parts it goes through: the window,
the host, the session, the typesetter. Read this page first: the rest of decker is made the same way.

## The path of an edit

What happens when a letter is typed in decker Write, with the file to open at each step:

| | Step | Where |
|---|---|---|
| 1 | A hidden text field over the page receives the letter | `ui/src/parts/Pages.svelte` |
| 2 | The window sends `Input::Type("a")` | `ui/src/document/open.svelte.ts` (`input`), `ui/src/backend/` |
| 3 | The host finds the session it is for | `decker-host/src/host.rs` |
| 4 | The session's thread takes it from its queue | `decker-session/src/worker.rs` |
| 5 | It becomes a command, at the selection | `decker-session/src/open/input.rs` |
| 6 | The command makes operations and applies them | `decker-doc/src/edit/typing.rs`, `operation.rs` |
| 7 | The document is typeset again | `decker-typeset/src/typeset.rs` |
| 8 | The pages that changed go back to the window | `decker-session/src/view.rs`, `Event::Delta` |
| 9 | The window draws them, then the caret | `ui/src/parts/Pages.svelte` |

To see it happen, switch on the [debug mode](../diagnosing.md): the log has a line for each of these steps.

In more detail:

1. The window sends what the person did, as it is: `Request::Input(Input::Type("a"))`.
   It does not know what the key means.
2. The app passes it to the **session** of that file (`decker-session`), which puts it
   in the queue of the session's thread and returns at once.
3. On its thread, the session works out what the input means where the selection is
   (`open/input`): here, the command `Command::Insert`. The command (`decker-doc`)
   builds **operations** and applies them; what undoes them goes on the undo stack
   (letters typed in a row share one step). The revision number of the document goes up
   by one, and the caret moves after the letter.
4. When its queue is empty, the session typesets (`decker-typeset`, next section) and
   runs the checks. Three keys pressed while it was busy are typeset once.
5. The session sends an `Event::Delta`: the pages that changed, the diagnostics, the
   word count, whether the document is modified, with the revision number they belong
   to; then an `Event::Shown`: where to draw the caret and the selection on those
   pages.
6. The window draws the delta. If it carries an older revision than one already shown,
   it is ignored.

## Between a window and a session

A window is written in TypeScript, a session in Rust. They exchange messages, defined
once, in `decker-host`:

- a **call** from the window, with its **reply** (`Call`, `Reply`): open, input, save, a
  question;
- a **push** from a session (`Push`): the pages that changed, the caret.

As JSON, a call reads `{"type": "Save", "value": {"session": 1}}`.

The TypeScript types of the messages, and of everything they hold (a block, a layout,
a diagnostic), are **written from the Rust types** into `kit/apps/ui/src/wire/` by
`cargo run -p decker-host --example wire`. A test fails when they are out of date; the
TypeScript compiler then shows every place of the front end a change concerns.

`Host` answers the calls and does not know how they travel: through Tauri in an app,
through a web socket when the front end is developed in a browser, directly in tests
(`crates/decker-host/tests/host.rs`, where a whole editing session is played in JSON).

In the desktop apps the calls are sent one after the other (`ui/src/backend/ordered.ts`),
so that keys reach the session in the order typed. The cost: a call that never answers
holds every call after it. Nothing may fail in silence, then:

- a call refused (`Reply::Failed`) or that could not be made at all is said in the window
  (`refused`, in the status bar) and is in the log; so is a call that has not answered after 10 seconds;
- the calls about the diagnosis itself (`Call::Diagnosis`) go at once, outside the order: "Copy
  diagnostics" answers when nothing else does, and when the program does not answer the window says
  what it knows alone.

## Inside the session

`decker-session` is read in this order:

| File | What it holds |
|---|---|
| `folder.rs` | The files: reading, saving without ever leaving half a file, the recovery copy |
| `companions.rs` | The notations and bibliography files of the document |
| `history.rs` | Undo and redo |
| `view.rs` | The pages, and which of them changed |
| `check.rs` | The checks of the document |
| `count.rs`, `complete.rs` | Word counts; completion after `@` and in formulas |
| `open/mod.rs` | `OpenDocument`: all of the above put together, as plain calls |
| `open/input.rs`, `input/keys.rs`, `input/mouse.rs` | The selection, and what each key and click does |
| `worker.rs` | `Session`: the thread, which only carries messages to an `OpenDocument` |
| `project.rs` | A Typst project ([files](files.md#typst-projects)) |
| `slides/` | A presentation: `OpenPresentation` and `SlideSession` ([slides](stage.md#the-session-of-a-presentation)) |

The logic is in `OpenDocument` and is tested without a thread (`tests/open.rs`); the
thread is tested for what only it does (`tests/session.rs`): order, coalescing, closing.

## From a document to its pages

What `decker-typeset` does, in the order of its modules:

1. `write`: the document becomes Typst source. The source is built as a tree
   (`source`), so that escaping is done in one place and each piece remembers which text
   of the document it comes from. The source only says *what* there is:
   `#figure-block(..)`, `#theorem-block(..)`.
2. `template/decker.typ`: *how* it looks. It is plain Typst, served to the compiler as
   `/decker.typ`, and takes the resolved layout as an argument.
3. `engine`: the Typst compiler, in a closed world. What it serves comes from four
   places only: the source; the document's folder (`Files`: pictures, `.typ` files, and
   the font files of `fonts/`, read again when they change); modules made for the run
   (the notations, `definitions.typ`, the layout's template: their text is given in
   `Options`, so a mistake in them names its file and line, `Diagnostic::file`); and
   what decker carries (the fonts of `typst-assets`, and the Typst packages of
   `packages/preview/`, embedded by `build.rs` and read in `src/packages.rs`). A package
   that is not carried is refused with a message, never fetched.
   `definitions.typ` is imported by the source (`#import "definitions.typ": *`) and its
   module is handed to `decker.styled-block` and `decker.styled-text`, which call the
   function named like the style. When Typst refuses one of these files outside a block,
   `typeset` leaves the file out and reports it (`Typeset::file_problems`).
4. `typeset`: if Typst refuses a block, that block is set aside, shown as a red box, and
   the rest is compiled again.
5. `geometry`: the compiled pages are read back to know where each character of each
   text is: that is how the caret is drawn and how a click finds its place.
6. `output`: pages as SVG for the window, PDF for export.

## The two views of a document

A document can be edited in its pages or as its source (Markdown with Typst formulas),
side by side. There is one open document behind both:

- typing in the pages is an `Input`; the session turns it into a command;
- typing in the source sends the whole text (`Call::SetSource`) after a short pause.
  The session reads it as a document and changes the open one into it
  (`Editor::rewrite` in `decker-doc/src/edit/rewrite.rs`): the blocks are lined up, a
  block that was edited keeps its identity and takes its new content, the others are
  inserted or removed. It is one command: one step of undo, one typesetting.

After any change the pages are pushed; the source pane asks for the text again
(`Call::Source`) unless the keyboard is in it, so that text is never replaced under
the fingers. A source that cannot be read changes nothing and is reported.
