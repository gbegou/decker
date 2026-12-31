# The words of the interface

How labels, commands, hints and messages are written in the four apps. The
words live in `kit/apps/ui/src/words/`; this page is the rule for writing them,
and `glossary.md` holds the one word chosen for each thing.

The aim: the interface reads like the tools a scientist already uses (a word
processor, a slide editor), not like a sentence about the program. A label is
read in a glance, hundreds of times; it must be short and conventional.

## 1. Labels of fields: a noun phrase, modifier first, no article

Write the thing, with what qualifies it in front. No "the", "a", "its"; no
"X of the Y".

| Not | But |
|---|---|
| Color of the text | Text color |
| Width of the line, in points | Line width (pt) |
| Name of the section | Section name |
| Radius of the corners, % of the shorter side | Corner radius (%) |
| Width of its column, in percent of the table | Column width (%) |
| Language of the text | Language |
| Size of the text, in points | Text size (pt) |
| A color of its own | Custom color |

- The panel already says what is selected: do not repeat it ("Language", not
  "Text language", in the panel of a text).
- One bare noun is enough only when it can mean one thing where it stands. "Color" beside a
  check box, "Gutter", "Size" or "Loop" leave the reader asking what: "Custom color",
  "Column spacing", "Text size", "Loop video". A check box that replaces what the theme
  gives says "Custom".
- Units go in brackets after the label, abbreviated: `(pt)`, `(%)`, `(s)`,
  `(mm)`. What the percent is of goes in a hint only when it is not obvious.

## 2. Headings of panels and groups: one or two nouns

| Not | But |
|---|---|
| Elements of the slide | Elements |
| Builds of the slide | Builds |
| Places of its slides | Placeholders |
| Layouts and themes | Layouts and themes |

The window gives the context. Add a qualifier only to tell two groups apart
that are on screen together ("Slide builds", "Element builds").

## 3. Commands: verb + noun, no article

In menus, buttons, the palette and tooltips.

| Not | But |
|---|---|
| Search the works | Search (as a field's placeholder: "Search…") |
| Add a work to the bibliography. | Add entry |
| Remove the row | Delete row |
| Open the link | Open link |
| Edit the note | Edit note |
| Show the whole picture | Show whole picture |
| Add a hexagon to the slide. | Hexagon (under Insert ▸ Shape) |

- The verb is the conventional one: New, Open, Save, Save As, Export, Import,
  Insert, Delete (things), Remove (from a list, the thing lives on), Add,
  Edit, Rename, Duplicate, Cut, Copy, Paste, Undo, Redo, Find, Replace, Show,
  Hide, Apply, Reset, Close.
- In a menu whose title is the verb, the item is the noun alone: Insert ▸
  Table, not Insert ▸ Insert table.
- A command that opens a dialog before acting ends with "…".
- No full stop. Sentence case: "Save as PDF", not "Save As PDF" or "save as
  pdf". Names keep their capitals (PDF, LaTeX, Typst, decker Talk).

## 4. No pronoun for something not named in the same label

"its", "it", "this one", "one", "their" send the reader looking for what is
meant.

| Not | But |
|---|---|
| Hide its logo, footer and other elements | Hide theme elements |
| Its name, as the layout defines it | Placeholder name |
| A click selects one | (nothing: see rule 5) |
| Keep the document's | Keep document settings |

## 5. Hints: only when the label cannot be clear alone, and then a full sentence to the person

A hint under a field or a list says what to do or what will happen, in the
imperative or with "you", with a full stop. If the control is conventional
(a list where a click selects), no hint.

| Not | But |
|---|---|
| From front to back. A click selects one. | Front to back. (the order is not obvious; clicking is) |
| What the picture shows, for those who cannot see it | Describe the picture for people who cannot see it. |
| What to say with this slide | Speaker notes (as the placeholder of the notes field) |
| A click after the last, to make something move then | Add click |
| The symbol, as it prints | Symbol |

## 6. Use the term of the trade

The word a physicist finds in Word, PowerPoint, Keynote, LaTeX or a reference
manager, when there is one: Speaker notes, Alt text, Placeholder, Slide
master or Layout, Footnote, Caption, Cross-reference, Citation, Bibliography,
Track changes, Comments, Handout, Presenter view. A word of our own only
where the thing is our own (Edition, Notations), and then one word for
it everywhere (`glossary.md`).

Three words that must not be mixed:

- **Entry**: one item of the bibliography ("Add entry"), as in BibTeX. Not
  "work", not "reference".
- **Citation**: the mark in the text that points to an entry ("Insert
  citation").
- **Cross-reference**: a pointer to a figure, table, equation or section of
  the same document ("Insert cross-reference"). Never "reference" alone.

Two more pairs, never shortened to the word they share:

- **Citation key** ("Copy citation key") and **Answer key**. Never "key" alone, except for one of the keyboard.
- **Tag**, which decides what an edition has, and **Keyword**, which only helps to find an entry or a notation.

## 7. Tooltips

The command's name as in the menu, then its shortcut: "Bold (Ctrl+B)". No
sentence. A longer explanation only for a control with no conventional
meaning ("Draft", "Edit points", "Freeze"), as a second line. An item of a menu already shows its
name and its shortcut: its tooltip is that second line, or nothing.

## 8. Messages

- **Status**, when something is done: what happened, shortest form, no "the":
  "Saved", "Exported to paper.pdf", "3 slides added".
- **Errors**: what could not be done, why if known, what to do next, as
  sentences to the person: "Could not save paper.dkw: the file is open in
  another program. Close it there, then save again." Never only "Error" or a
  code. What the system says of a file ("os error 2") is never shown: in Rust, `decker_disk::refused`,
  `not_saved`, `not_opened` or `why` turn it into such a sentence, and keep the system's words in the log.
- **Questions**: the question, then buttons that are verbs for what they do
  ("Save", "Don't save", "Cancel"), never "Yes" / "No" / "OK" alone.
- **Empty states**: what goes here and how to add the first one: "No
  notations yet. Add one, or import from a LaTeX preamble."
- Numbers agree: "1 citation", "2 citations".

## 9. Length and form

- A field label: at most three words before the unit. A command, or a choice in a list: at
  most four. A heading: at most two. Longer means a hint is trying to live in a label.
  "and" and "or", what is in brackets and what a hole brings are not counted.
- No abbreviation except units and names everyone uses (PDF, DOI).
- One spelling throughout: American English (Color, Center, Behavior,
  License), the convention of the tools people come from. This is the
  interface only: a document is spell-checked in the language set for it.
- Shown text never ends with a colon; the layout separates label and field.
- A sentence is one text with `{holes}`, never two texts joined by the program: another
  language may need another order. A number and its noun are written
  `{count} {count|slide|slides}`.

## 10. What each text is, and the check

Each text in `kit/apps/ui/src/words/` says what it is, by the function that makes it:
`label("Left (pt)")`, `command("Delete slide")`. The kinds are in `kinds.ts`:

| Kind | What | Rules |
|---|---|---|
| `heading` | the name of a panel, a group, a menu, a dialog | 2, 4, 9 |
| `label` | what stands beside a field or a tick box | 1, 4, 9 |
| `option` | a choice in a list | 1, 4, 9 |
| `command` | a menu item, a button | 3, 4, 8, 9 |
| `help` | what a command does, in one sentence that starts with a verb, for the list of commands of the manual | 5 |
| `explain` | the same for a command whose name does not tell enough: also the second line of its tooltip | 5, 7 |
| `hint` | a sentence under a field or a list | 5 |
| `example` | the gray text of an empty field | 5 |
| `status`, `error`, `question`, `empty` | messages | 8 |
| `name` | a name or a word printed as it is ("decker Write", "et al.") | |

An English text you change keeps its translations, marked for the translator; you have nothing to do
([Translating the interface](translating.md)).

`npm run words:check` (in `kit/apps`; part of `kit/check.sh`) fails on: an article in a
heading, a label, an option or a command; "its", "it", "one", "their", "this" there; a full
stop after them or after a status of one sentence; too many words; a capital that sentence
case does not want; "Yes", "No" or "OK" on a button; a colon at the end, "..." for "…" and
British spelling anywhere; "work" for an entry; "reference" alone in a short text; a hint,
an error, a question or a help that is not a sentence.

The check also reads what is outside the table (`kit/apps/words/outside.mjs`). It fails on a
text written in the code of the interface, which belongs in the table, and on British spelling
or another word for an entry, a problem or a poster frame in the messages of the Rust and
Python code. Those messages follow rule 8 like the others; a reader must judge the rest.

A text may be exempted by name, with a reason, in `words/exceptions.ts`; an exemption that
is not needed fails too. What a program cannot judge (is this the word of the trade? is
the hint needed?) is for a reader: `npm run words:check -- --read` lists the hints and the
messages.

## 11. The manual's prose

Asked by the owner on 27 December 2026: the manual is written for people and has to read
as if a person wrote it. These rules cover `docs/manual/src` and any other text a user
reads at length. Rules 1 to 10 still cover what the manual quotes from the interface.

**No "the X of the Y" chains.** English has shorter ways to say it, and a page full of
"of the" reads as machine-made. Use them:

| Not | But |
|---|---|
| the properties of the selection | the selection's properties |
| the versions of the document | the document's versions, or its versions |
| the file of the picture | the picture file |
| the window of the speaker | the speaker window |
| the list of the credits | the credits list |
| the words of a comment | a comment's text |
| open the menu of the system | open the system menu |
| the settings of git | git's settings |

"Of" stays where English wants it: quantities and parts ("two of the slides", "the top of
the page", "the end of the line"), and names that are said that way ("table of contents").
One "of" in a sentence is rarely a problem; two in a row nearly always is.

**Write the way you would explain it to a colleague at their desk.**

- Say "you". Use contractions where they come naturally ("it doesn't", "you can't").
- Start with what the reader wants to do, then say how. "To cite a paper, press F4", not
  "The citation command is reached with F4".
- Use the plain word: "use" not "make use of", "so" not "in order that", "can" not "is able
  to", "about" not "regarding", "when" not "at the moment when".
- Use the interface's own names, in bold, exactly as they appear: **Keep in folder**.
- Prefer a verb to a noun built from one: "decker checks the file", not "a check of the
  file is made".
- One idea per sentence, most sentences short, but not all the same length.
- An example beats a description. Show the file, the command, the result.
- No filler openings ("It is worth noting that", "Note that", "In this section we"), no
  summaries that repeat the section, no "simply" or "just" for things that may not be simple.
- No sentence that only makes sense if you know how decker is built.

**The same holds for messages a person reads in the program** (rule 8), for command-line
help and for Python docstrings.

A check can find the pattern but not judge the sentence: `node kit/check-docs.mjs` counts
"the X of the Y" chains in the manual and fails when a page adds one that is not on its
short list of accepted phrases. Whether a page sounds like a person is for a reader.
