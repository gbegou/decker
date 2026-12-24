# Audit of the wording, December 2026

Every word a person reads in decker, against [the rules](../wording.md): the menus, the panels, the messages, the
command line, the tools for assistants, the Python package, the installer and the manual. The question behind it:
**does a scientist who knows Word, PowerPoint, Overleaf or JabRef understand each label at the first glance?**

[Every text, before and after](2026-12-wording-labels.md) is on a page of its own. The words chosen are in
[the glossary](../glossary.md#words-of-the-interface).

## Counts

What `npm run words:check -- --count` found in the words table:

| Rule | Before | After |
|---|---|---|
| article in a short text ("the", "a") | 176 | 0 |
| pronoun in a short text ("its", "one") | 69 | 0 |
| too long | 141 | 2 |
| British spelling | 34 | 0 |
| "work" for an entry | 33 | 0 |
| full stop after a short text | 22 | 0 |
| a message that is not a sentence | 15 | 0 |
| "reference" alone | 4 | 0 |
| colon at the end | 3 | 0 |
| "OK", "Yes" on a button | 3 | 0 |

The two texts still too long are exceptions with a reason (`words/exceptions.ts`): "Figures and tables by section",
"Proposed changes to {key}". The first counts were taken when the check was written, after a few texts had already
been mended: the true ones were a little higher.

A count says that no text breaks a rule a program can check. Whether each is the right word is a judgment: the
pages below say how it was made.

## What was there

- **Sentences about the program.** "What the picture shows, for those who cannot see it", "Take the look of the
  other". They were written by whoever had just built the thing, and described it from the inside.
- **Words of our own for things that have a name.** Mirror for Flip, Plan for Outline, Pace for Easing, Remarks for
  Problems.
- **One thing with several names.** An item of the bibliography was a work, an entry and a reference, sometimes in one
  panel.
- **Sentences put together by the program**, from two texts or from a text and a plural: no other language could follow.
- **Tooltips that repeated the label** and did not say the shortcut.
- **Errors without a next step**: "this needs one element to be selected".

## Terms

Where the tools disagree, the one nearest to the task was followed: Word for text, PowerPoint for slides, BibTeX and
JabRef for the bibliography. What the other tools say is from memory of their English versions, not checked in each.

| Before | After | Why |
|---|---|---|
| work, reference | entry | BibTeX and JabRef say entry; Zotero says item. "Reference" also means a cross-reference |
| reference (to a figure) | cross-reference | Word |
| remarks | problems | the word of code editors; Overleaf says errors and warnings |
| plan | outline | Word, PowerPoint |
| references (the panel, the element) | bibliography | the title written on the slide stays "References", as talks have it |
| what the picture shows | alt text | Word, PowerPoint |
| turn, mirror, spread | rotate, flip, distribute | PowerPoint, Keynote |
| place and size | size and position | PowerPoint |
| keep proportions | lock aspect ratio | PowerPoint |
| places | placeholders | PowerPoint |
| still picture | poster frame | PowerPoint, Keynote |
| slides from another presentation | reuse slides | PowerPoint |
| keep their look | keep source formatting | PowerPoint |
| look | style, formatting, layout | by what is meant |
| pace | easing | the word of animation tools; PowerPoint has only "smooth start" and "smooth end" |
| start with the one before | with previous, after previous | PowerPoint |
| working with others | sharing | |
| go back to a version | restore | Word, Google Docs |
| capitals count | match case | Word |
| opened lately | recent | |
| open in its own window | undock | the word of programs with panels |
| refuse a change | reject | Word |
| caret | cursor | |
| no proofing | no spell check | Word says "do not check spelling or grammar" |
| yes this time, yes until it ends, no | allow once, allow until disconnected, deny | the words of system permissions |

## Rules that changed

- A choice in a list may have four words, like a command.
- "and", "or", brackets and what a hole brings are not counted in the length.
- A status of one sentence has no full stop ("No changes since the last version").
- A tooltip has the name and the shortcut, and a second line only where the name does not tell enough.
- A sentence is one text with holes, never two texts joined.
- A bare noun is enough only when it can mean one thing where it stands.

## Seen on screen

Every panel, menu and dialog of `apps/looks` was looked at in a window of 1280 by 720, decker Library now included.
What it changed:

| Place | Before | After |
|---|---|---|
| Figure, alt text | a sentence, cut by the field | Describe the picture |
| Table menu | Table | Insert table |
| Title of the dialog | New macro… | New macro |
| Notations | 4 entries | 4 notations |
| Table on a slide | Delete last row (on two lines) | Delete last |
| Layout panel, a title | Theme default | Theme elements |
| Check box of a formula | Color | Custom color |
| Check box of a slide | Background | Custom background |
| Video | Start, Loop | Video start, Loop video |
| Builds of a text | Appearance | Reveal |
| A build | Click, Fill | Click number, Fill color |
| Document panel | Paper, Gutter, Size, Chapters | Paper size, Column spacing, Text size, Chapter headings |
| Authors | Name, Email | Author name, Author email |
| Pen of decker Talk | Color, Width | Ink color, Stroke width |

## What was not sure, and is decided

- **"References"** stays the title of a new bibliography slide: papers title that section so. It is now in the
  language of the presentation ("Références", "Literatur"), and so is "Outline".
- **"Problems"** stays, though the list also holds warnings.
- The notations are counted with what the list holds: "4 notations and acronyms".
- The Document panel has a group **Headings** (font, sizes, spacing), a group **Numbering** that holds only numbers,
  and a group **Captions and tables**.
- **"No such file or directory (os error 2)"** is never shown. `decker-disk` says which file, why in plain words and
  what to do; the words of the system go to the log, which Copy diagnostics shows.
- The answers to assistants keep plain sentences ("There is no such place"), in the terms of the interface.
- "The presentation has no element ElementId(7)" is for an error of the program, not of the person.
- What git says when sharing fails ("failed to resolve address") goes to the log too: the person reads what could not
  be done, why (no network, wrong address, no permission, changes sent meanwhile) and what to do.

## The words in the code

The code follows the interface: types, messages between programs, the files, the Python package and the tools for
assistants. Each rename is one commit made by one script of `kit/tools/renames`, whose README lists them.

| Before | After | Where it shows outside the code |
|---|---|---|
| work | entry | `doc.entries()` in Python, `add_entries`, `remove_entry` for assistants |
| colour | color | fields of the messages, `color=` in Python |
| look | style, formatting, appearance | `insert_from(formatting=…)`, `keep_formatting`, `layouts_from` |
| turn, mirror, spread | rotate, flip, distribute | `move_to(rotation=…)`, the command `Flip` |
| master | library | |
| remark | problem | the parts of the test corpus |
| plan | outline | `type = "outline"` in a presentation |
| config folder | settings folder | the variable `DECKER_SETTINGS_FOLDER` |
| place (of a layout) | placeholder | |

No old name is still read: nobody had used decker. The samples and the kept files of December 2026 were converted.

Five words of the code differ on purpose, as the [glossary](../glossary.md) says: `Diagnostic` (a problem), `Note`
(a footnote), `caret` (the cursor), `Step` (a build) and `base` (a template). In each case the word of the interface
means something else in the code, or the other word says more. "Look" stays as a verb and for the pictures of the
programs in `apps/looks`.

## What holds it

- `npm run words:check`, part of `kit/check.sh`: the rules on the table, a text of the interface written outside the
  table, the spelling and three terms in the Rust and Python messages.
- Each text says what it is (`label`, `command`, `hint`…), which decides the rules it follows.
- Plurals and holes are in the texts: another language is another table.

The check does not see a text put together from single words, nor judge a Rust message beyond its spelling and terms.
