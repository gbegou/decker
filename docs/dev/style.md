# Rules of the code

These are section 2 of the design, as a checklist. The first group is enforced by the
compiler and the linter (`kit/Cargo.toml`, `[workspace.lints]`); the second by review.

## Enforced

- **Every item has a doc comment**: crates and modules (`//!` at the top of the file),
  types, functions, fields, constants, private ones included.
- **No `unsafe`.** One function lifts the rule, on macOS only, and says why: `kit/crates/decker-mac/src/lib.rs`.
- **Functions of at most 60 lines.**
- **No `.unwrap()` outside tests**: an error is returned to the caller, with a typed error.
- **Links in doc comments resolve**, and the examples in them compile and run.
- **One format**: `cargo fmt`.

## By review

- **Comments say why, not what.** The code says what it does; the comment gives the reason,
  the case it guards against, the choice that was not taken.
- **A Rust concept is named and explained the first time a file uses it**: a trait, a
  closure, `?`, a lifetime, `Box<dyn …>`, `impl Trait`, pattern matching on a slice.
  The [glossary](glossary.md) holds the longer explanations; a comment may point to it.
- **Plain Rust in public interfaces**: no macros of our own, no generic code where a
  concrete type does the job, no lifetime parameters in what a crate exports.
- **Files of about 600 lines at most.** A longer file is two modules.
- **Errors are enums made with `thiserror`**, one per crate; messages say what happened and,
  where it helps, what to do. Problems with the user's document are not errors but
  `Diagnostic`s (data with a severity, a code, a place and a hint).
- **Names are whole words** (`description`, not `desc`), the same word for the same thing
  everywhere; the [glossary](glossary.md) fixes decker's vocabulary.
- **A public function has an example** in its doc comment when its use is not obvious, and
  sections `# Errors` and `# Panics` when it can do either.
- **Tests are named as sentences** saying what holds (`a_part_cannot_come_twice`), and
  cases that are data go to the corpus, one per file.
- **Dependencies go one way** (see [architecture](architecture.md)). A crate that needs
  something from a crate above it is a sign the thing lives in the wrong place.
- **A recipe stays short.** If adding an option takes more places than
  [its recipe](recipes.md) lists, fix the design, not the recipe.

## A model to copy

`kit/crates/decker-corpus` is small and complete: crate documentation with the format and
an example, a typed error, documented private items, tests named as sentences.
