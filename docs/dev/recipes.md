# Recipes

How to add one more of something that already exists. Each recipe lists **every** place to
touch; if you find another, the design is at fault and should be fixed.

Recipes are written with the stage that builds what they describe; those still to come are
listed so that the frame is known.

## Add a test case to the corpus

1. Pick the folder under `kit/tests/corpus/` (its `README.md` lists them).
2. Add a file `what-it-shows.case`: a description, then the parts the folder expects.
3. Run `cargo test` in `kit/`.

## Add a kind of block to the document

A kind of block is a structure and a variant of `BlockKind`. The compiler then points at
every `match` that must handle it.

1. `kit/crates/decker-doc/src/block.rs`: write the structure with its fields documented
   and a `Default`; add the variant to `BlockKind`. If the block has texts, add them to
   `text`, `text_mut` and `parts` (and a variant to `Part` only if no existing part fits).
   If other blocks can continue it, add it to `holds_blocks`.
2. `kit/crates/decker-doc/src/lib.rs`: add the structure to the `pub use block::{…}` line.
3. `kit/crates/decker-doc/src/format/`: write how it is saved, its `write` and its `read`
   side by side, in a file of its own or beside the kind it resembles. Call them from
   `write_block` and `read_block` in `format/blocks.rs`, and add a line to the table at
   the top of `format/mod.rs`.
4. Tests: an example in `format/tests.rs` (the exact text of the file), and the kind in
   the generator `kind()` of `tests/format_round_trip.rs`, which then checks it with
   thousands of random documents.
5. If a paragraph can be turned into it from the Style menu: a variant of `Shape` in
   `edit/structure.rs`, handled in `reshape`.

How the kind is typeset and exported is added with stages 3 and 7; this recipe will then
list those places.

## Add a field to a kind of block

1. The structure in `block.rs` (or `figure.rs`, `table.rs`), and its `Default` if it is
   written by hand.
2. The kind's file under `format/`: write the field as an attribute and read it back;
   add it to the documentation at the top of that file.
3. The generator of that kind in `tests/format_round_trip.rs`.

The compiler lists the places that build the structure field by field.

## Add an inline element

An inline element is what a text holds besides characters: a formula, a note, a citation.

1. `kit/crates/decker-text/src/inline.rs`: the structure, and the variant of `InlineKind`.
2. `kit/crates/decker-text/src/markdown/`: how it is written (`atoms.rs`, called from
   `write.rs`) and how it is read (`read.rs`, or `brackets.rs` when it is written with
   brackets); a line in the table at the top of `markdown/mod.rs`.
3. Tests: an example in `markdown/tests.rs`, and the element in the generator of
   `tests/markdown_round_trip.rs`.

Nothing in `decker-doc` changes: positions, operations, comparison and the file format
treat every element that is not characters the same way.

## Add an operation

An operation is one of the few exact changes everything else is built from. Most of the
time what is wanted is a command (next recipe), made of the operations that exist. A new
operation is for a new *part* of the document that can change.

1. `kit/crates/decker-doc/src/operation.rs`: the variant of `Operation`, documented; its
   arm in `Document::apply`, which makes the change and returns the operation that undoes
   it; a variant of `OperationError` if it can fail in a new way.
2. `kit/crates/decker-doc/tests/operations.rs`: a test of what it does and of its
   inverse, and the operation in the generator of the property test that undoes random
   sequences.

## Add an editing command

A command is what a key or a menu asks for: it looks at the document, builds operations
and applies them as one step of undo.

1. A method of `Editor` in the file of `kit/crates/decker-doc/src/edit/` that fits
   (`typing.rs`, `structure.rs`, `tables.rs`, `review.rs`): work out the operations and
   end with `self.commit("Name in the Edit menu", operations, caret)`. Say in its
   documentation what it does when changes are tracked.
2. A variant of `EditError` (in `edit/mod.rs`) if it can fail in a new way.
3. `kit/crates/decker-doc/tests/edit.rs`: a test of what it does, and a variant of
   `Command` (with its arm in `run`) so that the property test undoes and redoes it among
   random commands.

How the command reaches a menu and a shortcut is added with stage 5.

## To come

| Recipe | Written in stage |
|---|---|
| Add a notation field, a bibliography field | 2, with `decker-science` |
| Add a layout option | 3 |
| Add a journal | 3, completed in 7 |
| Add a diagnostic (a check of the document) | 4 |
| Add a command (menu, shortcut, help, completion) | 5 |
| Add a LaTeX command or environment the importer understands | 7 |
| Add an export format | 7 |
| Add a kind of slide element | 8 |
