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

## Slides changed along with the design

One request may change a theme and the text of a slide. The assistant works on a draft in which the boxes have already followed the theme.
These moves are not proposals: they come with the design when it is accepted. So the slides of the draft are compared with
the slides as they are *after the design alone*, and only what differs is proposed for them. The design comes first in the list.

Each can be decided without the other. This asks for one refinement of how a slide is merged: the place of an
element and its content are told apart. A box moved by the theme and rewritten by the proposal takes both; so does a box the
*person* moved while its text waits for a decision. Two changes of the content of one element are still a conflict.

## Limits

- **What a layout draws** (a logo, a bar) is not proposed, since an assistant cannot change it at all.
- **Adding, removing and renaming layouts** is not proposed, for the same reason. A person who renames the layout makes the
  proposal say that its layout is gone.
- **The title block and the settings of the slides** are still changed, not proposed.
- **Layouts of another presentation** (`bring`) are still refused with `--propose`: they replace too much for a card to say.
- In Write, the layout of the document is still changed, not proposed.

## Where it is

| | |
|---|---|
| `decker-slides/src/design_changes.rs` | the fields that differ, and laying them over a design |
| `decker-slides/src/review.rs` | `Proposed::Design`, what applies, what the slides still need |
| `decker-slides/src/edit/design.rs` | `design_operations`: a change of the design with the boxes that follow |
| `decker-slides/src/format/review.rs` | `[[proposals.fields]]` |
| `apps/ui/src/slides/designProposal.ts` | what the card says, and the slide it shows |
