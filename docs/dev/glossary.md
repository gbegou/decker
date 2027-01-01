# Glossary

Four lists: the words of Rust that the code uses, explained for someone coming from another
language; those of the front end; decker's own vocabulary; and the words of the interface. The code's comments point here instead of explaining
a concept each time.

## Rust

**Crate.** A library or a program, the unit Cargo compiles. `use decker_doc::Block;` brings
a name of the crate `decker-doc` into a file.

**Module.** A named part of a crate, usually one file. `mod case;` in `lib.rs` says the
file `case.rs` belongs to the crate. Items are private to their module unless marked `pub`.

**`pub`, `pub(crate)`.** Visible from other crates; visible only inside this crate.

**Struct.** A record with named fields. **Enum.** A value that is one of several named
variants, each of which may carry data: `enum Shape { Circle { radius: f64 }, Square }`.
Enums are how the model says "a block is a paragraph *or* a figure *or* …".

**`match`.** Chooses code by the variant of an enum (or the shape of any value). The
compiler refuses a `match` that forgets a variant, which is why adding a kind of block
shows every place that must handle it.

**`Option<T>`.** A value that may be absent: `Some(value)` or `None`. Rust has no null.

**`Result<T, E>`.** The outcome of something that can fail: `Ok(value)` or `Err(error)`.

**`?`.** After an expression that gives a `Result` (or `Option`): if it is an error, return
it from the current function now; otherwise continue with the value. `let text =
read(path)?;` reads "read, or give up with its error".

**`unwrap()`.** Takes the value out of an `Option` or `Result` and stops the program
(panics) if there is none. Allowed in tests only.

**Panic.** The program stops the current thread with a message. A failed `assert!` panics;
that is how a test fails. Library code returns errors instead.

**Ownership and borrowing.** Every value has one owner; when the owner goes away the value
is freed. `&value` lends it for reading (a *reference*), `&mut value` lends it for
changing; the compiler checks that nothing is changed while it is lent for reading. Most
compiler errors a newcomer meets are about this; `.clone()` (make a copy) is an honest way
out when in doubt.

**`String` and `&str`.** An owned text, and a borrowed view of one. Functions take `&str`
and return `String`.

**`Vec<T>` and `&[T]`.** A growable list, and a borrowed view of one (a *slice*).

**Trait.** A set of functions a type promises to have, like an interface. `impl Display
for Diagnostic` gives a diagnostic its printed form. **`derive`.** `#[derive(Debug, Clone,
PartialEq)]` above a type asks the compiler to write the usual traits for it: printing for
debugging, copying, comparing.

**Generic, `impl Trait`, `dyn Trait`.** `fn largest<T: Ord>(items: &[T])` works for any
type `T` that can be ordered. `impl Fn(&Case)` as a parameter means "any function taking a
case". `Box<dyn Error>` means "some error, whichever type, behind a pointer".

**Closure.** A function written in place, which can use the variables around it:
`|part| part.name == name`.

**Iterator.** A sequence produced one item at a time: `items.iter().filter(…).map(…)
.collect()` reads "of the items, keep those that…, turn each into…, gather the results".

**Lifetime (`'a`).** A name for how long a reference stays valid, written when the
compiler cannot work it out. The Kit keeps them out of public interfaces.

**Macro.** A name ending in `!`, such as `println!`, `format!`, `assert_eq!`, `vec!`: code
that writes code. The Kit uses the standard ones and defines none.

**Attribute.** A `#[…]` line that qualifies what follows: `#[test]` marks a test,
`#[cfg(test)]` compiles the item only for tests, `#[derive(…)]` see above.

**Doc comment.** `///` above an item, `//!` at the top of a file for the file itself.
Written in Markdown; `cargo doc` turns them into the reference; code blocks in them are run
as tests.

**Thread, channel.** A thread is a line of execution running alongside others; a channel
is a queue through which threads send each other messages. A session is a thread that
receives requests and sends back deltas.

**Workspace, `Cargo.toml`, `Cargo.lock`.** Several crates built together; the file that
describes a crate and its dependencies; the exact versions of the dependencies in use,
kept in git so that everyone builds the same thing.

**clippy, rustfmt.** The linter and the formatter: `cargo clippy`, `cargo fmt`.

## The front end

**TypeScript.** JavaScript with types: `let count: number`. The types are checked before the program runs and then
removed.

**Svelte, component.** A `.svelte` file is one piece of a window: its logic, its HTML, its style. `$state(…)` is a value
the page follows: when it changes, what shows it is drawn again. `$derived(…)` is worked out from others. `$props()` are
what the component is given.

**Tauri.** What turns a web page and a Rust program into a desktop app. The page calls Rust with `invoke`, Rust tells
the page with events.

**WebView.** The part of the system that draws the page: WebView2 on Windows, WebKit on Linux and macOS.

**npm, workspace.** The build tool of the front end; several packages (`ui`, `write`, …) built together.

**Promise, `await`.** A value that comes later; `await` waits for it without blocking the window.

**vitest, Playwright.** What runs the unit tests of the front end; what drives a browser in the end-to-end tests.

## decker

**Kit.** The whole: the libraries, the command line and the four apps. **decker Write**
edits documents, **decker Stage** edits slides, **decker Talk** presents, **decker Library**
keeps the bibliography, the notations and the pictures.

**Document.** What Write edits: a folder with `document.md`, or that folder packed as one `.dkw` file.
**Presentation.** What Stage edits and Talk shows: `presentation.toml`, or a `.dks` file. A `.dkl` file holds
layouts and themes only. **Working folder.** Where an open `.dkw` or `.dks` file is unpacked.

**Block.** A piece of a document that stands by itself: a heading, a paragraph, an
equation, a figure, a table, a list. **Inline element.** A piece of a text: a run of
characters, a formula, a note, a link, a citation, a cross-reference.

**Position.** A place in a document: a block, a part of it (the caption, a cell) and an
offset in that part's text.

**Operation.** One change to a document, as data. **Inverse.** The operation that undoes
it. **Transaction.** Several operations undone together.

**Revision** (of a text). An insertion or deletion kept visible with its author: a tracked
change. **Revision number** (of a session). A counter that goes up at each change, used to
tell a fresh answer from a stale one.

**Layout.** How a document looks: page, fonts, headings, numbering. **Resolved layout.**
The same after every option has been worked out into the values the outputs print.
**Journal.** The record of a journal's class (a file under
`decker-layout/journals/`): the base layout of its page, how its title block is written
and read, its bibliography style. See [Add a journal](journals.md).

**Notation.** A command of one's own for formulas, with a name, arguments and a body.

**Session.** An open file, alive on its thread. **Delta.** What changed in the view after
a request. **Diagnostic.** A problem of the document told for its author (a broken reference,
a formula that does not compile), with a severity, a place and a hint.

**Version.** The folder of a document as it was when the person saved it as one: a git
commit. **Shared place.** Where co-authors send their versions and receive those of the
others: a repository on a git host, or a folder they all reach (git's *remote*).
**Base, ours, theirs.** In a merge: the version both copies started from, the copy open
here, the copy received.

**Theme, layout, placeholder** (of slides). The fonts, colors and background of a talk; a kind of slide made on it; a place of a layout that a
slide fills. **Element.** What is on a slide. **Build, click, step.** What happens on a slide: at a click, one or more
steps (appear, move…).

**Library.** The person's own `.bib` or `notations.toml`, or their folder of pictures, for all their documents.

**Host.** What holds the open sessions of a program and exchanges messages with its windows. **Call, reply, push.** A
message of a window, its answer, and what a session says by itself.

**MCP.** The protocol by which an assistant's program uses decker's tools (`decker mcp`).

**Project.** A document written directly in Typst (`.typ`), edited as source only.

**Corpus, case.** The tests kept as data files; one of them.

## Words of the interface

One word for one thing, in the menus, the panels, the messages, the manual, the command line, the Python
package and the tools for assistants. The rules are in [the words of the interface](wording.md); the texts
are in `kit/apps/ui/src/words/`. The last column says what the word replaces, or how the code calls it where the
two differ on purpose.

| Word | What it is | Not |
|---|---|---|
| **Entry** | an item of the bibliography, as in BibTeX | reference; "work" is the publication itself, of which several entries can be records |
| **Citation** | the mark in the text that points to an entry | reference |
| **Citation key** | the name an entry is cited by (`smith2020`) | key alone |
| **Answer key** | the copy of an exam with its solutions | key |
| **Paper with answer spaces** | the copy of an exam with a space under each question | single booklet |
| **Answer booklet** | the answer spaces alone, to hand out beside the questions | |
| **Tag** | a word on a block or a slide that says which editions have it; "accessibility tags" and a language tag are what others call so | keyword |
| **Keyword** | a word on an entry or a notation, to find it | tag |
| **Cross-reference** | a pointer to a figure, a table, an equation or a section of the document | reference |
| **Bibliography** | the entries of a document, and their printed list | references (the usual title of the slide stays "References") |
| **Library** | the person's own `.bib` file, notations file or folder of pictures, for all their documents | master, global library |
| **Summary** | the person's notes on a paper, in the library | comment (the BibTeX field) |
| **Notation**, **Acronym** | a symbol with its meaning and units; a short form with its long form | macro, command |
| **Problem** | what a check found wrong in a document | remark; `Diagnostic` in the code, where a `Problem` is the mistake of one reader (LaTeX, notations, formulas) |
| **Outline** | the list of headings, and the element of a slide that shows the sections | plan |
| **Footnote** | a note at the bottom of a page | note; `Note` in the code, since a layout can print it as an endnote |
| **Speaker notes** | what the speaker reads and the room does not see | notes, except where the panel names them |
| **Alt text** | what a picture shows, for people who cannot see it | description |
| **Caption** | the text under a figure or above a table | legend |
| **Template** | a document that **New from template** copies | base layout |
| **Base layout** | the layout a document starts from, such as a journal's | template; `base` in the code and in a file |
| **Edition** | a copy of a document or a presentation for some readers | version, variant |
| **Variant** | the same document with other values | edition |
| **Extension** | a folder that adds macros and templates | plugin, pack |
| **Layout** | how a document looks; for slides, a kind of slide with its placeholders | master |
| **Theme** | the fonts, the colors and the background the layouts of a presentation share | look |
| **Placeholder** | a place of a layout that a slide fills | place, box |
| **Style** | the fill, the outline and the other formatting of an element | look; `Appearance` in the code is how an element stands at an instant of a talk |
| **Size and position** | where an element is on its slide | place and size |
| **Lock aspect ratio** | keep width and height in proportion | keep proportions |
| **Rotate**, **Flip**, **Distribute** | what PowerPoint calls so | turn, mirror, spread |
| **Build** | what changes on a slide at a click | animation, step; `Step` in the code and `steps` in a file, where a build is the making of a program |
| **With previous**, **After previous** | when a build starts without a click of its own | |
| **Easing** | how the speed of a build changes | pace |
| **Poster frame** | the picture shown before a video plays | still picture |
| **Handout**, **Talk** | the two editions every presentation has: what is read, and what is presented | a kind of PDF |
| **Show in** | the tags of a block or a slide: the editions that show one of them have it; for a slide, Talk, Handout and Draft are ready made | visibility; `only` in a file and in the code |
| **Presenter view** | the window of the speaker, with the notes and the time | |
| **Version** | a state of the document saved to compare with or to restore | |
| **Restore** | put a version back | go back |
| **Accept**, **Reject** | what is done to a tracked or a proposed change | refuse, take |
| **Sharing** | sending versions to co-authors and receiving theirs | working with others |
| **Match case** | find only the same capitals | capitals count |
| **Undock**, **Dock** | show a panel in its own window, and back in the main one | open in its own window |
| **Cursor** | where typing goes | caret, its name in the code, where a cursor is the mouse's |
| **Settings folder** | where decker keeps settings, logs and macros | config folder |
| **Page**, **Click** | what a PDF counts, what a talk counts | step, frame |

American spelling throughout: color, center, gray, license, behavior. The language of a document is another
matter: its dictionary is the one set for it.
