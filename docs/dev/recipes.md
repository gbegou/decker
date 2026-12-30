# Recipes

How to add one more of something that already exists. Each recipe lists **every** place to
touch; if you find another, the design is at fault and should be fixed.

Before you commit, `node kit/check.mjs` runs every check. It names the step you forgot.

**Start with [a new command](#a-new-command-from-the-menu-to-the-file)**: it goes through every layer.

| I want to add… | |
|---|---|
| a command | [from the menu to the file](#a-new-command-from-the-menu-to-the-file); [an editing command](#add-an-editing-command), [for slides](#add-an-editing-command-for-slides); [a command of the interface](#add-a-command-of-the-interface-toolbar-shortcut) |
| something a document holds | [a kind of block](#add-a-kind-of-block-to-the-document), [a field of a block](#add-a-field-to-a-kind-of-block), [an inline element](#add-an-inline-element), [an operation](#add-an-operation), [a field of a notation](#add-a-field-to-a-notation-or-an-acronym) |
| something a slide holds | [a kind of element](#add-a-kind-of-slide-element) |
| a check | [of the document](#add-a-check-of-the-document-a-diagnostic) |
| a look | [a layout option](#add-a-layout-option), [its field in the panel](#add-an-option-of-the-layout-to-the-panel-of-the-document), [a base layout](#add-a-base-layout), [a printed word or a language](#add-a-word-a-layout-prints-or-a-language), [a journal](journals.md) |
| a window | [a panel](#add-a-panel-for-something-that-can-be-selected), [a word](#add-or-change-a-word-of-the-interface) |
| a message | [a request to the session](#add-a-request-to-the-session), [a changed type](#change-a-type-that-travels-to-a-window) |
| a format | [a LaTeX command that is read](#add-a-latex-command-or-environment-the-importer-understands), [an export](#add-an-export-format) |
| a Typst package | [a bundled package](#add-a-bundled-typst-package) |
| nothing, but use a newer Typst | [what to check again](#move-to-a-new-version-of-typst) |
| a test case | [the corpus](#add-a-test-case-to-the-corpus) |

## A new command, from the menu to the file

An example to do once, to know the way: **Edit, Duplicate paragraph** (Ctrl+D) in decker Write. It was done
exactly as written here on 22 December 2026, tested, and thrown away. It takes about an hour.

**1. The edit**, in `kit/crates/decker-doc/src/edit/structure.rs`, beside `remove_block`:

```rust
/// Adds a copy of a block after it, with the caret at the start of the copy. The copy has
/// no label: two blocks with one label could not be told apart by a reference.
///
/// When changes are tracked, the copy is marked as inserted.
///
/// # Errors
///
/// [`EditError::NoBlock`] if the block is not in the document.
pub fn duplicate_block(&mut self, block: BlockId) -> Result<Change, EditError> {
    let (index, found) = self.find(block)?;
    let (mut attrs, kind) = (found.attrs.clone(), found.kind.clone());
    attrs.label = None;
    attrs.revision = self.tracking().then(|| self.stamp.revision(Tracked::Inserted));
    let copy = self.document.new_block(attrs, kind);
    let caret = copy.kind.parts().into_iter().next().map(|part| Position { block: copy.id, part, offset: 0 });
    self.commit("Duplicate", vec![Operation::InsertBlock { index: index + 1, block: copy }], caret)
}
```

It changes nothing itself: it makes an operation, and `commit` applies it. That is why undo needs no code.

**2. Its test**, in `kit/crates/decker-doc/tests/edit.rs`, then `cargo test -p decker-doc --test edit`:

```rust
#[test]
fn a_block_is_duplicated_after_itself() {
    let (mut document, ids) = make(vec![(false, paragraph("a")), (false, paragraph("b"))]);
    let before = document.clone();
    let change = Editor::new(&mut document, ana()).duplicate_block(ids[0]).unwrap();
    assert_eq!(outline(&document), ["p a", "p a", "p b"]);
    document.apply_all(change.undo).unwrap();
    assert_eq!(document, before);
}
```

**3. The message** that asks for it, in `kit/crates/decker-doc/src/edit/command.rs`: a variant of `Command`, and its
arm in `Editor::run`:

```rust
/// [`Editor::duplicate_block`].
DuplicateBlock {
    /// The block.
    block: BlockId,
},
```

```rust
Command::DuplicateBlock { block } => self.duplicate_block(block),
```

The session and the host need nothing: they pass every `Command` on.

**4. Tell the windows and Python**, whose types are written from the Rust ones. In `kit/`:

```text
cargo run -p decker-host --example wire
python3 python/tools/wire.py
cargo build -p decker
```

**5. The words**, in `kit/apps/ui/src/words/editing.ts`:

```ts
"duplicateBlock": command("Duplicate paragraph"),
"duplicateBlock.help": help("Add a copy of the paragraph after it."),
```

**6. The command of the window**, in `kit/apps/write/src/commands.ts`, before and inside `registry.add(`:

```ts
/** The block the caret is in; `null` without a caret. */
const blockOfCaret = () => {
  const selection = document.shown?.selection;
  return selection?.type === "Text" ? selection.value.focus.block : null;
};
```

```ts
{
  id: "duplicateBlock",
  shortcut: "Mod+D",
  enabled: () => blockOfCaret() !== null,
  run: () => {
    const block = blockOfCaret();
    if (block !== null) document.run({ type: "DuplicateBlock", value: { block } });
  },
},
```

**7. Its place in the menu**: `"duplicateBlock"` among the `items` of `menu.edit`, in
`kit/apps/write/src/menus.ts`.

**8. Look at it**: [run decker Write in a browser](building.md#running-decker-write-while-working-on-it).

**9. A test of the whole way**, in `kit/apps/write/e2e/write.test.mjs`:

```js
test("a paragraph is duplicated from the keyboard", async () => {
  const { page, file } = await rig.open(TEXT);
  await atEndOfMethod(page);
  await page.keyboard.press("Control+d");
  const names = () => page.locator("nav button").allInnerTexts();
  await until(async () => (await names()).filter((name) => name === "Method").length === 2, "the copy in the outline");
  await save(page);
  assert.match(await readFile(file, "utf8"), /## Method\n[\s\S]*## Method\n/);
  await page.close();
});
```

Build the page and run it: in `kit/apps`, `npm run build -w write`, then in `write/`,
`node --test --test-name-pattern="duplicated" e2e/write.test.mjs`.

**10. The manual's page of keys**, which is written from the commands: `npm run manual:keys` in `kit/apps`.

**11.** `node kit/check.mjs`, and commit.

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
   `edit/structure.rs`, handled in `reshape`, and in `kit/apps/ui/src/document/shapes.ts`.
6. How it is printed: a function in `kit/crates/decker-typeset/template/decker.typ`
   (say `my-block(..)`), and in `kit/crates/decker-typeset/src/write/blocks.rs` the arm
   that writes the call to it. Add the kind to `tests/samples/everything.md`: the sample
   tests then typeset it and click on every place of it.

7. How it is exported, in `kit/crates/decker-convert/src/`: `latex/blocks.rs`, `docx/blocks.rs`,
   `pandoc/`, `html/write.rs` (the clipboard); and how it is read, in `from_latex/`, `from_docx/`,
   `from_typst/`, `from_pandoc/`, when those formats have such a thing. The compiler points at the exporters.
8. In the window: its panel ([Add a panel](#add-a-panel-for-something-that-can-be-selected)) and its command in the
   Insert menu (`kit/apps/write/src/insertCommands.ts`).
9. The types of the window and of Python ([a changed type](#change-a-type-that-travels-to-a-window)).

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
3. `kit/crates/decker-doc/src/edit/command.rs`: a variant of `Command` holding the
   method's arguments, and its arm in `Editor::run` (or `run_more`). That is what a
   window sends; the session needs nothing more to run, undo and redo the command.
4. `kit/crates/decker-doc/tests/edit.rs`: a test of what it does, and a variant of the
   test's own `Command` (with its arm in `run`) so that the property test undoes and
   redoes it among random commands.
5. If a key does it: its rule in `kit/crates/decker-session/src/open/input/keys.rs`,
   with a test in `tests/input/`.

6. The types of the window and of Python ([a changed type](#change-a-type-that-travels-to-a-window)).

How it reaches a menu and a shortcut: [a new command](#a-new-command-from-the-menu-to-the-file), from step 5.

## Add an editing command for slides

The same as for a document (above), in `kit/crates/decker-slides/src/edit/`, with one
difference: a command of slides acts on the **selection** it is given
(`Editor::run(command, &selection)`): the slides chosen, the elements chosen, or a caret
or stretch in a text. Its variant of `Command` holds only what the selection cannot say
(the text typed, the rank of a row, the name of a layout).

1. A method of `Editor` in the file that fits (`elements.rs`, `insert.rs`,
   `clipboard.rs`, `typing.rs`, `paragraphs.rs`, `tables.rs`, `builds.rs`, `sorter.rs`,
   `design.rs`), taking `selection: &Selection` first: work out the operations and end
   with `self.commit(transaction("Name in the Edit menu", operations), selection_after)`.
   Give the selection after when the command moves it (the new slide, the elements
   pasted, the caret after the text); else `selection.clone()`. What the command took
   away is taken out of it by `commit`.
2. A variant of `EditError` (in `edit/mod.rs`) if it can fail in a new way;
   `EditError::Unfit("what it needs")` when the selection is not what it acts on.
3. `edit/command.rs`: a variant of `Command` and its arm in `Editor::run` (or
   `run_text`, `run_slides`).
4. `kit/crates/decker-slides/tests/commands.rs`: a test with `run(&presentation, command,
   &selection)`, which checks the undo and the redo by itself; and the command in a
   function of `tests/commands_property.rs` so that the property test runs it among
   random commands on random presentations.

## Add a check of the document (a diagnostic)

A check reads the document and reports what a careful reader would point out.

1. `kit/crates/decker-session/src/check.rs`: a function
   `fn my_check(checked: &Checked<'_>, found: &mut Vec<Diagnostic>)` that pushes a
   `Diagnostic::error`, `::warning` or `::note` with a code of its own
   (`"thing.what-is-wrong"`), the place, a sentence, and a hint when there is something
   the person can do. The helper `atoms` gives every formula, citation and reference
   with its place.
2. The same file: add the function to `CHECKS` (and its count).
3. A test at the bottom of the file, with `codes("the document as text", &[files])`.

Nothing else: the session sends the diagnostics with the pages, and `decker check`
prints them.

## Add a request to the session

What an app can ask of an open document.

- **A question** (it changes nothing) needs no code in the session:
  `session.ask(|open| …)` runs a function on the open document and gives its answer.
- **Something that changes the document** is an editing command (above).
- **Anything else** (a new thing to do with the files, say):
  1. a method of `OpenDocument` in the file of its subject in `kit/crates/decker-session/src/open/`, with a test
     in `tests/open.rs`: the logic is there, without threads;
  2. a variant of `Request` in `src/requests.rs` and its arm in `Worker::handle` (`src/worker.rs`), which
     calls the method and sets `self.stale = true` if the pages must be shown again;
  3. a variant of `Event` (`src/requests.rs`) if the app must hear of something new.

To let a window use it: a variant of `Call` in
`kit/crates/decker-host/src/messages/call.rs` (and of `Reply`, in `reply.rs`, if it answers with something
new), its arm in `Host::call_here` (`src/host.rs`) or, for a question, in `Host::ask` (`src/questions.rs`), then
[write the types again](#change-a-type-that-travels-to-a-window).

For a presentation it is the same in `kit/crates/decker-session/src/slides/`: a method
of `OpenPresentation` (`edit.rs`) with a test in `tests/slides.rs`, a variant of
`SlideRequest` and its arm in `worker.rs`; on the host's side, a `Slides…` call
answered in `decker-host/src/slides.rs`.

## Change a type that travels to a window

Any type under `kit/apps/ui/src/wire/` (a block, a layout option, a diagnostic…): change
the Rust type, then in `kit/`:

```text
cargo run -p decker-host --example wire     the types of the windows, and the schema for Python
python3 python/tools/wire.py                the types of Python
cargo build -p decker                   the program the Python tests talk to
```

Commit the files they write. Without the second, the tests of Python fail with `VersionMismatch`. A new type that a window must see derives `Serialize`, `Deserialize` and `TS`
like its neighbours; an enumeration with fields also takes
`#[serde(tag = "type", content = "value")]`.

## Add a command of the interface (toolbar, shortcut)

A command is something the person asks for by a button or a shortcut: "Bold", "Save".

1. Its words, in the file of its app or panel in `kit/apps/ui/src/words/`: its name under an
   id, what it does under the same id with `.help`:
   `"smallCaps": command("Small capitals")`, `"smallCaps.help": help("Set the selected text in small capitals.")`.
   See "Add or change a word of the interface" below.
2. The command itself, in the app: for decker Write, an entry of `registry.add(…)` in
   `kit/apps/write/src/commands.ts`, with its `id`, what `run` does, a `shortcut` if it
   has one (`"Mod+Shift+K"`; Mod is Control, or Command on a Mac), and `enabled` or
   `active` if it can be greyed or "on". If it opens a box or a field, add `opens: true`: what is typed right
   after the shortcut then goes there ([why](architecture/apps.md)). `commands/opens.test.ts` fails until a command
   that acts on its window says it, or is in its list with the reason why not.
3. Its place in a menu: its id in `kit/apps/write/src/menus.ts`. If it
   also has a button, its id in the `items` of a `Toolbar` in `Editor.svelte`.
4. A step in `kit/apps/write/e2e/write.test.mjs` that uses it.
5. `npm run manual:keys` in `kit/apps`: the manual's page of keys is written from the commands. It
   fails when two commands of an app have the same keys.

Write's commands are in several files by subject (`insertCommands.ts`, `languageCommands.ts`…); put yours with its
like. The character formats are the same in Write and Stage: `kit/apps/ui/src/commands/format.ts`.

A new **panel** goes in an element with `data-pane="its name"`: F6 then reaches it, and Escape in it gives the
keyboard back to the text (`commands/panes.ts`). If it is opened to work in it, its command calls
`window.entered("its name")`. A new **box** over the window takes `use:dialog={close}` (`parts/dialog.ts`), which
does the same for its keys.

The compiler refuses an id that has no words. What `run` does is usually one line:
`document.input(…)` for what acts on the selection, `document.run(…)` for an editing
command (see "Add an editing command").

### Add a command to Stage

The same steps, in decker Stage's files:

1. Its words in `kit/apps/ui/src/words/stage.ts`, with `.help`.
2. An entry of `registry.add(…)` in `kit/apps/stage/src/commands.ts`. What `run` does is
   usually `presentation.run({ type: "…" })`, a `SlideCommand` on the selection (see "Add
   an editing command for slides" for a new one in the session); `presentation.select(…)`
   changes the selection. A command that needs the window (a dialog, a panel) is a
   function of `Window` in the same file, written in `Editor.svelte`.
3. Its id in `kit/apps/stage/src/menus.ts`, and in a `Toolbar` of `Editor.svelte` if it has a
   button.
4. A step in `kit/apps/stage/e2e/stage.test.mjs` that uses it and reads the file.

## Add a panel for something that can be selected

The panel on the right (`kit/apps/ui/src/parts/Inspector.svelte`) shows the fields of
what is selected.

- For an **atom of a line** (a formula, a citation): `document.shown.atom` holds it. Add
  a branch `{:else if atom?.type === "…"}` with its fields; a change is
  `document.input({ type: "SetAtom", value: … })` with the atom's new content.
- For a **block selected as a whole** (an equation, a figure, a table): `block`
  holds it. Add a branch on `block.kind.type`; a change goes through `changeBlock`,
  which gets a copy of the block to modify.

The words of its labels go in the words table, and a step that uses it in
`kit/apps/write/e2e/write.test.mjs`.

## Add or change a word of the interface

Only in `kit/apps/ui/src/words/`, in the file of its app or panel. Each text says what it is, by the function
that makes it (`kinds.ts`: `label`, `heading`, `command`, `option`, `help`, `hint`, `example`, `status`, `error`,
`question`, `empty`, `name`):

```ts
"inspect.x": label("Left (pt)"),
"status.pages": status("{count} {count|page|pages}"),
```

A component reads it with `say("its.name")`; `{holes}` are filled from the second argument:
`say("status.pages", { count: 3 })`. A sentence is one text with holes, never two texts joined in a component:
another language may need another order.

How to write it is in [The words of the interface](wording.md). `npm run words:check`, in `kit/apps`, checks what a
program can; `npm run words:check -- --read` lists the hints and messages for you to read.

## Add a layout option

An option is a field of one of the groups of `Layout` (page, text, headings…).

1. `kit/crates/decker-layout/src/model.rs`: the field in its group, documented, with its
   default value. The default is what "A4 article" does; it must not change what existing
   documents look like.
2. `kit/crates/decker-layout/src/resolve.rs`: the field of `ResolvedLayout` (or of one
   of its parts) and the line of `resolve` that works it out. If the option is a choice
   "automatic unless set", the choice is made here, once.
3. `kit/crates/decker-typeset/src/write/setup.rs`: pass the resolved value to the
   template (function `layout`), and use it in `template/decker.typ`.
4. Tests: one in `resolve.rs` for the value worked out; the option set in a sample under
   `kit/crates/decker-typeset/tests/samples/` if it changes the page.

Nothing changes in `decker-doc`: the header of `document.md` saves whatever differs from
the base, and the round-trip test covers every field through `Layout`.

5. The exports read the same `ResolvedLayout`: `kit/crates/decker-convert/src/latex/mod.rs` and
   `docx/mod.rs`, when the option means something there.
6. Its field in the panel: [below](#add-an-option-of-the-layout-to-the-panel-of-the-document).

## Add a base layout

1. `kit/crates/decker-layout/layouts/my-journal.toml`: `base = "My Journal"`,
   `base_version = 1`, then only what differs from "A4 article". Write lengths as round
   values (`44mm`, `10pt`).
2. `kit/crates/decker-layout/src/bases.rs`: one line in `FILES` (and its count).
3. Run the tests: one checks that every base file is read and written back the same.

A base that is published is never changed: to improve one, add a file with the same
name and the next `base_version`. A journal's class, title block and bibliography style
are its record, not its base: see [Add a journal](journals.md).

## Add a word a layout prints, or a language

The words ("Figure", "Contents", "References") are in
`kit/crates/decker-layout/words/<language>.toml`.

- A word: a field of `Words` in `src/words.rs`, and a line in **every** language file (a
  test fails if one is missing). Pass it to the template in `write/setup.rs` (`words`).
- A language, for the printed words and all that follows from it:
  1. `words/xx.toml` (the first lines of `en.toml` explain the keys) and its line in `FILES` of `src/words.rs` (and its
     count). A test refuses an incomplete file.
  2. The words decker writes in the text itself ("page 3", "References", "Outline"): each `match` of
     `kit/crates/decker-science/src/words.rs`. Without its line, a language has the English ones and no test says so.
  3. The region a new document has, if it is not to be left out: `USUAL_REGIONS` in `decker-layout/src/locale.rs`.
  4. The names LaTeX and Word have for it: a row of `ROWS` in `kit/crates/decker-convert/src/languages.rs`. Most
     languages of Europe are there.
  5. The lists of the window: `COMMON` and `BARE` in `kit/apps/ui/src/document/languages.ts`, and the names in the words.
  6. Spelling needs nothing here: the dictionaries of the computer are used. To carry one in the program, a
     `BuiltIn` in `kit/crates/decker-spell/src/builtin.rs`, with its license in `docs/dev/third-party.md`.
  7. Two tests take Swedish as the language decker does not have (`locale.rs`, `words.rs`): if you add Swedish, give them
     another.

## Add a kind of slide element

A kind of element is a structure and a variant of `ElementKind`, as a kind of block is
for documents. The compiler then points at every `match` that must handle it.

1. `kit/crates/decker-slides/src/kinds.rs`: the structure, its fields documented, with
   a `Default`; `src/element.rs`: the variant of `ElementKind`, its word in
   `ElementKind::word`, and its texts in `text` and `text_mut` if it has any (a
   variant of `Part` only if none fits). `src/lib.rs`: the structure in the
   `pub use kinds::{…}` line.
2. `kit/crates/decker-slides/src/format/`: its `type` and its fields in
   `ElementRecord` (`records.rs`), written in `write.rs` (`element`) and read in
   `read.rs` (`element`); the `type` in the list at the top of `format/mod.rs`.
3. Tests of the file: the kind in `every_kind()` of `src/format/tests.rs`.
4. How it is printed: a function in `kit/crates/decker-typeset/template/slides.typ`
   that draws it in the box of its element, and its arm in `Writer::kind`
   (`src/slides/elements.rs`), calling a function of `src/slides/kinds.rs` that writes
   the call (its texts through `self.text(…)`, so that they are printed as in a
   document).
5. A test in `kit/crates/decker-typeset/src/slides/tests.rs` that typesets it
   (`source_of(ElementKind::…)`), and the kind in the sample
   `kit/crates/decker-typeset/tests/samples/talk/presentation.toml`.

Its place, its rotation, its builds, its frame for the canvas and the setting aside of
what Typst refuses come with every element: nothing to add for them.

## Add a field to a notation or an acronym

1. `kit/crates/decker-science/src/notations/model.rs`: the field, documented.
2. `notations/read.rs` and `notations/write.rs`: read from and written to
   `notations.toml` (a field left empty is not written).
3. If it is printed: `notations/typst.rs` (the module the document imports) and
   `notations/latex/`.
4. `notations/tests.rs`: an example read, written and read again.

## Add a LaTeX command or environment the importer understands

The importer is `kit/crates/decker-convert/src/from_latex/`; it walks the tree the
reader `decker-tex` gives. Start from a paper where the command shows as a problem
("The command \\foo is not supported").

1. **Its arguments.** The reader must know how many the command takes, or what follows
   it is read as text. Commands of LaTeX and of the common packages are in
   `decker-tex`; one that only the importer cares about goes in `SIGNATURES`
   (`from_latex/mod.rs`): `("foo", "om")` is one optional and one mandatory argument.
2. **What it means.**
   - In a line (a style, a symbol, a reference): `from_latex/inline.rs`, in `command`.
     A command with no meaning for a document (`\\vspace`, `\\noindent`) goes in `SILENT`:
     it is left out without being reported.
   - A block or an environment: `from_latex/blocks.rs` (lists, theorems, quotations),
     `floats.rs` (figures, tables, code).
   - In a formula: `math/from_latex/` (see its module documentation: most symbols are
     found in Typst's own table and need nothing).
   - A title-block command of a journal: not here, in the journal's record
     ([Add a journal](journals.md)).
3. **A test** in `from_latex/tests.rs` with a made-up source of a few lines. Never paste
   text from a real paper.
4. **Check on real papers**: `kit/tests/arxiv/run.sh` (see `kit/tests/arxiv/README.md`)
   must not do worse than before.

What cannot be converted is never dropped silently: call `report` with a code and the
place, and write something that typesets.

## Add an export format

An exporter is a module of `decker-convert` (`latex/`, `docx/`, `pandoc/` are the
models to read first).

1. `write(&printed, …) -> Written { text or bytes, diagnostics }`: the
   document in the format, nothing written to disk. It takes a `&Printed<Document>` (or a `&Printed<Presentation>`) and
   no other document, so what the edition hides cannot come out: read the top of
   `decker-doc/src/edition/printed.rs` first, it says why and how. Numbers and cross-references come
   from the shared walk (`decker_doc::numbers`; `docx/mod.rs` shows its use); lengths and names from the
   resolved layout (`decker_layout::resolve`). Formulas go through `math/`.
2. `export(&printed, from, to)`: calls `write`, writes the result at `to`
   and copies the companions (pictures, bibliography) with `files::write`, which
   refuses a path that leaves the folder. Drawings are folders, not pictures: turn
   them into pictures first with `drawings::as_pictures` (PDF or PNG, as the format
   takes), write those, and skip the drawings among the companions.
3. What the format cannot say is a `Diagnostic` (code `myformat.something`), never a
   silent loss.
4. Tests: one per kind of block, and one that opens the result with the real program
   when it is installed (pdflatex, pandoc, LibreOffice: see the existing tests).
5. Make it reachable: a variant of `ExportFormat` in `decker-host/src/messages.rs` and
   its arm in `exchange.rs` (`export`), or in `slides.rs` (`exported`) for a presentation, then
   [the types of the window](#change-a-type-that-travels-to-a-window); `--to` in
   `decker-cli/src/export.rs`; a command in Write
   ([Add a command of the interface](#add-a-command-of-the-interface-toolbar-shortcut)).
6. Add its line to [Where content leaves decker](architecture/ways-out.md), and the same to `decker-host/tests/ways_out.rs`
   and `decker/tests/ways_out.rs`, which look for hidden words in its file.

An importer is the mirror: `read` gives a document and diagnostics, `import` writes the
folder; add its ending to `SourceFormat` in `decker-convert/src/lib.rs` and both the
terminal and Write offer it.

## Add an option of the layout to the panel of the document

1. The option exists in `decker-layout` (`src/model.rs`); if not, add it there first,
   with its default, and use it in the template (`decker-typeset/template/decker.typ`).
2. Add one line to `LAYOUT` in `kit/apps/ui/src/document/fields.ts`: the path of the
   option (`text.justify`), the kind of field (`check`, `number`, `text`, `choice`) and
   the name of its words. `needs` names another option without which this one does nothing: the field shows only when
   that one is ticked, or is a length that is not 0.
3. Add the words to `kit/apps/ui/src/words/layout.ts`. A test fails if they are missing.
4. When people call it something else, add that word and the path to `DOCUMENT_FIELDS` in
   `kit/apps/ui/src/commands/otherWords.ts`: the palette then finds the field by it.

Nothing else: `parts/inspect/Fields.svelte` draws the field and sends the change.

## Add a bundled Typst package

The program serves `@preview/<name>:<version>` imports from files it carries; nothing is
fetched.

1. Copy the package as the registry publishes it, with its license files, to
   `kit/crates/decker-typeset/packages/preview/<name>/<version>/` (its `typst.toml`,
   `src/`, any `.wasm` it ships). Leave out its manual, gallery and tests: they only add
   weight to the program.
2. Do not edit it: the license of CeTZ and cetz-plot (LGPL-3.0-or-later) is satisfied by
   shipping them unmodified as separate files. Add the package, its version and its
   license to the table "Typst packages" of `docs/dev/third-party.md`.
3. `build.rs` lists the folder by itself; nothing to register. Rebuild.
4. A package that this one imports must be added too (CeTZ imports `oxifmt`); a missing
   one is reported as "not bundled" at the import inside the package.
5. Test it as `a_cetz_drawing_is_typeset_offline` does, in
   `kit/crates/decker-typeset/tests/definitions.rs`, and update the list in
   `packages::tests`.
6. Say in [from a document to its pages](architecture/typing.md#from-a-document-to-its-pages) what grew, and the
   size the program gained: the sources are about 1.2 MB in the binary.

## Move to a new version of Typst

Typst promises nothing about its Rust functions, and decker uses many. The version is in two files,
`kit/crates/decker-typeset/Cargo.toml` (all the `typst…` lines, and `comemo`, which must be the one Typst uses) and
`kit/crates/decker-convert/Cargo.toml` (`typst-syntax`); `cargo update` then takes it. The compiler shows most of what
changed.

What it cannot show is where decker relies on how Typst works. Those places say `Written for Typst` and the version, and
what to look at: search these words in `kit/crates`, and write the new version when you have checked one. Read Typst's
own list of changes for the templates (`template/decker.typ`, `template/slides.typ`). The bundled packages may need a newer
version too ([a bundled package](#add-a-bundled-typst-package)), and `third-party.md` names the versions.

The functions of Typst that `src/own_code.rs` lets through (`KNOWN`) must still do work in proportion to what they are
given: a new version may give one an argument that repeats. An hour of `cargo fuzz run code` looks for it.

Three files follow the inside of Typst closely and must be read beside its source:

1. `src/compile.rs`: the loop that lays a document out until its numbers hold. Compare with `compile_impl` in
   `typst/src/lib.rs`, line by line.
2. `src/parts/table.rs`: a long document typeset by chapters. Its first lines list the eight facts it rests on, with
   where to look in `typst-layout` and `typst-library`. Compare `table::of` with `introspect_pages`.
3. `src/parts/linked.rs`: the PDF of such a document. It goes through all that can hold the name of an element (tags,
   links, the structure for screen readers): look for a new kind of `FrameItem`, `Destination` or tag.

Then, from `kit/`:

```
cargo test -p decker-typeset
cargo test --release -p decker-typeset --test all after::
cargo test --release -p decker-typeset --test parts -- --include-ignored
cargo test --release -p decker-host --test budgets -- --nocapture
```

`after` compares pages made from those of a moment ago with pages made from nothing; `parts` compares pages made by
chapters with the whole, on a small thesis in seven layouts and on one of more than two hundred pages.

If the parts are wrong and cannot be mended at once, have `can_be_cut` (`parts/cut.rs`) answer `false`: every document is
then typeset as one source, right and slower.
