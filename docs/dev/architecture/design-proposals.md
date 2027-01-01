# Proposing changes of the design

An assistant can propose changes of slides: they wait in the panel **Changes and comments**, each with a picture, and
the person accepts or rejects them ([Comments and proposed changes on slides](programs.md#comments-and-proposed-changes-on-slides)).
It could change a layout or a theme, but not propose to. So the changes that touch the most slides at once were those that could
not be looked at first, and with **Track changes** on, or `decker mcp --propose`, they were refused.

This page says how they are proposed. It is built.

## What the person sees

A card in the same panel, with the same two buttons:

- a headline: **Change theme "Ocean"**, or **Change layout "Section"**;
- what was asked for, in the assistant's words, and who and when, as for a slide;
- the fields that would change, old value and new: **Accent color** ■ → ■, **title: Text size** 34 → 40;
- the picture of a slide that would look different: the one shown if it uses the design, else the first of those that do.
  The panel tries six at most. A theme is used through its layouts too. When no slide uses it, there is no picture.

The **title block of a talk** has the same card, **Change title block**: its fields and those of the settings (title, authors, date,
size of the slides…), with the first of the first six slides that would look different, if one does.

In **Write**, a change of the layout of the document has it too, **Change layout**: Base layout, margins, fonts, columns. The picture is a
page: of the first three or so, typeset by themselves, the first that would look different. The panel opens by itself, since nothing on the
pages says that something waits. A proposal that no longer applies says so, and can only be rejected.

Accepting makes the change as if the person had made it in the panel of the layout: the boxes that stand where the layout puts them
[follow](themes.md#what-a-theme-is), and one undo takes it all back.

## What is kept

A proposal of a slide keeps the slide as it was and as it would be. For a design it keeps **the fields that differ**, each with its old value
and its new one, by the names they have in the file:

```toml
[[proposals]]
id = 4
label = "A calmer accent"
author = "Helper"
change = "design"
design = "Ocean"

[[proposals.fields]]
path = ["style", "accent"]
before = "#0b6e99"
to = "#7a1f2b"
```

- **Why fields and not two states of the layout.** A theme is one object with many independent parts. The person who changes the font while a
  proposal about the accent waits must lose neither. With fields, a change of another field does not matter; a change of the same
  field makes the proposal say that it no longer applies, as for an element of a slide. The list on the card is the same data.
- **Why the names of the file.** The assistant sees and gives these names (`change_design`), they are readable in the file, and an
  absent value is an absent field, which TOML can write.
- A placeholder is found by its name: `["placeholders", "title", "size"]`. When placeholders are added, taken out or put in another
  order, the whole list is one field.

### The title block of a talk

`change = "head"`, with the same `[[proposals.fields]]`: `["title"]`, `["authors", "Ana Reyes", "email"]`. The authors are found by their
name, as the placeholders are; when they are not the same ones, the whole list is one field.

A text that is not proposed is not read again from the file when the change is made: it stays the very one it is.

### The layout of a document

The header of `document.md` has them, and the `[layout]` stays the one agreed on:

```toml
[[proposals]]
id = 1
label = "Two columns, as the journal asks"
author = "Helper"

[[proposals.changes]]
path = ["page", "columns"]
to = 2
```

- **What is compared is what the file has**: the base layout, and the options that differ from it. So a proposed base layout is one
  field, `base`, not the forty that come with it, and an option the person changed since stays over the new base layout.
- **The card shows the values the pages have**, not those of the file: **Columns: 1 → 2**, where the file only says that the
  first is not written.
- An option proposed again is taken out of the earlier proposal. Different options are separate proposals, each decided by itself.
- With **Track changes** on, or `propose`, an assistant's change of the layout waits. So the pages keep their look while its words show as
  tracked changes.
- When a co-author's copy is merged, the proposals of both are kept, without those one of you already accepted.

## Slides changed along with the design

One request may change a theme and the text of a slide. The assistant works on a draft in which the boxes have already followed the theme.
These moves are not proposals: they come with the design when it is accepted. So the slides of the draft are compared with
the slides as they are *after the design alone*, and only what differs is proposed for them. The design comes first in the list.

Each can be decided without the other. This asks for one refinement of how a slide is merged: the place of an
element and its content are told apart. A box moved by the theme and rewritten by the proposal takes both; so does a box the
*person* moved while its text waits for a decision. Two changes of the content of one element are still a conflict.

## Limits

- **What a layout draws** (a logo, a bar) is not proposed, since an assistant cannot change it at all.
- **Adding, removing and renaming layouts** is not proposed, for the same reason.
- **A renamed layout or theme orphans its proposal**, which says that its layout is gone. Layouts and themes have no identity but their
  name: slides name their layout by it, and so does a layout its theme. Undoing the renaming brings the proposal back. An identity
  of their own would have to be in the file, and in every file that shares layouts, for this case alone.
- **The bibliography and Track changes** of a talk are not proposed: they are not looks, and `edit_references` has its own rules.
- **An acronym in a proposed title** (`@cfd`) is read as a reference when the title is accepted, since the list of acronyms is in the
  notations, beside the file. Titles seldom have one.
- **The title block of a document** has a card for each line a reader sees (title, abstract, authors, date, keywords), when an
  assistant or a script changes it with Track changes on. It waits as a `[[differences]]` of the header with `proposed = true`: the
  old line and the new one, not marks in the words, because every export would have to know marks in a title. What the person types
  in the panel is made at once.
- **What the person changes in the layout** with Track changes on is made at once, as before: they see it as they do it.
- **Layouts of another presentation** (`bring`) are still refused with `--propose`: they replace too much for a card to say.

## Where it is

| | |
|---|---|
| `decker-doc/src/proposed_field.rs` | `ProposedField`: the fields that differ between two states, and laying them over a third |
| `decker-doc/src/layout_proposal.rs` | `LayoutProposal`: the layout of a document |
| `decker-session/src/open/stretch.rs` | the page of a document with a layout proposed |
| `decker-slides/src/design_changes.rs` | the fields of a design and of a title block |
| `decker-slides/src/review.rs` | `Proposed::Design`, `Proposed::Head`, what applies, what the slides still need |
| `decker-slides/src/edit/design.rs` | `design_operations`: a change of the design with the boxes that follow |
| `decker-slides/src/format/review.rs` | `[[proposals.fields]]` |
| `apps/ui/src/parts/ProposedFields.svelte` | the list of fields, in both panels |
| `apps/ui/src/slides/designProposal.ts` | what the card of a design and of a title block says, and the slide it shows |
| `apps/ui/src/document/proposedFields.ts` | what that of a layout of a document says |
