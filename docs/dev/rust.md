# Rust for Python people

The Rust that decker's code uses, for someone fluent in Python, and where to see each idiom at work. It is
not a course: [the Rust book](https://doc.rust-lang.org/book/) is one, and its chapters 1 to 10 are enough to follow
this code. A word you do not know is in the [glossary](glossary.md#rust).

The surest way to learn from it: open the file named, read the function, change a line, and see what the compiler says.
In `kit/`, `cargo check -p decker-doc` compiles one crate without making a program; it is the command to repeat
while you write.

## What surprises first

| In Python | In Rust | So, in decker |
|---|---|---|
| Two names for one list: a change by one is seen by the other | A value has **one owner**. It is lent (`&`), or given away | [Ownership](#who-owns-the-document) |
| An exception goes up by itself | An error is a **returned value**; `?` sends it up | [Errors](#errors-result-and-) |
| `None` can be anywhere | Only where the type says `Option<…>` | `block.attrs.label` is an `Option<String>` |
| A class and its subclasses | An **enum** and `match`; no inheritance | [Enums](#one-of-several-enum-and-match) |
| Duck typing | A **trait**, promised in writing | [Traits](#traits) |
| `s[3]` | Not allowed on a text: it is bytes in UTF-8, and a letter takes one to four | `text.chars()`; a `decker_text::Text` counts characters itself |
| A function returns with `return` | The last expression, **without a semicolon**, is the result | `return` is for leaving early |
| A mistake of type shows when the line runs | It shows when compiling | Most tests here are about behavior, not types |

A type is written after the name: `level: u8` is a whole number from 0 to 255, `usize` one used to count or index,
`f64` is Python's `float`.

## Who owns the document

The one idea that has no equivalent in Python. A value belongs to one variable, and there are three ways to hand
it to a function:

| Written | Read as | Afterwards |
|---|---|---|
| `&document` | lent for **reading** | the caller still has it, unchanged |
| `&mut document` | lent for **changing** | the caller still has it, perhaps changed |
| `document` | **given away** | the caller may not use it any more |

While something is lent for changing, nobody else may look at it. The compiler checks it, so a page cannot be drawn
from a paragraph that another part of the program is changing.

All three are in the function that changes a document,
[`Document::apply`](../../kit/crates/decker-doc/src/operation.rs):

```rust
pub fn apply(&mut self, operation: Operation) -> Result<Operation, OperationError>
```

- `&mut self`: the document (`self`, as in Python) is lent for changing.
- `operation: Operation`: the operation is given away. A block to insert **moves** into the document; it is not
  copied.
- The result is another operation, the one that undoes this one. What was removed moves into it: that is
  how undo keeps a deleted figure without a copy of the document.

Inside, `std::mem::replace(&mut found.kind, kind)` puts a new value in and hands the old one back. You will see it
wherever something is changed that must be undone.

**A struct that borrows.** [`Editor`](../../kit/crates/decker-doc/src/edit/mod.rs) runs the editing commands on a document
that it does not own. It says so: `Editor<'a>` holds a `&'a mut Document`. `'a` is a *lifetime*. Read it as "for as long as
the document is lent"; an editor cannot outlive its document. You rarely have to write one: the compiler asks when it needs it.

**When the compiler refuses,** `.clone()` makes a copy and nearly always settles it. That is honest
code for a label or a short text. For a whole document, look for a way to lend it instead.

## Errors: `Result` and `?`

No exceptions. A function that can fail says so in its type: `Result<Pdf, String>` is either `Ok(pdf)` or
`Err(message)`, and the compiler complains when nobody looks.

`?` after such a value reads "or leave the function now, with this error". So

```rust
let text = std::fs::read_to_string(path)?;
```

is the Python line in a function that lets the exception pass, except that you see where it can happen.

Three helpers go with it, all in the first functions of
[`decker-cli/src/typeset.rs`](../../kit/crates/decker-cli/src/typeset.rs):

| Written | Does |
|---|---|
| `.map_err(\|error\| error.to_string())?` | changes the error into the kind this function returns, then `?` |
| `.ok_or("Could not typeset the document.")?` | turns "nothing" (`None`) into an error |
| `.unwrap_or_else(\|\| …)` | takes another value instead of failing |

**An error is an enum** in the libraries: one variant for each thing that can go wrong, each with its sentence.
[`CaseError`](../../kit/crates/decker-corpus/src/case.rs) is a small one, `OperationError` (in `operation.rs`) a typical one. The
`#[error("…")]` line is the sentence, written by the crate `thiserror`; `#[from]` lets `?` turn another error into this one. In the
command line and the host, where the only reader is a person, errors are plain sentences (`String`), written
as [the words of the interface](wording.md) says.

`unwrap()` ("stop the program if there is nothing") is refused by the linter outside tests. In a test it is right: a
test that stops has failed.

## One of several: `enum` and `match`

An enum is a value that is one of several kinds, each with its own data. It is what decker uses where Python would
have a base class: [`BlockKind`](../../kit/crates/decker-doc/src/block.rs) is a paragraph, *or* a heading, *or* a figure…

`match` takes one apart, and **must name every kind**. Add a kind of block and the compiler lists every place that has to
know about it. The [recipe](recipes.md#add-a-kind-of-block-to-the-document) is built on that: follow the errors.

The three to read:

- `BlockKind::text`, in `block.rs`, matches on two values at once: which kind of block, and which part of it.
- `Document::apply`, in `operation.rs`, does each operation and returns its opposite.
- `Worker::handle`, in [`decker-session/src/worker.rs`](../../kit/crates/decker-session/src/worker.rs), does each thing that can be
  asked of an open document.

`_ =>` means "anything else". It is used sparingly, since it silences that check. `if let Some(label) = …` is a `match` with one
kind of interest, and `let Some(block) = … else { return … };` leaves early when there is none.

## Traits

A trait is a list of functions that a type promises to have: an abstract base class, or a `Protocol`. Four uses
cover nearly all that is here.

| Use | Where to see it |
|---|---|
| **Asked of the compiler**, on the line above a type: `#[derive(Debug, Clone, PartialEq)]` gives printing for a test, `.clone()`, `==` | every type |
| **Of the standard library**, written by hand: `Display` for how a value prints, `From` for how it is made from another | `impl From<ConvertError> for Said`, in [`decker-cli/src/import.rs`](../../kit/crates/decker-cli/src/import.rs) |
| **decker's own**, so that a crate can use what it does not know: the host asks its `Neighbors`; who they are is decided in a crate above | `trait Neighbors`, in [`decker-host/src/manager/errands.rs`](../../kit/crates/decker-host/src/manager/errands.rs); `impl Neighbors for Apps`, in [`decker-mcp/src/link/neighbors.rs`](../../kit/crates/decker-mcp/src/link/neighbors.rs) |
| **Of a library**, for it to call us: Typst asks a `World` for its files and fonts | `impl World for DeckerWorld`, in [`decker-typeset/src/engine/world.rs`](../../kit/crates/decker-typeset/src/engine/world.rs) |

`impl Fn(&Case)` as a parameter is "any function that takes a case". `Box<dyn …>` and `Arc<dyn …>` are "some value with this
trait, whichever, behind a pointer".

A trait's functions can be called only where the trait is imported. That is why a `use std::io::Read;` may look unused and is
not.

## Files, modules and crates

- A **crate** is what Python calls a package: a folder with a `Cargo.toml` (its `pyproject.toml`) and `src/lib.rs` (its
  `__init__.py`).
- A **module** is a file. It exists only once a parent says `mod typing;`: a new file that nobody names is not compiled at all.
- Everything is private unless marked `pub`. `pub(crate)` is "for this crate only".
- `pub use command::Command;` in a `lib.rs` or a `mod.rs` shows a name at a shorter address, as an import in `__init__.py` does.
- `use crate::…` starts from the root of this crate, `super::` from the module above.
- The tests of a file are at its end, in `mod tests`, and see what is private in it.

Start a crate by the top of its `src/lib.rs`: it says what the crate is for and in which order to read the rest. Which crate may
use which is in [the table of crates](architecture.md#the-crates).

## serde: a value and its text

`serde` turns a Rust value into TOML or JSON and back. A type asks for it by `#[derive(Serialize, Deserialize)]`; the
`#[serde(…)]` lines say what the text looks like. To see both sides, open
[`decker-slides/src/format/records.rs`](../../kit/crates/decker-slides/src/format/records.rs) beside a `presentation.toml`:

| Line | Meaning |
|---|---|
| `#[serde(default)]` | what is absent from the file takes its default value |
| `#[serde(skip_serializing_if = "is_default")]` | what has its default value is not written |
| `#[serde(rename = "abstract")]` | the name in the file, when it is not a possible name in Rust |
| `#[serde(deny_unknown_fields)]` | a misspelled name is an error, not a silence; in the files of a person it is kept instead, and named in Problems (`decker-layout/src/unread.rs`, `decker-slides/src/format/unread.rs`) |

The same derive carries the messages between a window and the host. `TS` beside it writes the type in TypeScript, and
`JsonSchema` serves the Python package. So after a change to such a type, [write them again](recipes.md#change-a-type-that-travels-to-a-window).

## Threads and channels

Each open document lives on a thread of its own, its *session*. Rust makes this safe by ownership: the document is
**given** to the thread, so nobody else can touch it. Read the first half of
[`decker-session/src/worker.rs`](../../kit/crates/decker-session/src/worker.rs), whose comments tell the story:

- `channel()` gives the two ends of a queue, as `queue.Queue` with one end for each thread. The window sends
  [`Request`](../../kit/crates/decker-session/src/requests.rs)s and goes on.
- `move || worker.work(&received)` is a function without a name. `move` says that it takes `worker` with it for good.
- `Worker::work` is the life of the thread: a loop that takes the next request, or, when there is none, shows what
  changed.
- `Session::ask` sends a *question*: a function that the thread runs on the document, and whose answer comes back by a channel
  made for it.
- `impl Drop for Session` is what happens when nobody holds the session any more, as `__exit__` does for a `with`: the thread is
  asked to stop, and waited for.

Where something really is shared, two wrappers say so:

| Written | Is |
|---|---|
| `Arc<Engine>` | a value with several owners; the last one to go frees it. The fonts are loaded once for all sessions |
| `Mutex<HashMap<…>>` | a value that one thread at a time may use, once it has done `.lock()` |

Both are in [`Host`](../../kit/crates/decker-host/src/host.rs). Python's global lock does not exist here: two sessions do
typeset at the same time.

## What the compiler says, and what to do

Read the first error only, fix it, compile again: the others often follow from it. `rustc --explain E0382` tells more
about one.

| It says | It means | Usually |
|---|---|---|
| E0382, `borrow of moved value` | you gave the value away, then used it | lend it (`&value`), or give a `.clone()` |
| E0502, `cannot borrow … as mutable because it is also borrowed as immutable` | you change something while still holding a piece of it | take out what you need first (an id, a length), then change |
| E0308, `mismatched types` | often a `&str` where a `String` is expected | `.to_string()`; the other way, `&text` |
| E0004, `non-exhaustive patterns` | a `match` forgets a kind | add it; this is the help you want |
| E0277, `the trait bound … is not satisfied` | a type lacks a promise, for example `Serialize` | add it to the `#[derive(…)]` of the type named |
| `missing documentation` | the linter: every item here has a comment | say what it is for ([rules](style.md)) |

`dbg!(&value)` prints a value with its line, for the time of a search; the check refuses it in what you commit.

## Next

Read a small crate whole: [`decker-corpus`](../../kit/crates/decker-corpus/src/lib.rs), and first its files `case.rs` and `run.rs`.
It reads the test cases kept as files, and shows ownership, errors with `?`, a function given as a parameter, modules and tests in
a few hundred lines. Then follow [a key to the page](architecture/typing.md).
