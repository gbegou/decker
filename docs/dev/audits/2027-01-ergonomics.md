# Second audit of ergonomics, January 2027

The [first one](2026-12-ergonomics.md) counted the steps of thirty tasks in Write. This one looked at the four apps together: can
each everyday action be done without the mouse, does the same action have the same name and keys everywhere, does decker say what it is
doing, and does everything fit on a small screen with large text.

The apps were driven as a person does, with the trial tool (`kit/apps/trial`), and every scene of the looks walk
(`kit/apps/looks/walk.mjs --views half --measure --way`) was pictured at 640 × 360: a screen of 1280 × 720 enlarged to 200 %. That
view is new in the walk. The scenes of Write were pictured at 1280 × 720 and at 960 × 540 too. The smoke
tests of the four apps ran in the real windows (Tauri, under Xvfb) after the changes. Not done: Windows and macOS, and screen readers.

## Ten tasks

A box of the system that asks for a file counts as one step: its name and Enter.

| Task | Steps before | Steps now |
|---|---|---|
| A report from a template, then its PDF | 3 and a name to type, then Ctrl+Shift+E, Enter, Enter | 3, then Ctrl+P or Ctrl+Shift+E, Enter, Enter |
| Cite an entry | Ctrl+Shift+R, a few letters, Enter | the same |
| A picture with its caption and credit | All commands, "figure", Enter, the file; the caption is typed at once; F4, Tab three times, the credit, **Show credit** | the same |
| Add a notation and use it | All commands, "new notation", Enter, name, Tab, symbol, Enter, **Insert** | the same |
| A handout of a talk | Ctrl+Shift+E, Tab eleven times or the mouse, Enter, Enter | Ctrl+Shift+E, Enter, Enter |
| An exam and its four copies | 1 and a name to type, then 4 exports | 1, then 4 exports: see the proposals |
| Attach a PDF to an entry | a click on the entry, **Attach file…**, the file; or a drop | the same |
| Change the language | Ctrl+comma, Tab, an arrow, Tab twice, Enter | Ctrl+comma, Tab, an arrow, Enter |
| Choose a Python and run a macro | All commands, "python", Enter, an arrow, Enter; then All commands, the macro's name, Enter | the same |
| Present on two screens | F5 | the same |

## Found and mended

| | App | Problem | Now |
|---|---|---|---|
| 1 | Stage | In **Reuse slides…**, the slides covered one another as soon as they did not all fit: seen with 39 slides in a window of 1300 × 900, and with 3 in a small one | Each row is as high as its slides, and the list scrolls |
| 2 | All | Enter did nothing in a list of a box. The PDF box of Stage starts on one, so Ctrl+Shift+E, Enter exported nothing | Enter does what it does in the fields beside it: the main button (`ui/src/parts/dialog.ts`) |
| 3 | Write, Stage | An export, an import or the opening of a long file said nothing while it ran | After half a second a line says "Exporting tides.pdf…" (`ui/src/parts/Busy.svelte`) |
| 4 | Write | **New from template…** opened its list under every other action, away from its button, without the keyboard, and it stayed open for the next time | The list is under its button and has the keyboard; Escape closes it. **Join shared document…** too |
| 5 | Write, Stage | A new file was always proposed as "Untitled", an import too | "Report", "Exam", or the name of the imported file |
| 6 | Write, Stage | Ctrl+P did nothing of decker's | It opens the PDF box |
| 7 | Library | Its settings were called **Options**, were saved with **Save**, and had no keys | **Settings**, **Apply** and Ctrl+comma, as in Write and Stage |
| 8 | Write, Stage | All commands found nothing for "interface language" or "answer key", found no export for "handout", and put **Notation library** before **Notations** for "notation" | These words find **Settings…** and **Export as PDF…**; a plural counts as the word itself |
| 9 | Stage | **Macros** was before **View** in the menu bar, and after it in Write | After it in both |
| 10 | Stage, Write | In a small window, the last menus ran out at the right, with their keys and half of their words | They stay in the window |
| 11 | Write | In a small window, the status bar ran out too, and the whole window could slide sideways | It goes on a second line under 860 pixels |
| 12 | Talk | In a small window, the colors of the pens ran out of their bar, over the notes | The bar has two lines |
| 13 | Library | In a small window, the box of keys was cut at the bottom | It scrolls |
| 14 | Library | "No entry selected." said nothing of what goes there | "Select an entry to see it here." |
| 15 | Library | The **Export** button asks for a file, without the three dots that say so | **Export…** |
| 16 | Stage | Ctrl+Y after an undo inserted the last thing once more, where Write and Library redo | It redoes what was undone, and repeats when there is nothing to redo |

Nothing was found out of reach of Tab, without a ring, or in a strange order; no other command of two apps has different keys.

## Left for a decision

1. **All the copies of an exam in one export.** An exam has four copies, and each takes an export of its own. Proposed: a last choice
   in the list **Edition**, "All editions", which asks for a name once and writes `exam-questions.pdf`, `exam-answer-key.pdf` and so on.
2. **The filters of decker Library in a narrow window.** Under 900 pixels the column of filters goes, and with it
   **Duplicates**, **Incomplete**, **Cited in** and the keywords: nothing else leads to them. Proposed: a list "All entries" over
   the search field, with the same choices, when the column has no room.
3. **The panels of Stage in a small window.** At 200 % the slide is a stamp between the list of slides and **Properties**. Proposed: under
   800 pixels, Stage starts with **Properties** closed, and opening a panel closes the other side.
4. **Spelling and language in the menus.** They are under **Review** in Write and under **Format** in Stage, which has no
   Review menu though it has comments and proposals. Proposed: a **Review** menu in Stage with the commands of Write's.
5. **"picture" in All commands** finds **Picture from library…** before **Figure…**, because the name wins over other
   words for a command. Proposed: call the command of Write **Picture…**, as in Stage.
