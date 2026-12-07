# Building and testing

Everything here is run in the folder `kit/`.

## What you need

- **Rust**, installed with [rustup](https://rustup.rs). `cargo` is Rust's build tool: it
  downloads dependencies, compiles, runs tests and builds the documentation.

## Everyday commands

| Command | What it does |
|---|---|
| `cargo build` | Compiles everything |
| `cargo run -p decker-cli` | Compiles and runs the command line (`-p` picks one crate) |
| `cargo test` | Runs every test |
| `cargo test -p decker-corpus` | Runs the tests of one crate |
| `cargo test fraction` | Runs the tests whose name contains `fraction` |
| `cargo fmt --all` | Formats the code; never format by hand |
| `cargo clippy --workspace --all-targets` | Runs the linter |
| `cargo doc --workspace --no-deps --open` | Builds the reference and opens it |
| `./check.sh` | Everything CI checks; run it before each commit |

## The three kinds of test

1. **Unit tests** sit at the bottom of the file they test, in a `mod tests` block marked
   `#[cfg(test)]` (compiled only for tests). A test is a function marked `#[test]`; it
   fails when it panics, which is what `assert_eq!(left, right)` does when the two differ.
2. **Examples in doc comments** (a code block inside `///` comments) are compiled and run
   by `cargo test` too, so the documentation cannot go stale.
3. **Corpus cases** are data, one case per file under `tests/corpus/`. See below.

## The corpus

A case is a small text file: a description, then named parts.

```text
A fraction is written with a slash.

=== latex
\frac{a}{b}
=== typst
a/b
```

To add a case, add a file to the right folder; no Rust is needed. The folders and the parts
each expects are listed in [`kit/tests/corpus/README.md`](../../kit/tests/corpus/README.md).
The format is documented in the `decker-corpus` crate.

A case the code does not pass yet carries a part `=== pending` saying why. It is counted,
not failed; when it starts passing, the test asks for the mark to be removed.

## Reading a failing test

`cargo test` prints, for each failing test, its name and the message of the panic. For
`assert_eq!` that is the two values, `left` (what the code gave) and `right` (what was
expected). A corpus test lists every failing case by its file name, with its description.
To see what a test prints while it passes, run `cargo test name -- --nocapture`.

## When the linter refuses code

The Kit's lints are stricter than Rust's defaults, on purpose (see [the rules](style.md)).
The usual messages:

| Message | What to do |
|---|---|
| `missing documentation for …` | Add a `///` comment above the item |
| `this function has too many lines` | Split it; name the parts for what they do |
| `used unwrap() on a Result/Option` | Return the error with `?`, or handle the empty case |
