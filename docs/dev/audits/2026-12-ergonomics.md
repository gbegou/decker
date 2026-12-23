# Audit of the ergonomics, December 2026

Two things were done: the problems listed by the [audit of the documentation](2026-12-docs.md#problems-of-the-programs)
were corrected (what was done is said there, after each), and the tasks of a physicist were done in the running apps,
on the keyboard first, then with the mouse. This page is about the second.

The apps ran as in the browser tests: `decker serve` on Linux and Chromium. Nothing here was tried in the Tauri
windows, on Windows or on macOS.

## The tasks, and their steps

A step is a key or a shortcut, a stretch of text typed without a pause, a click, or a file chosen. A command run from
the palette is three steps (open it, type its name, Enter).

Counted by the scripts that did the tasks. "Not reached" means that no key led there; a dash, that it was not counted
before the changes.

| Task, on the keyboard | Before | After |
|---|---|---|
| New document, ready to type | 2 | 2 |
| Its title | not reached | 4, and Escape to come back |
| A section, its title, and the paragraph after | 5 | 3 |
| A formula in a line, and typing on | – | 3 |
| Cite a paper whose BibTeX is on the clipboard | – | 1 |
| A numbered equation after a paragraph | – | 4 |
| Refer to an equation or a figure without a label | nothing was offered | 2 |
| Figure from a file, with its caption | 6 | 6 |
| Footnote, and back in the sentence | 5 | 3 |
| Table from the cells of a spreadsheet | retyped: 3, then 5 for the three words of its first row | 1 |
| First appendix, its title | 5, and a box to tick | 4 |
| Export to PDF | 2, and nothing said | 2, and says where |
| Export to LaTeX | 4 | 4 |
| From the words to find to those that replace them | 5 | 1 |
| Comment on a word | 4 | 4 |
| Save a version with its note | not reached | 5 |
| *Stage.* New presentation | 2 | 2 |
| *Stage.* Its title and subtitle | not reached | 3 |
| *Stage.* A slide with a title and two bullets | not reached | 6 |
| *Stage.* A picture | 6 | 4 |
| *Stage.* Make it appear at a click | not reached | 1 |
| *Stage.* A new section, named | not reached | 4 |
| *Stage.* A plan slide | 3 | 3 |
| *Stage.* The notes of the slide, and back | not reached | 3 |
| *Stage.* Two slides of another talk | – | 8 |

Done as well, with nothing to correct: tracked changes, spelling and F7, accepting all the changes, slides from another
talk, the handout, a new macro, showing the talk in decker Talk.

**Not walked through**: a talk of twelve whole slides (five were made), the rehearsal and the window of the audience (the
browser tests of Talk cover them), a paper spelled in two languages, a macro run to its end by hand.

## Problems found

**High**: something typed is lost, or a task cannot be done on the keyboard. **Medium**: gets in the way. All were
corrected unless the line says otherwise.

| | Problem | Now |
|---|---|---|
| High | **@** offered nothing for a figure, an equation or a section without a label, which is every new one | They are offered with a label made from their words (`fig:the-wave-tank`); choosing one gives the label and the reference in one step of undo |
| High | `@airy` with no such work: silence, and the letters stay in the text | The list says that nothing has this name, and what to do |
| High | With a figure or an equation selected, the words typed were lost | They start a paragraph after it |
| High | Two commands had the same shortcut (Ctrl+Shift+K) in Stage; one never ran | Citation is Ctrl+Shift+R in both apps; `npm run manual:keys` fails on such a pair |
| High | Panels could not be reached from the keyboard | **F6** and **Shift+F6** go round the panels, **F4** goes to the properties, a panel opened by a command has the keyboard, **Escape** gives it back |
| High | *Stage.* After "New presentation" nothing had the keyboard, and no key led from the title to the body | Typing writes the title; **Tab** goes to the next place of the slide |
| High | The menus could not be used from the keyboard | **F10**, the arrows, Home, End, Escape |
| High | *Stage.* After "New section", what was typed was added to the words "New section", and the section kept that name | The title is selected, and the section takes the name of its title as it is typed |
| High | LaTeX typed in the field of a formula gave a red paragraph | It is read as Typst math; a LaTeX formula pasted in the text becomes a formula |
| Medium | After a formula, Enter left it selected: the next words replaced it | Enter goes back to the text, after the formula |
| Medium | No quick way to cite a paper just found | BibTeX pasted in a sentence is added to the bibliography and cited |
| Medium | *Write.* The arrows could not reach the caption of a table while it was empty: what one typed went in the last cell | ↓ from the last row goes to it |
| Medium | *Write.* Pictures and `.bib` files could not be dropped on a page; cells from a spreadsheet came as text | A figure, the works, a table |
| Medium | *Write.* Exporting to PDF said nothing, and left out the letters typed just before | It waits for them, and says where the file is |
| Medium | Messages stayed until closed with the mouse | They go with the next key; Escape closes a remark |
| Medium | The styles of characters were not the same in Write and in Stage | One list of commands (`ui/src/commands/format.ts`), same keys |
| Medium | Starting the appendices was a box to tick in the panel of a heading; every one ticked started them again | **Insert, Appendix**; only the first counts |
| Medium | Headings and lists were only in the list of the toolbar, without keys for lists | In the Format menu, with keys |
| Medium | Find: five Tabs from the words to what replaces them | One; Enter there replaces and goes on |
| Medium | Find does not look in the title, the abstract and the keywords, and "Replace all" gave to believe that no such word was left | The bar says that they have the words too, and opens the panel where they are changed. Finding there is **left** |
| Medium | The boxes (your name, a new macro, a macro that came with the document) did not take the keyboard, or lost it when they closed | One behaviour for all (`parts/dialog.ts`): Tab stays inside, Escape closes, the keyboard goes back |
| High | *Stage.* No key went to another slide while the slide had the keyboard | **Page Down**, **Page Up**, and the arrows when nothing is selected |
| Medium | *Stage.* Builds were only at the foot of the panel, under some twenty fields; no menu and no search led to them. Making something appear took two undos | **Arrange, Appear at the next click** (Ctrl+Shift+A), one undo |
| Medium | A panel that opens by loading its fields did not have the keyboard: a title typed at once was lost | Its first field takes the keyboard when it comes, its words selected |
| Medium | Letters typed very soon after the shortcut of a comment could come in the wrong order (one run in five of its test) | They are put in the comment before the next key |
| Medium | A new plan slide is blank until a section is named | It says how to start a section |

## Long documents

A hundred pages, more than 70,000 words, the release build of `decker serve`, on the
machine of the audit (four processors). From a key to its page:

| Document | Typst | decker | To the page |
|---|---|---|---|
| 100 pages, 3 formulas and one reference a page | 0.28 s | 0.13 s | 0.4 s |
| 100 pages, 35 references and 35 formulas a page | – | – | about 4 s (while other programs ran) |

The words appear late. **High, and left**: most of the time is Typst laying out again; the 60 ms a key of
[how it was built](../history.md) were measured on 19 pages. Two ways to look at: typeset the page being typed before the whole document, as slides
are; and find why thousands of numbered references cost so much. The first page of the first document came after 13 s.

## Words

One idea has one word in the three apps. Changed: "Keys" is **Keyboard shortcuts**; "Note" (in the text) is
**Footnote**, as notes are what the speaker says; "Code" is **Code listing**; "Centred" is **Centre**; the present
command that stays in the window says so. The commands of tables and the visibility of a slide had their words twice, and
now have them once.

## Left

- ~~**Find and replace in Stage**, and in the title block of a document.~~ Done (`0014ea8b`): in the slides and the speaker notes, and
  "Replace in title block" in Write.
- ~~**Versions in Stage**: only documents have them.~~ Done: saved, listed and restored (`0014ea8b`), and compared, as the list
  of the slides that changed with their pages before and after (`decker-session/src/slides/compare.rs`). Sharing is still
  for documents only.
- **A DOI or an arXiv number** pasted as a citation: decker does not use the network, so it cannot know the work. The
  manual says to copy the BibTeX.
- **A button to open the folder** of a file just exported.
- **Screen readers**: roles and names were set where the markup was touched, but no screen reader was tried. The pages
  are pictures; what they say is only in the source view.
