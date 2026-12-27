<!-- Written by kit/apps/manual/keys.mjs from the command tables of the apps. Do not edit it:
     run `npm run manual:keys` in kit/apps. -->

# Commands and keys

Every command of decker Write and decker Stage, menu by menu, with its keys, then the keys of decker Talk and decker
Library. In an app, **F1** shows the keys,
and **Ctrl+Shift+P** in Write and Stage finds a command by its name. On a Mac, read **⌘** for
Ctrl and **⌥** for Alt.

## decker Write

### File

| Command | Keys | What it does |
|---|---|---|
| New document… | `Ctrl+N` | Create a document. Its pictures and its versions are kept in the same file. |
| Open… | `Ctrl+O` | Open another document. |
| Open folder… |  | Open a document or a presentation saved as a folder. |
| Close | `Ctrl+W` | Close the document and go back to the start screen. |
| Import… |  | Open a LaTeX, Markdown, Typst or Word file as a new document. |
| Save | `Ctrl+S` | Save the open file. |
| Save as… | `Ctrl+Shift+S` | Save a copy with its versions under another name, and continue in the copy. |
| Save as folder… |  | Save a copy as a folder, to keep it in git or edit its text by hand, and continue in the copy. |
| Versions |  | Show or hide the versions of the document, to save, compare or restore one. |
| Export as PDF… | `Ctrl+Shift+E` | Choose the standard and the metadata, and save a PDF file. |
| Export as Typst project… |  | Save a folder with the Typst source and its files, ready to compile with Typst alone. |
| Export as LaTeX… |  | Save a folder with the LaTeX source, the bibliography and the pictures, for a journal or a co-author. |
| Export as Word… |  | Save a .docx file. Tracked changes and comments stay tracked changes and comments. |
| Export as pandoc Markdown… |  | Save a folder with Markdown for pandoc, which converts it to Word, HTML or EPUB. |
| Merge Word file… |  | Bring in a co-author's edits of the Word file you exported, as tracked changes. |
| Settings… | `Ctrl+,` | Set the name shown on your tracked changes and comments. |
| Quit | `Ctrl+Q` | Close every window opened from this one, and this one. Unsaved changes are asked about first. |

### Edit

| Command | Keys | What it does |
|---|---|---|
| Undo | `Ctrl+Z` | Undo the last change. |
| Redo | `Ctrl+Shift+Z` | Redo the change last undone. |
| Cut | `Ctrl+X` | Move the selection to the clipboard. |
| Copy | `Ctrl+C` | Copy the selection to the clipboard. |
| Paste | `Ctrl+V` | Insert the clipboard with its formatting: text, headings, lists, tables or pictures. |
| Paste as plain text | `Ctrl+Shift+V` | Insert the text of the clipboard without formatting. |
| Paste as Markdown |  | Insert text written in Markdown, with its formulas, styles and headings. |
| Find and replace… | `Ctrl+F` | Find text in the document and replace it. |
| Select all | `Ctrl+A` | Select the whole document. |
| Update numbers | `F9` | Update the numbers of sections, equations, figures and tables, and the references to them. |
| Number on demand |  | Keep the numbers as they are while you type, until you update them. Exported files always have the right numbers. |
| Keep chapters in files |  | Keep each chapter in a file of its own, or all of them in the main file again. The files change when you save. |
| Open chapter alone |  | Open the chapter of the caret in a window of its own. It must be kept in a file. |
| All commands… | `Ctrl+Shift+P` | Find a command by its name. |

### Insert

| Command | Keys | What it does |
|---|---|---|
| Formula | `Ctrl+M` | Insert a formula in the line, at the cursor. |
| Equation | `Ctrl+Shift+M` | Insert a numbered equation on its own line. |
| Citation or cross-reference | `Ctrl+Shift+R` | Cite an entry of the bibliography, or refer to a figure, an equation or a section. Typing @ does the same. |
| Entries from .bib file… |  | Add the entries of a .bib file to the bibliography, to cite them with @. You can also drop the file on the window. |
| Bibliography library |  | Open your bibliography in decker Library, to cite from it in this document. |
| Notation library |  | Open your notations in decker Library, to use them in this document. |
| Footnote | `Ctrl+Alt+F` | Insert a footnote at the cursor. |
| Figure… |  | Insert a picture with a caption and a number. |
| Drawing |  | Insert a figure to draw in decker, with text boxes, shapes, arrows, pictures and formulas. |
| Edit drawing |  | Edit the drawing of the selected figure. Double-clicking the figure does the same. |
| Table |  | Insert a table of three rows and three columns. |
| Code listing |  | Insert a block of code. |
| Raw Typst |  | Insert a block of Typst markup, and what the LaTeX export writes in its place. |
| Page break | `Ctrl+Enter` | Start a new page at the cursor. |
| Appendix |  | Start an appendix at the cursor. This section and those after it are lettered: Appendix A, B… |
| Table of contents |  | Insert the list of sections with their page numbers. |
| List of figures |  | Insert the list of figures with their captions and page numbers. |
| List of tables |  | Insert the list of tables with their captions and page numbers. |
| Index |  | Insert the index: the marked entries with their page numbers. |
| Index entry | `Ctrl+Alt+X` | Mark the selected text for the index. |
| List of symbols |  | Insert the list of the notations used in the document. |
| List of acronyms |  | Insert the list of acronyms with their long forms. |
| List of picture credits |  | Insert the list of the credits of the pictures, with the figures each is for. |
| New entry… |  | Add an entry to the bibliography. |
| New notation… |  | Add a notation or an acronym to the document. |

### Format

| Command | Keys | What it does |
|---|---|---|
| Paragraph style… |  | Make the current paragraph a heading, a list item, a quotation, a theorem or a proof. |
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
| Code | `Ctrl+E` | Set the selected text in the font of computer code. |
| Superscript | `Ctrl+Shift++` | Raise the selected text, as in x². |
| Subscript | `Ctrl+=` | Lower the selected text, as in H₂O. |
| Small caps | `Ctrl+Shift+K` | Set the selected text in small caps. |
| Highlight | `Ctrl+Shift+H` | Highlight the selected text in yellow, or remove the highlight. |
| Text color… |  | Choose the color of the selected text. |
| Link… | `Ctrl+K` | Link the selected text to an address, or edit the link at the cursor. |
| Open link |  | Open the link at the cursor in the browser or the mail program. |
| Remove link |  | Remove the link at the cursor and keep its text. |
| Character style… |  | Give the selected text a character style of the document (Keyword, Species). |
| Remove character style |  | Remove the character style from the selected text. |
| Clear formatting | `Ctrl+\` | Remove bold, italic, color and other formatting from the selected text. |

### Table

| Command | Keys | What it does |
|---|---|---|
| Table |  | Insert a table of three rows and three columns. |
| Insert row above |  | Insert a row above the current one. |
| Insert row below |  | Insert a row below the current one. |
| Insert column left |  | Insert a column to the left of the current one. |
| Insert column right |  | Insert a column to the right of the current one. |
| Delete row |  | Delete the current row. |
| Delete column |  | Delete the current column. |
| Merge right |  | Merge the current cell with the one on its right. |
| Merge down |  | Merge the current cell with the one below. |
| Split cell |  | Split the current merged cell into its original cells. |

### Review

| Command | Keys | What it does |
|---|---|---|
| Track changes | `Ctrl+Shift+T` | Record insertions and deletions, to accept or reject later. |
| Next change |  | Select the next tracked change. |
| Previous change |  | Select the previous tracked change. |
| Add comment… | `Ctrl+Alt+M` | Comment on the selected text. |
| Accept all changes |  | Accept every tracked change of the document. |
| Reject all changes |  | Reject every tracked change of the document. |
| Next misspelled word | `F7` | Go to the next misspelled word. |
| Previous misspelled word | `Shift+F7` | Go to the previous misspelled word. |
| Check spelling |  | Turn on or off the red underlining of misspelled words. |
| Selection language… |  | Set the language of the selected text, for its spelling and hyphenation. |
| Paragraph language… |  | Set the language of the paragraph, when it differs from that of the document. |

### View

| Command | Keys | What it does |
|---|---|---|
| Outline |  | Show or hide the outline of the sections. |
| Source | `Ctrl+Alt+S` | Show or hide the source of the document beside the pages. |
| Properties |  | Show or hide the properties of the selection. |
| Go to properties | `F4` | Show the properties of the selection and move the keyboard there, or back to the text. |
| Document and layout |  | Show or hide the title, the authors and the layout of the document. |
| Changes and comments |  | Show or hide the list of tracked changes and comments. |
| Bibliography |  | Open the bibliography manager, to add, edit, import and cite entries. It opens in its own window, or beside the pages when docked. |
| Notations |  | Open the notation manager, to add, edit, import and insert notations and acronyms. It opens in its own window, or beside the pages when docked. |
| Versions |  | Show or hide the versions of the document, to save, compare or restore one. |
| Problems |  | Show or hide the errors and warnings about the document. |
| Show labels |  | Show labels and index entries in the margin. They are never printed. |
| Next panel | `F6` | Move the keyboard to the next panel. Escape goes back to the text. |
| Previous panel | `Shift+F6` | Move the keyboard to the previous panel. Escape goes back to the text. |
| Zoom in | `Ctrl++` | Show the page or the slide larger. |
| Zoom out | `Ctrl+-` | Show the page or the slide smaller. |
| Actual size | `Ctrl+0` | Show the page or the slide at its printed size. |

### Macros

| Command | Keys | What it does |
|---|---|---|
| New macro… |  | Create a macro from a commented starter or an example. |
| Open macros folder |  | Open your macros folder in the file manager, to edit the macros in your own editor. |
| Stop macro |  | Stop the running macro and undo its changes. |
| Macros panel |  | Show or hide the list of macros, the output of the running one, and the Python used. |
| Python interpreter… |  | Choose the Python that runs the macros. |

### Help

| Command | Keys | What it does |
|---|---|---|
| Keyboard shortcuts | `F1` | Show the keyboard shortcuts. |
| Copy diagnostics |  | Copy what is needed to report a problem: versions, system, last errors. No text of the document is included. |
| Save diagnostics… |  | Save one file to send, with the diagnostics, the logs and the crash reports. No text of the document is included. |
| Record problem |  | Record everything decker does. Make the problem happen, then choose this command again and save the file to send. |
| Debug mode |  | Write a detailed log of everything decker does, until you turn it off. No text of the document is included. |
| Debug panel | `F8` | Show the keyboard focus, the last keys and the last calls. Needs the debug mode. |
| Web inspector |  | Open the developer tools of this window. Needs the debug mode. |

## decker Stage

### File

| Command | Keys | What it does |
|---|---|---|
| New presentation… | `Ctrl+N` | Create a presentation. Its pictures and its versions are kept in the same file. |
| New from layouts… |  | Create a presentation with the layouts of a layout file (.dkl) or of another presentation. |
| Open… | `Ctrl+O` | Open another presentation. |
| Open folder… |  | Open a document or a presentation saved as a folder. |
| Close | `Ctrl+W` | Close the presentation and go back to the start screen. |
| Import PowerPoint… |  | Open a PowerPoint file (.pptx) as a new presentation. |
| Save | `Ctrl+S` | Save the open file. |
| Save as… | `Ctrl+Shift+S` | Save a copy with its versions under another name, and continue in the copy. |
| Save as folder… |  | Save a copy as a folder, to keep it in git or edit its text by hand, and continue in the copy. |
| Versions |  | Show or hide the versions of the presentation, to save, compare or restore one. |
| Export as PDF… | `Ctrl+Shift+E` | Choose the standard and the metadata, and save a PDF file. |
| Export as PowerPoint… |  | Save a .pptx file with its builds and transitions. |
| Export slides (PNG)… |  | Save a folder with a PNG picture of each slide of the handout. |
| Export slides (SVG)… |  | Save a folder with an SVG drawing of each slide of the handout, sharp at any size. |
| Export as Typst project… |  | Save a folder with the Typst source and its files, ready to compile with Typst alone. |
| Present | `F5` | Present with decker Talk from the first slide, with the edits not saved yet. |
| Present from current slide | `Shift+F5` | Present with decker Talk from the current slide. |
| Present in window | `Ctrl+Enter` | Present in this window from the current slide. Click or press an arrow key to go on, Escape to end. |
| Settings… | `Ctrl+,` | Set the name shown on your tracked changes and comments. |
| Quit | `Ctrl+Q` | Close every window opened from this one, and this one. Unsaved changes are asked about first. |

### Edit

| Command | Keys | What it does |
|---|---|---|
| Undo | `Ctrl+Z` | Undo the last change. |
| Redo | `Ctrl+Shift+Z` | Redo the change last undone. |
| Repeat | `Ctrl+Y` | Repeat the last insertion or arrangement. |
| Cut | `Ctrl+X` | Move the selection to the clipboard. |
| Copy | `Ctrl+C` | Copy the selection to the clipboard. |
| Paste | `Ctrl+V` | Insert the clipboard with its formatting: text, headings, lists, tables or pictures. |
| Duplicate | `Ctrl+D` | Duplicate the selected elements or slides. |
| Delete |  | Delete the selected elements or slides. |
| Copy style | `Ctrl+Alt+C` | Copy the formatting of the selected element: fill, outline, alignment, size and font. |
| Paste style | `Ctrl+Alt+V` | Apply the copied formatting to the selected elements. |
| Find and replace… | `Ctrl+F` | Find text in the slides and the speaker notes and replace it. |
| Select all | `Ctrl+A` | Select every element of the slide. |
| Select same type |  | Select every element of the slide with the type of the selected one. |
| All commands… | `Ctrl+Shift+P` | Find a command by its name. |

### Insert

| Command | Keys | What it does |
|---|---|---|
| Text box | `Ctrl+Shift+T` | Insert a text box and type in it. |
| Picture… |  | Insert a picture. It is copied into the presentation. |
| Video… |  | Insert a video or an animated GIF. It is copied into the presentation and plays when you present. |
| Table |  | Insert a table of three rows and three columns. |
| Formula | `Ctrl+M` | Insert a formula in the text, or in a box of its own when no text is being edited. |
| Citation or cross-reference | `Ctrl+Shift+R` | Cite an entry of the bibliography, or refer to a figure, an equation or a section. Typing @ does the same. |
| Entries from .bib file… |  | Add the entries of a .bib file to the bibliography, to cite them with @. You can also drop the file on the window. |
| Bibliography library |  | Open your bibliography in decker Library, to cite from it in this presentation. |
| Notation library |  | Open your notations in decker Library, to use them in this presentation. |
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
| Freehand |  | Draw a line by hand. End it at its start to close it. |
| Curve |  | Draw a curve point by point. Click for a corner, drag for a curve, press Enter to finish. |
| Typst drawing |  | Insert a drawing written in Typst, with a CeTZ example to edit. |
| Chart |  | Insert a column chart whose numbers are edited in a table in the panel. |
| Plot |  | Insert a plot of functions written in Typst with cetz-plot, with an example of two curves to edit. |
| Code listing |  | Insert a code listing with syntax highlighting. |
| Outline |  | Insert the list of sections, with the current one highlighted. |
| Bibliography |  | Insert the list of the entries cited in the presentation. |
| Picture credits |  | Insert the list of the credits of the pictures, with the slides each is on. |
| Slide number |  | Add the slide number to the layout of the current slide, for every slide with this layout. |
| Date |  | Add the date of the presentation to the layout of the current slide. |
| Footer |  | Add a footer with the title of the presentation to the layout of the current slide. |

### Format

| Command | Keys | What it does |
|---|---|---|
| Bold | `Ctrl+B` | Make the selected text bold, or type in bold. |
| Italic | `Ctrl+I` | Make the selected text italic, or type in italic. |
| Underline | `Ctrl+U` | Underline the selected text. |
| Strikethrough | `Ctrl+Shift+X` | Draw a line through the selected text. |
| Code | `Ctrl+E` | Set the selected text in the font of computer code. |
| Superscript | `Ctrl+Shift++` | Raise the selected text, as in x². |
| Subscript | `Ctrl+=` | Lower the selected text, as in H₂O. |
| Small caps | `Ctrl+Shift+K` | Set the selected text in small caps. |
| Highlight | `Ctrl+Shift+H` | Highlight the selected text in yellow, or remove the highlight. |
| Text color… |  | Choose the color of the selected text. |
| Link… | `Ctrl+K` | Link the selected text to an address, or edit the link at the cursor. |
| Open link |  | Open the link at the cursor in the browser or the mail program. |
| Remove link |  | Remove the link at the cursor and keep its text. |
| Clear formatting | `Ctrl+\` | Remove bold, italic, color and other formatting from the selected text. |
| Selection language… |  | Set the language of the selected text, for its spelling and hyphenation. |
| Text box language… |  | Set the language of the selected box, when it differs from that of the presentation. |
| Presentation language… |  | Set the language of the presentation, for its spelling, hyphenation and quotation marks. |
| Check spelling |  | Turn on or off the red underlining of misspelled words. |
| Next misspelled word | `F7` | Go to the next misspelled word. |
| Previous misspelled word | `Shift+F7` | Go to the previous misspelled word. |

### Slide

| Command | Keys | What it does |
|---|---|---|
| New slide | `Ctrl+Shift+N` | Add a slide with the same layout after the current one. |
| New outline slide |  | Add a slide with the list of sections after the current one. |
| New section |  | Add a slide that starts a section after the current one. Its title names the section. |
| New bibliography slide |  | Add a slide with the list of cited entries after the current one. |
| New credits slide |  | Add a slide with the credits of all the pictures after the current one, shown beside them or not. |
| Reuse slides… |  | Insert slides from another presentation or a PowerPoint file, with their pictures, notations and citations. |
| Duplicate slide |  | Add a copy of the current slide after it. |
| Delete slide |  | Delete the current slide, or the slides selected in the slide list. |
| Talk and handout |  | Show the slide in the talk and in the handout. |
| Talk only |  | Show the slide in the talk and leave it out of the handout. |
| Handout only |  | Print the slide in the handout and skip it in the talk. |
| Draft |  | Keep the slide in the editor only, out of the talk and the handout. |
| Edit layouts and themes |  | Edit the layouts and themes that the slides share, or go back to the slides. |
| New layout |  | Add a layout with a title and a text, and edit it. |
| New theme |  | Add a theme, whose fonts, colors and elements layouts can share, and edit it. |
| Delete layout or theme |  | Delete the layout or theme being edited. The content of its slides stays. |
| Apply layouts… |  | Use the layouts and themes of a layout file (.dkl) or of another presentation. The content of the slides stays. |
| Save layouts… |  | Save the layouts and themes as a layout file (.dkl), to use in other presentations. |

### Table

| Command | Keys | What it does |
|---|---|---|
| Table |  | Insert a table of three rows and three columns. |
| Insert row above |  | Insert a row above the current one. |
| Insert row below |  | Insert a row below the current one. |
| Insert column left |  | Insert a column to the left of the current one. |
| Insert column right |  | Insert a column to the right of the current one. |
| Delete row |  | Delete the current row. |
| Delete column |  | Delete the current column. |
| Merge right |  | Merge the current cell with the one on its right. |
| Merge down |  | Merge the current cell with the one below. |
| Split cell |  | Split the current merged cell into its original cells. |

### Arrange

| Command | Keys | What it does |
|---|---|---|
| Bring to front | `Ctrl+Shift+]` | Move the selected elements in front of all others. |
| Bring forward | `Ctrl+]` | Move the selected elements one step forward. |
| Send backward | `Ctrl+[` | Move the selected elements one step backward. |
| Send to back | `Ctrl+Shift+[` | Move the selected elements behind all others. |
| Group | `Ctrl+G` | Group the selected elements, to move and resize them together. |
| Ungroup | `Ctrl+Shift+G` | Split the selected group into its elements. |
| Align left |  | Align the left edges of the selected elements. A single element aligns to the slide. |
| Align center |  | Align the horizontal centers of the selected elements. |
| Align right |  | Align the right edges of the selected elements. |
| Align top |  | Align the top edges of the selected elements. |
| Align middle |  | Align the vertical centers of the selected elements. |
| Align bottom |  | Align the bottom edges of the selected elements. |
| Distribute horizontally |  | Space the selected elements evenly from left to right. |
| Distribute vertically |  | Space the selected elements evenly from top to bottom. |
| Align to slide |  | Align and distribute relative to the slide instead of the selected elements. |
| Rotate right 90° |  | Rotate the selected elements 90° clockwise. |
| Rotate left 90° |  | Rotate the selected elements 90° counterclockwise. |
| Flip horizontal |  | Flip the selected elements left to right. |
| Flip vertical |  | Flip the selected elements top to bottom. |
| Edit points |  | Move, add and delete the points of the selected path. |
| Appear on next click | `Ctrl+Shift+A` | Hide the selected elements at first and show them at the next click. |
| Lock |  | Lock the selected elements, so that they cannot be moved, resized or rotated on the slide. |
| Hide |  | Hide the selected elements. Show them again from the list of elements. |

### Macros

| Command | Keys | What it does |
|---|---|---|
| New macro… |  | Create a macro from a commented starter or an example. |
| Open macros folder |  | Open your macros folder in the file manager, to edit the macros in your own editor. |
| Stop macro |  | Stop the running macro and undo its changes. |
| Macros panel |  | Show or hide the list of macros, the output of the running one, and the Python used. |
| Python interpreter… |  | Choose the Python that runs the macros. |

### View

| Command | Keys | What it does |
|---|---|---|
| Slides |  | Show or hide the slide list. |
| Speaker notes |  | Show or hide the speaker notes of the slide. |
| Properties |  | Show or hide the properties of the selection. |
| Go to properties | `F4` | Show the properties of the selection and move the keyboard there, or back to the text. |
| Source | `Ctrl+Alt+S` | Show or hide the source of the presentation (presentation.toml). |
| Changes and comments |  | Show or hide the list of tracked changes and comments. |
| Versions |  | Show or hide the versions of the presentation, to save, compare or restore one. |
| Problems |  | Show or hide the errors and warnings about the presentation. |
| Snap to guides |  | Snap dragged elements to the edges and centers of the slide and of other elements. Hold Alt to move freely. |
| Grid |  | Show a 20-point grid on the slide and snap to it. |
| Show next click | `Ctrl+Shift+PageDown` | Show the slide after its next click and play its builds. |
| Show previous click | `Ctrl+Shift+PageUp` | Show the slide before its last click. |
| Next panel | `F6` | Move the keyboard to the next panel. Escape goes back to the text. |
| Previous panel | `Shift+F6` | Move the keyboard to the previous panel. Escape goes back to the text. |
| Zoom in | `Ctrl++` | Show the page or the slide larger. |
| Zoom out | `Ctrl+-` | Show the page or the slide smaller. |
| Actual size | `Ctrl+0` | Show the page or the slide at its printed size. |

### Help

| Command | Keys | What it does |
|---|---|---|
| Keyboard shortcuts | `F1` | Show the keyboard shortcuts. |
| Copy diagnostics |  | Copy what is needed to report a problem: versions, system, last errors. No text of the presentation is included. |
| Save diagnostics… |  | Save one file to send, with the diagnostics, the logs and the crash reports. No text of the presentation is included. |
| Record problem |  | Record everything decker does. Make the problem happen, then choose this command again and save the file to send. |
| Debug mode |  | Write a detailed log of everything decker does, until you turn it off. No text of the presentation is included. |
| Debug panel | `F8` | Show the keyboard focus, the last keys and the last calls. Needs the debug mode. |
| Web inspector |  | Open the developer tools of this window. Needs the debug mode. |

## decker Talk

These keys work in the window of the speaker and in that of the audience, so a clicker works too.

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

The keys of the bibliography. The window of the notations has only
**Undo, redo**, **Help** and **Close window**.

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
| `Ctrl+Enter` | Save form |
| `F1` | Help |
| `Ctrl+W` | Close window |
