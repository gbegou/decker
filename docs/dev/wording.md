# The words of the interface

How labels, commands, hints and messages are written in the three apps. The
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
where the thing is our own (Visibility, Notations), and then one word for
it everywhere (`glossary.md`).

Three words that must not be mixed:

- **Entry**: one item of the bibliography ("Add entry"), as in BibTeX. Not
  "work", not "reference".
- **Citation**: the mark in the text that points to an entry ("Insert
  citation").
- **Cross-reference**: a pointer to a figure, table, equation or section of
  the same document ("Insert cross-reference"). Never "reference" alone.

## 7. Tooltips

The command's name as in the menu, then its shortcut: "Bold (Ctrl+B)". No
sentence. A longer explanation only for a control with no conventional
meaning, as a second line.

## 8. Messages

- **Status**, when something is done: what happened, shortest form, no "the":
  "Saved", "Exported to paper.pdf", "3 slides added".
- **Errors**: what could not be done, why if known, what to do next, as
  sentences to the person: "Could not save paper.dkw: the file is open in
  another program. Close it there, then save again." Never only "Error" or a
  code.
- **Questions**: the question, then buttons that are verbs for what they do
  ("Save", "Don't save", "Cancel"), never "Yes" / "No" / "OK" alone.
- **Empty states**: what goes here and how to add the first one: "No
  notations yet. Add one, or import from a LaTeX preamble."
- Numbers agree: "1 citation", "2 citations".

## 9. Length and form

- A field label: at most three words before the unit. A command: at most
  four. A heading: at most two. Longer means a hint is trying to live in a
  label.
- No abbreviation except units and names everyone uses (PDF, DOI).
- One spelling throughout: American English (Color, Center, Behavior,
  License), the convention of the tools people come from. This is the
  interface only: a document is spell-checked in the language set for it.
- Shown text never ends with a colon; the layout separates label and field.

## 10. The check

`npm run words:check` (in `kit/apps`) reads every entry of
`ui/src/words/*.ts` and fails on: " of the ", " of its ", " of a " in a label
or heading; a command starting with a verb followed by "the", "a", "an",
"its", "this"; a label or command ending with a full stop; a label over the
length limits; "its", "it", "one", "their" in a label; "Yes"/"No"/"OK" alone
on a button. Hints and messages are exempt from the article rules and are
listed for a human read instead. An entry may be exempted by name with a
reason in `words/exceptions.ts`.
