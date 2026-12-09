# Glossary

Two lists: the words of Rust that the code uses, explained for someone coming from another
language, and decker's own vocabulary. The code's comments point here instead of explaining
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

## decker

**Kit.** The whole: the libraries, the command line and the three apps. **decker Write**
edits documents, **decker Stage** edits slides, **decker Talk** presents.

**Document.** What Write edits: a folder with `document.md`. **Presentation.** What Stage
edits and Talk shows.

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

**Version.** A saved state of a document's folder, kept with git.

**Layout.** How a document looks: page, fonts, headings, numbering. **Resolved layout.**
The same after every option has been worked out into the values the outputs print.
**Journal.** The record of a journal's class (a file under
`decker-layout/journals/`): the base layout of its page, how its title block is written
and read, its bibliography style. See [Add a journal](journals.md).

**Notation.** A command of one's own for formulas, with a name, arguments and a body.

**Session.** An open file, alive on its thread. **Delta.** What changed in the view after
a request. **Diagnostic.** A remark about the document for its author (a broken reference,
a formula that does not compile), with a severity, a place and a hint.

**Version.** The folder of a document as it was when the person saved it as one: a git
commit. **Shared place.** Where co-authors send their versions and receive those of the
others: a repository on a git host, or a folder they all reach (git's *remote*).
**Base, ours, theirs.** In a merge: the version both copies started from, the copy open
here, the copy received.

**Project.** A document written directly in Typst (`.typ`), edited as source only.

**Corpus, case.** The tests kept as data files; one of them.
