<!-- Written by kit/apps/manual/keys.mjs from the apps' own command tables. Do not edit it:
     run `npm run manual:keys` in kit/apps. -->

# Commands and keys

Here is every command in decker Write and decker Stage, menu by menu, with its keys. The keys for decker Talk
and decker Library follow.

You can also look these up in the apps: press **F1** for the keys or, in Write and Stage, **Ctrl+Shift+P** to
find a command by name. On a Mac, read **⌘** for Ctrl and **⌥** for Alt.

## decker Write

### File

| Command | Keys | What it does |
|---|---|---|
| New document… | `Ctrl+N` | Create a document. Its pictures and versions are kept in the same file. |
| New exam… |  | Create an exam with a first question, an answer booklet and an answer key. |
| Open… | `Ctrl+O` | Open another document. |
| Open folder… |  | Open a document or a presentation saved as a folder. |
| Close | `Ctrl+W` | Close the document and go back to the start screen. |
| Import… |  | Open a LaTeX, Markdown, Typst or Word file as a new document. |
| Save | `Ctrl+S` | Save the open file. |
| Save as… | `Ctrl+Shift+S` | Save a copy under another name, with its versions, and continue in the copy. |
| Save as folder… |  | Save a copy as a folder, to keep it in git or edit its text by hand, and continue in the copy. |
| Versions |  | Show or hide the document's versions. You can save, compare and restore them. |
| Export as PDF… | `Ctrl+Shift+E` | Choose the standard and the metadata, and save a PDF file. |
| Export as Typst project… |  | Save a folder with the Typst source and its files. You can compile it without decker. |
| Export as LaTeX… |  | Save a folder with the LaTeX source, the bibliography and the pictures, for a journal or a co-author. |
| Export as Word… |  | Save a .docx file. Tracked changes and comments stay as they are. |
| Export as pandoc Markdown… |  | Save a folder with Markdown for pandoc, which converts it to Word, HTML or EPUB. |
| Merge Word file… |  | Bring your co-author's edits back from the Word file you exported, as tracked changes. |
| Settings… | `Ctrl+,` | Set the name shown on your tracked changes and comments, and the interface language. |
| Quit | `Ctrl+Q` | Close this window and every window you opened from it. decker asks about unsaved changes first. |

### Edit

| Command | Keys | What it does |
|---|---|---|
| Undo | `Ctrl+Z` | Undo the last change. |
| Redo | `Ctrl+Shift+Z` | Redo the last change you undid. |
| Cut | `Ctrl+X` | Move the selection to the clipboard. |
| Copy | `Ctrl+C` | Copy the selection to the clipboard. |
| Paste | `Ctrl+V` | Insert the clipboard with its formatting: text, headings, lists, tables or pictures. |
| Paste as plain text | `Ctrl+Shift+V` | Insert the clipboard text without formatting. |
| Paste as Markdown |  | Insert text written in Markdown, with its formulas, styles and headings. |
| Find and replace… | `Ctrl+F` | Find text in the document and replace it. |
| Select all | `Ctrl+A` | Select the whole document. |
| Update numbers | `F9` | Update the section, equation, figure and table numbers, and the references to them. |
| Number on demand |  | Leave the numbers alone while you type, until you update them. Exported files always have the right numbers. |
| Keep chapters in files |  | Give each chapter its own file, or put them all back in the main file. The files change when you save. |
| Open chapter alone |  | Open the chapter at the cursor in its own window. The chapter must have its own file. |
| All commands… | `Ctrl+Shift+P` | Find a command by its name. |

### Insert

| Command | Keys | What it does |
|---|---|---|
| Formula | `Ctrl+M` | Insert a formula in the line, at the cursor. |
| Equation | `Ctrl+Shift+M` | Insert a numbered equation on its own line. |
| Citation or cross-reference | `Ctrl+Shift+R` | Cite a bibliography entry, or refer to a figure, an equation or a section. Typing @ does the same. |
| Entries from .bib file… |  | Add everything in a .bib file to the bibliography, to cite with @. You can also drop the file on the window. |
| Bibliography library |  | Open your bibliography in decker Library, to cite from it in this document. |
| Notation library |  | Open your notations in decker Library, to use them in this document. |
| Footnote | `Ctrl+Alt+F` | Insert a footnote at the cursor. |
| Figure… |  | Insert a picture with a caption and a number. |
| Picture from library… |  | Open your picture library in decker Library, to insert a picture with its caption and credit. |
| Drawing |  | Insert a figure that you draw in decker, with text boxes, shapes, arrows, pictures and formulas. |
| Edit drawing |  | Edit the drawing in the selected figure. Double-clicking the figure does the same. |
| Table |  | Insert a table with three rows and three columns. |
| Code listing |  | Insert a block of code. |
| Raw Typst |  | Insert your own Typst code, with LaTeX code to use instead in the LaTeX export. |
| Page break | `Ctrl+Enter` | Start a new page at the cursor. |
| Appendix |  | Start an appendix at the cursor. This section and the ones after it get letters: Appendix A, B… |
| Answer space |  | Leave room for an answer after the question. |
| Points total |  | Print the exam's points, added up. |
| Exercise points total |  | Add up and print this exercise's points. |
| Questions from bank… |  | Copy questions from another document, with their solutions, pictures and values. |
| Table of contents |  | Insert the list of sections with their page numbers. |
| List of figures |  | Insert the list of figures with their captions and page numbers. |
| List of tables |  | Insert the list of tables with their captions and page numbers. |
| Index |  | Insert the index: the marked entries with their page numbers. |
| Index entry | `Ctrl+Alt+X` | Mark the selected text for the index. |
| List of symbols |  | Insert a list with the notations used in the document. |
| List of acronyms |  | Insert the list of acronyms with their long forms. |
| List of picture credits |  | Insert a list with the picture credits and the figures they belong to. |
| New entry… |  | Add an entry to the bibliography. |
| New notation… |  | Add a notation or an acronym to the document. |

### Format

| Command | Keys | What it does |
|---|---|---|
| Paragraph style… |  | Make the current paragraph a heading, a list item, a quotation, a theorem, a proof or a solution. |
| Paragraph | `Ctrl+Alt+0` | Make the current heading or list item an ordinary paragraph. |
| Heading 1 | `Ctrl+Alt+1` | Make the current paragraph a section heading. |
| Heading 2 | `Ctrl+Alt+2` | Make the current paragraph a subsection heading. |
| Heading 3 | `Ctrl+Alt+3` | Make the current paragraph a subsubsection heading. |
| Bulleted list | `Ctrl+Shift+L` | Make the selected paragraphs a bulleted list. Tab moves an item one level down. |
| Numbered list | `Ctrl+Shift+O` | Make the selected paragraphs a numbered list. Tab moves an item one level down. |
| Bold | `Ctrl+B` | Make the selected text bold, or type in bold. |
| Italic | `Ctrl+I` | Make the selected text italic, or type in italic. |
| Underline | `Ctrl+U` | Underline the selected text. |
| Strikethrough | `Ctrl+Shift+X` | Draw a line through the selected text. |
| Code | `Ctrl+E` | Set the selected text in a code font. |
| Superscript | `Ctrl+Shift++` | Raise the selected text, as in x². |
| Subscript | `Ctrl+=` | Lower the selected text, as in H₂O. |
| Small caps | `Ctrl+Shift+K` | Set the selected text in small caps. |
| Highlight | `Ctrl+Shift+H` | Highlight the selected text in yellow, or remove the highlight. |
| Text color… |  | Change the selected text's color. |
| Link… | `Ctrl+K` | Link the selected text to an address, or edit the link at the cursor. |
| Open link |  | Open the link at the cursor in your browser or mail program. |
| Remove link |  | Remove the link at the cursor and keep its text. |
| Character style… |  | Give the selected text one of the document's character styles (Keyword, Species). |
| Remove character style |  | Remove the character style from the selected text. |
| Show in… |  | Choose which editions the selected blocks or slides are in. |
| Clear formatting | `Ctrl+\` | Remove bold, italic, color and other formatting from the selected text. |

### Table

| Command | Keys | What it does |
|---|---|---|
| Table |  | Insert a table with three rows and three columns. |
| Insert row above |  | Insert a row above the current one. |
| Insert row below |  | Insert a row below the current one. |
| Insert column left |  | Insert a column left of the current one. |
| Insert column right |  | Insert a column right of the current one. |
| Delete row |  | Delete the current row. |
| Delete column |  | Delete the current column. |
| Merge right |  | Merge the current cell with the one on its right. |
| Merge down |  | Merge the current cell with the one below. |
| Split cell |  | Split the merged cell into its original cells. |

### Review

| Command | Keys | What it does |
|---|---|---|
| Track changes | `Ctrl+Shift+T` | Record insertions and deletions, to accept or reject later. |
| Next change |  | Select the next tracked change. |
| Previous change |  | Select the previous tracked change. |
| Add comment… | `Ctrl+Alt+M` | Comment on the selected text. |
| Accept all changes |  | Accept every tracked change in the document. |
| Reject all changes |  | Reject every tracked change in the document. |
| Next misspelled word | `F7` | Go to the next misspelled word. |
| Previous misspelled word | `Shift+F7` | Go to the previous misspelled word. |
| Check spelling |  | Turn the red underlining under misspelled words on or off. |
| Selection language… |  | Set the language for the selected text, for its spelling and hyphenation. |
| Paragraph language… |  | Set the paragraph's language, if it differs from the document's. |

### View

| Command | Keys | What it does |
|---|---|---|
| Outline |  | Show or hide the list of sections. |
| Source | `Ctrl+Alt+S` | Show or hide the document source next to the pages. |
| Properties |  | Show or hide the properties for what you select. |
| Go to properties | `F4` | Show the selection's properties and move the keyboard there, or go back to the text. |
| Document and layout |  | Set the document's title, authors and layout. |
| Changes and comments |  | Show or hide the tracked changes and comments. |
| Bibliography |  | Open the bibliography manager, to add, edit, import and cite entries. It opens in its own window, or next to the pages when docked. |
| Notations |  | Open the notation manager, to add, edit, import and insert notations and acronyms. It opens in its own window, or next to the pages when docked. |
| Versions |  | Show or hide the document's versions. You can save, compare and restore them. |
| Problems |  | Show or hide the errors and warnings in the document. |
| Show labels |  | Show labels and index entries in the margin. They are never printed. |
| Edition… |  | Choose an edition to dim what it leaves out. |
| Next panel | `F6` | Move the keyboard to the next panel. Escape goes back to the text. |
| Previous panel | `Shift+F6` | Move the keyboard to the previous panel. Escape goes back to the text. |
| Zoom in | `Ctrl++` | Show the page or the slide larger. |
| Zoom out | `Ctrl+-` | Show the page or the slide smaller. |
| Actual size | `Ctrl+0` | Show the page or the slide at its printed size. |

### Macros

| Command | Keys | What it does |
|---|---|---|
| New macro… |  | Create a macro from a commented starter or an example. |
| Open macros folder |  | Open your macros folder, to edit the macros in your own editor. |
| Stop macro |  | Stop the running macro and undo its changes. |
| Macros panel |  | Show or hide your macros, their output and the Python they run with. |
| Python interpreter… |  | Choose which Python runs your macros. |

### Help

| Command | Keys | What it does |
|---|---|---|
| Keyboard shortcuts | `F1` | Show the keyboard shortcuts. |
| Copy diagnostics |  | Copy what we need to look into a problem: versions, system, last errors. It includes no text from the document. |
| Save diagnostics… |  | Save the diagnostics, the logs and the crash reports as one file to send. It includes no text from the document. |
| Record problem |  | Record everything decker does. Make the problem happen, then choose this command again and save the file to send. |
| Debug mode |  | Write a detailed log of what decker does, until you turn it off. It includes no text from the document. |
| Debug panel | `F8` | Show the keyboard focus, the last keys and the last calls. Turn on debug mode first. |
| Web inspector |  | Open the developer tools for this window. Turn on debug mode first. |

## decker Stage

### File

| Command | Keys | What it does |
|---|---|---|
| New presentation… | `Ctrl+N` | Create a presentation. Its pictures and versions are kept in the same file. |
| New from layouts… |  | Create a presentation with the layouts from a layout file (.dkl) or another presentation. |
| Open… | `Ctrl+O` | Open another presentation. |
| Open folder… |  | Open a document or a presentation saved as a folder. |
| Close | `Ctrl+W` | Close the presentation and go back to the start screen. |
| Import PowerPoint… |  | Open a PowerPoint file (.pptx) as a new presentation. |
| Save | `Ctrl+S` | Save the open file. |
| Save as… | `Ctrl+Shift+S` | Save a copy under another name, with its versions, and continue in the copy. |
| Save as folder… |  | Save a copy as a folder, to keep it in git or edit its text by hand, and continue in the copy. |
| Versions |  | Show or hide the presentation's versions. You can save, compare and restore them. |
| Export as PDF… | `Ctrl+Shift+E` | Choose the standard and the metadata, and save a PDF file. |
| Export as PowerPoint… |  | Save a .pptx file with its builds and transitions. |
| Export slides (PNG)… |  | Save a folder with a PNG picture for each slide in the handout. |
| Export slides (SVG)… |  | Save a folder with an SVG drawing for each slide in the handout, sharp at any size. |
| Export as Typst project… |  | Save a folder with the Typst source and its files. You can compile it without decker. |
| Present | `F5` | Present with decker Talk from the first slide, including unsaved edits. |
| Present from current slide | `Shift+F5` | Present with decker Talk from the current slide. |
| Present in window | `Ctrl+Enter` | Present in this window from the current slide. Click or press an arrow key to go on, Escape to end. |
| Settings… | `Ctrl+,` | Set the name shown on your tracked changes and comments, and the interface language. |
| Quit | `Ctrl+Q` | Close this window and every window you opened from it. decker asks about unsaved changes first. |

### Edit

| Command | Keys | What it does |
|---|---|---|
| Undo | `Ctrl+Z` | Undo the last change. |
| Redo | `Ctrl+Shift+Z` | Redo the last change you undid. |
| Repeat | `Ctrl+Y` | Insert or arrange again, as you just did. After an undo, redo it. |
| Cut | `Ctrl+X` | Move the selection to the clipboard. |
| Copy | `Ctrl+C` | Copy the selection to the clipboard. |
| Paste | `Ctrl+V` | Insert the clipboard with its formatting: text, headings, lists, tables or pictures. |
| Duplicate | `Ctrl+D` | Duplicate the selected elements or slides. |
| Delete |  | Delete the selected elements or slides. |
| Copy style | `Ctrl+Alt+C` | Copy how the selected element looks: fill, outline, alignment, size and font. |
| Paste style | `Ctrl+Alt+V` | Apply the copied formatting to the selected elements. |
| Find and replace… | `Ctrl+F` | Find text in the slides and the speaker notes and replace it. |
| Select all | `Ctrl+A` | Select everything on the slide. |
| Select same type |  | Select every element on the slide with the same type as the selected one. |
| All commands… | `Ctrl+Shift+P` | Find a command by its name. |

### Insert

| Command | Keys | What it does |
|---|---|---|
| Text box | `Ctrl+Shift+T` | Insert a text box and type in it. |
| Picture… |  | Insert a picture. decker copies it into the presentation. |
| Picture from library… |  | Open your picture library in decker Library, to insert a picture with its caption and credit. |
| Video… |  | Insert a video or an animated GIF. decker copies it into the presentation, and it plays when you present. |
| Table |  | Insert a table with three rows and three columns. |
| Formula | `Ctrl+M` | Insert a formula in the text you are editing, or else in its own box. |
| Citation or cross-reference | `Ctrl+Shift+R` | Cite a bibliography entry, or refer to a figure, an equation or a section. Typing @ does the same. |
| Entries from .bib file… |  | Add everything in a .bib file to the bibliography, to cite with @. You can also drop the file on the window. |
| Bibliography library |  | Open your bibliography in decker Library, to cite from it in this presentation. |
| Notation library |  | Open your notations in decker Library, to use them in this presentation. |
| New notation… |  | Add a notation or an acronym to the presentation. |
| Rectangle |  | Insert a rectangle. |
| Ellipse |  | Insert an ellipse. |
| Line |  | Insert a straight line. |
| Arrow |  | Insert an arrow. |
| Triangle |  | Insert a triangle. |
| Diamond |  | Insert a diamond. |
| Pentagon |  | Insert a pentagon. |
| Hexagon |  | Insert a hexagon. |
| Star |  | Insert a five-pointed star. |
| Callout |  | Insert a speech bubble and type in it. |
| Block arrow |  | Insert a wide arrow that can hold text. |
| Freehand |  | Draw a line by hand. End where you started to close it. |
| Curve |  | Draw a curve point by point. Click for a corner, drag for a curve, press Enter to finish. |
| Typst drawing |  | Insert a drawing written in Typst, with a CeTZ example to edit. |
| Chart |  | Insert a column chart. You edit its numbers in a table in the panel. |
| Plot |  | Insert a plot written in Typst with cetz-plot. It starts with two example curves to edit. |
| Code listing |  | Insert a code listing with syntax highlighting. |
| Outline |  | Insert the list of sections, with the current one highlighted. |
| Bibliography |  | Insert a list with every entry cited in the presentation. |
| Picture credits |  | Insert a list with the picture credits and the slides they belong to. |
| List of symbols |  | Insert a list with the notations used in the presentation. |
| Slide number |  | Add the slide number to the current slide's layout, for every slide that uses it. |
| Date |  | Add the presentation date to the current slide's layout. |
| Footer |  | Add a footer with the presentation title to the current slide's layout. |
| Automatic numbers and footers |  | Move slide numbers and footers typed on every slide to the layout, so they follow when you move slides. |

### Format

| Command | Keys | What it does |
|---|---|---|
| Bold | `Ctrl+B` | Make the selected text bold, or type in bold. |
| Italic | `Ctrl+I` | Make the selected text italic, or type in italic. |
| Underline | `Ctrl+U` | Underline the selected text. |
| Strikethrough | `Ctrl+Shift+X` | Draw a line through the selected text. |
| Code | `Ctrl+E` | Set the selected text in a code font. |
| Superscript | `Ctrl+Shift++` | Raise the selected text, as in x². |
| Subscript | `Ctrl+=` | Lower the selected text, as in H₂O. |
| Small caps | `Ctrl+Shift+K` | Set the selected text in small caps. |
| Highlight | `Ctrl+Shift+H` | Highlight the selected text in yellow, or remove the highlight. |
| Text color… |  | Change the selected text's color. |
| Link… | `Ctrl+K` | Link the selected text to an address, or edit the link at the cursor. |
| Open link |  | Open the link at the cursor in your browser or mail program. |
| Remove link |  | Remove the link at the cursor and keep its text. |
| Clear formatting | `Ctrl+\` | Remove bold, italic, color and other formatting from the selected text. |

### Slide

| Command | Keys | What it does |
|---|---|---|
| New slide | `Ctrl+Shift+N` | Add a slide with the same layout after the current one. |
| New outline slide |  | Add a slide after the current one, with the list of sections. |
| New section |  | Add a slide after the current one that starts a section. Its title names the section. |
| New bibliography slide |  | Add a slide after the current one, with every cited entry. |
| New credits slide |  | Add a slide after the current one, with every picture credit, even those not shown on their slides. |
| New symbols slide |  | Add a slide after the current one, with the notations used in the presentation. |
| Reuse slides… |  | Insert slides from another presentation or a PowerPoint file, with their pictures, notations and citations. |
| Duplicate slide |  | Add a copy of the current slide after it. |
| Delete slide |  | Delete the current slide, or the slides selected in the slide list. |
| Show in talk only |  | Show the slide in the talk, and skip it in the handout. Choose it again to have the slide everywhere. |
| Show in handout only |  | Skip the slide in the talk, and print it in the handout. Choose it again to have the slide everywhere. |
| Draft |  | Keep the slide in the editor only, out of every edition. |
| Show in… |  | Choose which editions the selected blocks or slides are in. |
| Edit layouts and themes |  | Edit the layouts and themes your slides share, or go back to the slides. |
| New layout |  | Add a layout with a title and a text, and edit it. |
| New theme |  | Add a theme and edit it. Layouts can share its fonts, colors and elements. |
| Delete layout or theme |  | Delete the layout or theme you are editing. Its slides keep their content. |
| Apply layouts… |  | Use the layouts and themes from a layout file (.dkl) or another presentation. Your slides keep their content. |
| Save layouts… |  | Save the layouts and themes as a layout file (.dkl), to use in other presentations. |

### Table

| Command | Keys | What it does |
|---|---|---|
| Table |  | Insert a table with three rows and three columns. |
| Insert row above |  | Insert a row above the current one. |
| Insert row below |  | Insert a row below the current one. |
| Insert column left |  | Insert a column left of the current one. |
| Insert column right |  | Insert a column right of the current one. |
| Delete row |  | Delete the current row. |
| Delete column |  | Delete the current column. |
| Merge right |  | Merge the current cell with the one on its right. |
| Merge down |  | Merge the current cell with the one below. |
| Split cell |  | Split the merged cell into its original cells. |

### Arrange

| Command | Keys | What it does |
|---|---|---|
| Bring to front | `Ctrl+Shift+]` | Move the selected elements in front of all others. |
| Bring forward | `Ctrl+]` | Move the selected elements one step forward. |
| Send backward | `Ctrl+[` | Move the selected elements one step backward. |
| Send to back | `Ctrl+Shift+[` | Move the selected elements behind all others. |
| Group | `Ctrl+G` | Group the selected elements, to move and resize them together. |
| Ungroup | `Ctrl+Shift+G` | Split the selected group into its elements. |
| Align left |  | Line up the selected elements on their left edges. A single element aligns to the slide. |
| Align center |  | Line up the selected elements on their horizontal centers. |
| Align right |  | Line up the selected elements on their right edges. |
| Align top |  | Line up the selected elements on their top edges. |
| Align middle |  | Line up the selected elements on their vertical centers. |
| Align bottom |  | Line up the selected elements on their bottom edges. |
| Distribute horizontally |  | Space the selected elements evenly from left to right. |
| Distribute vertically |  | Space the selected elements evenly from top to bottom. |
| Align to slide |  | Align and distribute against the slide instead of the selected elements. |
| Rotate right 90° |  | Rotate the selected elements 90° clockwise. |
| Rotate left 90° |  | Rotate the selected elements 90° counterclockwise. |
| Flip horizontal |  | Flip the selected elements left to right. |
| Flip vertical |  | Flip the selected elements top to bottom. |
| Edit points |  | Move, add and delete points on the selected path. |
| Appear on next click | `Ctrl+Shift+A` | Hide the selected elements at first and show them at the next click. |
| Lock |  | Lock the selected elements, so that you cannot move, resize or rotate them on the slide. |
| Hide |  | Hide the selected elements. You can show them again from the list of elements. |

### Review

| Command | Keys | What it does |
|---|---|---|
| Next misspelled word | `F7` | Go to the next misspelled word. |
| Previous misspelled word | `Shift+F7` | Go to the previous misspelled word. |
| Check spelling |  | Turn the red underlining under misspelled words on or off. |
| Selection language… |  | Set the language for the selected text, for its spelling and hyphenation. |
| Text box language… |  | Set the selected box's language, if it differs from the presentation's. |
| Presentation language… |  | Set the language for the presentation: its spelling, hyphenation and quotation marks. |

### View

| Command | Keys | What it does |
|---|---|---|
| Slides |  | Show or hide the slide list. |
| Speaker notes |  | Show or hide the slide's speaker notes. |
| Properties |  | Show or hide the properties for what you select. |
| Go to properties | `F4` | Show the selection's properties and move the keyboard there, or go back to the text. |
| Source | `Ctrl+Alt+S` | Show or hide the presentation source (presentation.toml). |
| Changes and comments |  | Show or hide the tracked changes and comments. |
| Notations |  | Open the notation manager, to add, edit, import and insert notations and acronyms. It opens in its own window, or next to the slide when docked. |
| Versions |  | Show or hide the presentation's versions. You can save, compare and restore them. |
| Problems |  | Show or hide the errors and warnings in the presentation. |
| Snap to guides |  | Snap elements you drag to edges and centers, on the slide and on other elements. Hold Alt to move freely. |
| Grid |  | Show a 20-point grid on the slide and snap to it. |
| Edition… |  | Choose an edition to dim what it leaves out. |
| Show next click | `Ctrl+Shift+Page Down` | Show the slide after its next click and play its builds. |
| Show previous click | `Ctrl+Shift+Page Up` | Show the slide before its last click. |
| Next panel | `F6` | Move the keyboard to the next panel. Escape goes back to the text. |
| Previous panel | `Shift+F6` | Move the keyboard to the previous panel. Escape goes back to the text. |
| Zoom in | `Ctrl++` | Show the page or the slide larger. |
| Zoom out | `Ctrl+-` | Show the page or the slide smaller. |
| Actual size | `Ctrl+0` | Show the page or the slide at its printed size. |

### Macros

| Command | Keys | What it does |
|---|---|---|
| New macro… |  | Create a macro from a commented starter or an example. |
| Open macros folder |  | Open your macros folder, to edit the macros in your own editor. |
| Stop macro |  | Stop the running macro and undo its changes. |
| Macros panel |  | Show or hide your macros, their output and the Python they run with. |
| Python interpreter… |  | Choose which Python runs your macros. |

### Help

| Command | Keys | What it does |
|---|---|---|
| Keyboard shortcuts | `F1` | Show the keyboard shortcuts. |
| Copy diagnostics |  | Copy what we need to look into a problem: versions, system, last errors. It includes no text from the presentation. |
| Save diagnostics… |  | Save the diagnostics, the logs and the crash reports as one file to send. It includes no text from the presentation. |
| Record problem |  | Record everything decker does. Make the problem happen, then choose this command again and save the file to send. |
| Debug mode |  | Write a detailed log of what decker does, until you turn it off. It includes no text from the presentation. |
| Debug panel | `F8` | Show the keyboard focus, the last keys and the last calls. Turn on debug mode first. |
| Web inspector |  | Open the developer tools for this window. Turn on debug mode first. |

## decker Talk

These keys work in both the presenter's window and the audience window, so a clicker works too.

| Keys | What they do |
|---|---|
| → ↓ Space Page Down Enter | Next |
| ← ↑ Page Up Backspace | Previous |
| Home / End | First or last slide |
| 12 Enter | Go to slide number |
| R | Back to last slide |
| Tab, O | Overview |
| B, . | Black screen |
| W, , | White screen |
| F | Freeze |
| L | Laser pointer |
| P, D | Pen |
| H | Highlighter |
| E | Eraser |
| C | Erase all |
| T | Start or pause timer |
| S | Swap screens |
| V | Presenter view |
| Escape | Deselect tool, end talk |

## decker Library

These keys are for the bibliography. The notations and pictures windows have **Open file**, **Undo, redo**, **Help** and
**Close window** too. With notations, you can also use **Settings**, and with pictures, **Search**.

| Keys | What they do |
|---|---|
| `Ctrl+F` | Search |
| `Ctrl+N` | New entry |
| `Ctrl+O` | Open file |
| `Enter` | Edit entry |
| `Ctrl+Enter` | Cite in document |
| `↑ ↓` | Next, previous entry |
| `Shift+↑ ↓` | Extend selection |
| `Ctrl+A` | Select all |
| `Delete` | Delete |
| `Ctrl+Z` | Undo, redo |
| `Ctrl+,` | Settings |
| `Ctrl+Enter` | Save form |
| `F1` | Help |
| `Ctrl+W` | Close window |
