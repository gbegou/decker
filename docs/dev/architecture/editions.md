# Editions

One document or one presentation gives several files, each for its readers. This page says how that works, for both. The manual says it for
the person who writes ([Editions](../../manual/src/editions.md)), and [Where content leaves decker](ways-out.md) lists every file that has to follow it.

The model is in `decker-doc/src/edition/`, used as it is by `decker-slides`.

## The model

- A block (`BlockAttrs::only`) or a slide (`SlideAttrs::only`) has **tags**. No tag means everywhere.
- An **edition** shows some tags (`Edition::shows`). It has a thing when it shows **any** of its tags.
- A block inside another needs what **both** say. `Readers` is this question, "who reads this?", and the only place that answers it.
- A solution has the tag `solution` by being one (`Theorem::SOLUTION`), so it cannot be renamed.

Tags are on whole blocks and whole slides. Words in a paragraph have none, and neither has an element of a slide: a slide is made for one purpose, and
another purpose is another slide. Either would give every exporter, and every number, one more level to think of.

### Editions nobody wrote

| Edition | Shows | There when |
|---|---|---|
| one without a name | no tag | a document has a tag or an answer space, and no editions of its own |
| `questions` | no tag, and no answer spaces | the same, with an answer space |
| `booklet` | the answer spaces alone | there is an answer space, and no edition prints them alone |
| `talk`, `handout` | the tag of the same name | always, in a presentation |
| `all` | everything | there is a choice |

`Document::editions` and `Presentation::editions` list what a person can choose. A window offers the choice when that list has more than one
(`isChoice` in `ui/src/document/editions.svelte.ts`), which is always so for a presentation. `draft` is a tag that no edition shows.

**The usual edition** is the one a file has when nobody chooses. A document has the first on its list. A presentation has the talk for what
is presented (a page a click, the speaker notes, PowerPoint) and the handout for what is read: `usual_of_slides(Audience)` in
`built_in.rs`. The windows show it before they export, from `usualEdition` in `ui/src/slides/editions.ts`, and always send the id. Which slides a PDF
has and what a page of it is are two questions: `edition`, and `SlidesPages` (`decker-slides/src/sheets.rs`).

## From the document to a file

`Printed<Document>` and `Printed<Presentation>` are what an edition prints, with the rest gone: the blocks, and also the pictures, the comments,
the notations and the entries that only the hidden parts used. Every exporter takes a `Printed` and nothing else, so one that forgets the edition does not
compile. It is made once for each file (`OpenDocument::for_file`, `OpenPresentation::for_file`), from the edition, the values and the chapter.

A window works on the whole document. It asks for what to dim (`Call::LeftOut`), and for what a copy or a source of an export has
while an edition is viewed (`edition` in `CopyRich`, `SlidesCopy` and `SourceView`):

- A copy leaves out what is dimmed, unless all of the selection is. `NotCopied` says how many parts, and the window repeats it. Words copied from inside one
  paragraph carry no tags: they take those of the paragraph they are pasted in.
- Cutting takes everything: what is removed must be on the clipboard.
- The Typst and LaTeX sources are of the edition viewed. The source of decker is the file, and the only one that is edited: it has everything.

## The guard

Nothing a person or a program does may show a block to other readers without saying so. `edit/guard.rs` looks at the result of every change
and refuses one that would (`EditError::OtherEditions`), whatever the command is. What a person said of the block itself, its tags or that it is a solution, is let through. Joining two
paragraphs with different tags, or pasting a tagged block in a cell, is refused for this reason.

When the same block has other tags in two versions, the merge asks (`decker-doc/src/diff/merge/`). Two versions of a presentation are not merged slide by slide, so there is nothing to ask.

## Numbers

A reader of one copy talks to a reader of another. So **a number names the same thing in every edition**, and what has a tag is counted apart, with a letter: S1 for
the first solution, I1 for `internal` (`numbers.rs`, `edition/tags.rs`). The letter is that of the first tag, unless `[tags.internal]` has one. An answer booklet keeps the numbers of its paper.

There are two exceptions, both chosen by the author:

1. `apart = false` counts a tag with everything else (**Number with the rest**). The numbers after it change from one edition to the next.
2. An edition of a presentation that is not the talk or the handout numbers its own slides 1, 2, 3: its audience has no other copy in hand. The talk and
   the handout share their numbers, and a slide that is only in the handout is 12.1. With `slide_numbers = "each"`, they count apart too.

## To add something

- **An export**: take a `Printed`, and add a line to [the list](ways-out.md) and to its test.
- **A kind of content with files or names of its own**: teach `Printed` to drop what only the hidden parts use, and put a secret word of it in
  `decker-host/tests/ways_out/secrets.rs`.
- **A command that moves blocks**: nothing. The guard looks at the result.
