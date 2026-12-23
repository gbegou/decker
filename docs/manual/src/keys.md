<!-- Written by kit/apps/manual/keys.mjs from the command tables of the apps. Do not edit it:
     run `npm run manual:keys` in kit/apps. -->

# Commands and keys

Every command of the three apps, menu by menu, with its keys. In an app, **F1** shows the keys,
and **Ctrl+Shift+P** in Write and Stage finds a command by its name. On a Mac, read **⌘** for
Ctrl and **⌥** for Alt.

## decker Write

### File

| Command | Keys | What it does |
|---|---|---|
| New document… | `Ctrl+N` | Make a new document: one file, with its pictures and its versions. |
| Open… | `Ctrl+O` | Open another document. |
| Open folder… |  | Open a document or a presentation kept as a folder. |
| Import… |  | Read a LaTeX, pandoc Markdown, Typst or Word file as a new document. |
| Save | `Ctrl+S` | Write what is open to its file. |
| Save as… | `Ctrl+Shift+S` | Keep a copy of the document, as it is now, as a new file with its versions, and go on working on the copy. |
| Save as a folder… |  | Keep a copy as a folder instead of a file, to keep it with git or to edit its text by hand, and go on working on the copy. |
| Versions |  | Show or hide the versions of the document: save one, compare with one, go back to one. |
| Export as PDF… | `Ctrl+Shift+E` | Write the pages as a PDF file. |
| Export as a Typst project… |  | Write a folder with the Typst source and all it needs, that Typst alone can typeset. |
| Export as LaTeX… |  | Write a folder with the document as LaTeX, its bibliography and its pictures, for a journal or a co-author. |
| Export as a Word file… |  | Write a .docx file for co-authors who work in Word: tracked changes and comments stay tracked changes and comments. |
| Export as pandoc Markdown… |  | Write a folder with the document as Markdown for pandoc, which turns it into Word, HTML or EPUB. |
| Merge a Word file… |  | Bring in what a co-author changed in the Word file you sent them: their changes show as tracked changes to accept or reject. |
| Your name… | `Ctrl+,` | Set the name that signs your tracked changes and comments. |

### Edit

| Command | Keys | What it does |
|---|---|---|
| Undo | `Ctrl+Z` | Take back the last change. |
| Redo | `Ctrl+Shift+Z` | Do again the change that was taken back. |
| Cut | `Ctrl+X` | Remove what is selected and keep it to paste elsewhere. |
| Copy | `Ctrl+C` | Keep what is selected to paste elsewhere. |
| Paste | `Ctrl+V` | Put here what was cut or copied: from decker as it was, from Word or a web page with its headings, lists and tables, a picture as a figure. |
| Paste as plain text | `Ctrl+Shift+V` | Put here the text of the clipboard only, with no styles, a paragraph for each line. |
| Paste as Markdown |  | Paste text written as Markdown, reading its formulas, styles and headings. |
| Find and replace… | `Ctrl+F` | Look for words in the document, and put others in their place. |
| Select all | `Ctrl+A` | Select the whole document. |
| All commands… | `Ctrl+Shift+P` | Find a command by typing a few letters of its name. |

### Insert

| Command | Keys | What it does |
|---|---|---|
| Formula | `Ctrl+M` | Put a formula in the line of text, at the caret. |
| Equation | `Ctrl+Shift+M` | Add an equation on a line of its own, with a number. |
| Citation or cross-reference | `Ctrl+Shift+R` | Name a figure, a section, an acronym or a work to refer to it here. Typing @ does the same. |
| Works from a .bib file… |  | Copy the works of a bibliography file (yours, or one from a journal) here, to cite them with @. Dropping the file does the same. |
| Bibliography library |  | Open your bibliography in decker Library, to cite in this document. |
| Notation library |  | Open your notations in decker Library. |
| Footnote | `Ctrl+Alt+F` | Add a note at the caret; it is printed at the foot of the page. |
| Figure… |  | Add a figure: a picture with a caption and a number. |
| Drawing |  | Add a figure that is a drawing, and draw it: text boxes, shapes, arrows, pictures and formulas. |
| Edit the drawing |  | Draw in the drawing of the selected figure (or double-click the figure). |
| Table |  | Add a table of three rows and three columns. |
| Code listing |  | Add a block of code, printed as it is typed. |
| Raw Typst |  | Add a block of Typst markup, printed as Typst reads it, with what the LaTeX export writes instead. |
| Page break | `Ctrl+Enter` | Start a new page here: what follows is printed on the next page. |
| Appendix |  | Add the title of an appendix here. This section and those after it are lettered: Appendix A, B… |
| Table of contents |  | Add the table of contents here: the sections, with their pages. |
| List of figures |  | Add the list of the figures here, with their captions and pages. |
| List of tables |  | Add the list of the tables here, with their captions and pages. |
| Index |  | Add the index here: the entries marked in the text, with their pages. |
| Index entry | `Ctrl+Alt+X` | Mark this place for the index, under the selected words or an entry written in its panel. |
| List of symbols |  | Add the list of the notations of the document here. |
| List of acronyms |  | Add the list of the acronyms of the document here, with what they stand for. |
| New work… |  | Add a work to the bibliography. |
| New notation… |  | Add a notation or an acronym to the notations of the document. |

### Format

| Command | Keys | What it does |
|---|---|---|
| Paragraph | `Ctrl+Alt+0` | Make the title or the list item of the caret an ordinary paragraph. |
| Heading 1 | `Ctrl+Alt+1` | Make the paragraph of the caret a section title. |
| Heading 2 | `Ctrl+Alt+2` | Make the paragraph of the caret a subsection title. |
| Heading 3 | `Ctrl+Alt+3` | Make the paragraph of the caret a subsubsection title. |
| Bulleted list | `Ctrl+Shift+L` | Make the paragraphs selected the items of a list; Tab puts an item a level deeper. |
| Numbered list | `Ctrl+Shift+O` | Make the paragraphs selected the numbered items of a list. |
| Bold | `Ctrl+B` | Make the selected text bold, or type in bold. |
| Italic | `Ctrl+I` | Make the selected text italic, or type in italic. |
| Underline | `Ctrl+U` | Underline the selected text. |
| Strikethrough | `Ctrl+Shift+X` | Strike the selected text through. |
| Code | `Ctrl+E` | Show the selected text as computer code. |
| Superscript | `Ctrl+Shift++` | Raise the selected text above the line, as in x². Again to put it back on the line. |
| Subscript | `Ctrl+=` | Lower the selected text below the line, as in H₂O. Again to put it back on the line. |
| Small capitals | `Ctrl+Shift+K` | Set the selected text in small capitals. |
| Highlight | `Ctrl+Shift+H` | Mark the selected text in yellow, as with a marker pen; again to take the mark away. |
| Text colour… |  | Give the selected text a colour of its own. |
| Link… | `Ctrl+K` | Make the selected words a link to an address, or change or remove the link the caret is in. |
| Open the link |  | Open the address of the link the caret is in, in the browser or the mail program. |
| Remove the link |  | Keep the words of the link the caret is in, without the link. |
| Character style… |  | Give the selected text a character style of the document by its name (Keyword, Species). |
| Remove the character style |  | Take the character style of one's own away from the selected text. |
| Clear formatting | `Ctrl+\` | Remove bold, italic, colour and the like from the selected text. |

### Table

| Command | Keys | What it does |
|---|---|---|
| Table |  | Add a table of three rows and three columns. |
| Row above |  | Add a row above the one the caret is in. |
| Row below |  | Add a row below the one the caret is in. |
| Column to the left |  | Add a column to the left of the one the caret is in. |
| Column to the right |  | Add a column to the right of the one the caret is in. |
| Remove the row |  | Remove the row the caret is in. |
| Remove the column |  | Remove the column the caret is in. |
| Merge with the cell on the right |  | Join the cell the caret is in with the one on its right. |
| Merge with the cell below |  | Join the cell the caret is in with the one below. |
| Split the merged cell |  | Make separate cells again of the merged cell the caret is in. |

### Review

| Command | Keys | What it does |
|---|---|---|
| Track changes | `Ctrl+Shift+T` | Record what is typed and deleted from now on, to accept or reject later. |
| Comment… | `Ctrl+Alt+M` | Write a comment about the selected text. |
| Accept all changes |  | Make every tracked change of the document final. |
| Reject all changes |  | Take back every tracked change of the document. |
| Next misspelt word | `F7` | Move the caret to the next misspelt word. |
| Previous misspelt word | `Shift+F7` | Move the caret to the previous misspelt word. |
| Check spelling |  | Underline misspelt words in red, or stop doing so. The choice is kept for the next time. |
| Language of selection… |  | Say which language the selected words are in, so that they are checked and hyphenated as that language. |
| Language of paragraph… |  | Say which language the whole paragraph is in, when it is not the language of the document. |

### View

| Command | Keys | What it does |
|---|---|---|
| Outline |  | Show or hide the list of sections. |
| Source | `Ctrl+Alt+S` | Show or hide the document as source, beside the pages. |
| Properties |  | Show or hide the panel of what is selected. |
| Go to properties | `F4` | Show the panel of what is selected and give it the keyboard; again, give the keyboard back to the page. |
| Document and layout |  | Show or hide the title, the authors and the layout of the document. |
| Changes and comments |  | Show or hide the list of tracked changes and comments. |
| Bibliography |  | Open the bibliography manager in its own window (or bring it forward): add, edit, import and cite works. Its Dock button puts it beside the pages, where this command shows and hides it. |
| Notations |  | Open the notation manager in its own window (or bring it forward): add, edit, rename, insert and import notations and acronyms. Its Dock button puts it beside the pages, where this command shows and hides it. |
| Versions |  | Show or hide the versions of the document: save one, compare with one, go back to one. |
| Remarks |  | Show or hide what decker has to say about what is open. |
| Go to the next panel | `F6` | Take the keyboard to the next panel of the window; Escape brings it back to the text. |
| Go to the previous panel | `Shift+F6` | Take the keyboard to the panel before; Escape brings it back to the text. |
| Zoom in | `Ctrl++` | Show the page or the slide larger. |
| Zoom out | `Ctrl+-` | Show the page or the slide smaller. |
| Actual size | `Ctrl+0` | Show the page or the slide at its real size. |

### Macros

| Command | Keys | What it does |
|---|---|---|
| New macro… |  | Make a macro file from a commented starter or an example, and show it in the list. |
| Open macros folder |  | Show your macros folder in the file manager, to edit the macros with your own editor. |
| Stop macro |  | Stop the running macro; the document goes back to how it was before the macro started. |
| Macros panel |  | Show or hide the list of macros, what the running one prints, and the Python decker uses. |
| Python for macros… |  | Show which Python runs the macros, and choose another one. |

### Help

| Command | Keys | What it does |
|---|---|---|
| Keyboard shortcuts | `F1` | Show the page of keyboard shortcuts. |
| Copy diagnostics |  | Put on the clipboard what is needed to report a problem: versions, system, the last errors. No text of the document. |
| Save a diagnostics file… |  | Write one file to send: the diagnostics, the logs and the reports of failures. No text of the document. |
| Record a problem |  | Write everything decker does from now on; make the problem happen, then choose this again and save the file to send. |
| Debug mode |  | Write everything decker does in a detailed log, until switched off. No text of the document. |
| Debug panel | `F8` | Show what has the keyboard, the last keys and the last calls (in debug mode). |
| Web inspector |  | Open the developer tools of this window (in debug mode). |

## decker Stage

### File

| Command | Keys | What it does |
|---|---|---|
| New presentation… | `Ctrl+N` | Make a new presentation: one file, with its pictures and its versions. |
| New presentation from layouts… |  | Make a new presentation with the look of a file of layouts (.dkl), or of any other presentation. |
| Open… | `Ctrl+O` | Open another presentation. |
| Open folder… |  | Open a document or a presentation kept as a folder. |
| Import PowerPoint… |  | Read a PowerPoint file (.pptx) as a new presentation. |
| Save | `Ctrl+S` | Write what is open to its file. |
| Save as… | `Ctrl+Shift+S` | Keep a copy of the document, as it is now, as a new file with its versions, and go on working on the copy. |
| Save as a folder… |  | Keep a copy as a folder instead of a file, to keep it with git or to edit its text by hand, and go on working on the copy. |
| Export the handout as PDF (one page per slide)… | `Ctrl+Shift+E` | Write a PDF of the slides of the handout, one page a slide, every build shown. |
| Export the talk as PDF (one page per click)… |  | Write a PDF of the slides of the talk, one page a click, the builds played: to present from a PDF viewer. |
| Export everything as PDF, drafts too… |  | Write a PDF of every slide, drafts too, one page a slide, numbered as in the editor: to proofread. |
| Export the speaker's notes as PDF… |  | Write a PDF to print: each slide of the talk with its notes under it. |
| Export as PowerPoint… |  | Write a .pptx file, with its builds and transitions, for those who work in PowerPoint. |
| Export the slides as pictures (PNG)… |  | Write a folder with a picture of each slide of the handout, for a web page or another program. |
| Export the slides as drawings (SVG)… |  | Write a folder with a drawing of each slide of the handout, sharp at any size. |
| Export as a Typst project… |  | Write a folder with the Typst source and all it needs, that Typst alone can typeset. |
| Present with decker Talk | `F5` | Present from the first slide with decker Talk: your notes and the time on your screen, the slides on the projector, the edits not yet saved included (F5). |
| Present from this slide | `Shift+F5` | Present with decker Talk from the slide shown (Shift+F5). |
| Present in this window | `Ctrl+Enter` | Show the slides on the whole window, from the slide shown; a click or an arrow goes on, Escape leaves. |
| Your name… | `Ctrl+,` | Set the name that signs your tracked changes and comments. |

### Edit

| Command | Keys | What it does |
|---|---|---|
| Undo | `Ctrl+Z` | Take back the last change. |
| Redo | `Ctrl+Shift+Z` | Do again the change that was taken back. |
| Repeat | `Ctrl+Y` | Do the last insert or arrangement again: after Duplicate, it makes another copy further on. |
| Cut | `Ctrl+X` | Remove what is selected and keep it to paste elsewhere. |
| Copy | `Ctrl+C` | Keep what is selected to paste elsewhere. |
| Paste | `Ctrl+V` | Put here what was cut or copied: from decker as it was, from Word or a web page with its headings, lists and tables, a picture as a figure. |
| Duplicate | `Ctrl+D` | Copy what is selected (elements or slides) next to itself. |
| Delete |  | Delete the elements or the slides selected. |
| Copy style | `Ctrl+Alt+C` | Remember the look of the element selected (fill, outline, text alignment, size and font), to give it to others. |
| Paste style | `Ctrl+Alt+V` | Give the elements selected the look copied with Copy style. |
| Select all | `Ctrl+A` | Select every element of the slide shown. |
| Select all of this kind |  | Select every element of the slide of the kind of the one selected: all the pictures, all the formulas. |
| All commands… | `Ctrl+Shift+P` | Find a command by typing a few letters of its name. |

### Insert

| Command | Keys | What it does |
|---|---|---|
| Text box | `Ctrl+Shift+T` | Add a box of text to the slide, and type in it. |
| Picture… |  | Add a picture to the slide: it is copied into the presentation's folder. |
| Video… |  | Add a video or an animated picture (GIF) to the slide: it is copied into the presentation's folder, and plays when presenting. |
| Table |  | Add a table of three rows and three columns to the slide. |
| Formula | `Ctrl+M` | Put a formula in the text being typed or, when none is, on the slide in a box of its own. It is written in Typst's math. |
| Citation or cross-reference | `Ctrl+Shift+R` | Name a figure, a section, an acronym or a work to refer to it here. Typing @ does the same. |
| Works from a .bib file… |  | Copy the works of a bibliography file (yours, or one from a journal) here, to cite them with @. Dropping the file does the same. |
| Bibliography library |  | Open your bibliography in decker Library, to cite in this document. |
| Notation library |  | Open your notations in decker Library. |
| Rectangle |  | Add a rectangle to the slide. |
| Ellipse |  | Add an ellipse to the slide. |
| Line |  | Add a straight line to the slide. |
| Arrow |  | Add an arrow to the slide. |
| Triangle |  | Add a triangle to the slide. |
| Diamond |  | Add a diamond, a square standing on a corner, to the slide. |
| Pentagon |  | Add a pentagon to the slide. |
| Hexagon |  | Add a hexagon to the slide. |
| Star |  | Add a star of five points to the slide. |
| Callout |  | Add a speech bubble to the slide, to type a comment in. |
| Block arrow |  | Add a broad arrow pointing right, which can hold text. |
| Freehand line |  | Draw a line by hand; it is made smooth. Come back to its start to close it. |
| Curve, point by point |  | Click to put corners, drag to put curves; Enter ends the curve, a click on its first point closes it. |
| Typst drawing |  | Add an element drawn by Typst code, started with a CeTZ drawing to change. |
| Plot |  | Add a plot drawn by Typst code with cetz-plot, started with two curves to change. |
| Code listing |  | Add a listing of code, coloured by its language, written as Typst code. |
| Plan |  | Add the plan of the sections, the slide's own section stressed. |
| References |  | Add the list of the works the presentation cites. |
| Slide number |  | Put the slide number on the layout of the slide shown: every slide of that layout shows its number. |
| Date |  | Put the date of the presentation on the layout of the slide shown. |
| Footer |  | Put a footer with the title of the presentation on the layout of the slide shown; change its words in the layout. |

### Format

| Command | Keys | What it does |
|---|---|---|
| Bold | `Ctrl+B` | Make the selected text bold, or type in bold. |
| Italic | `Ctrl+I` | Make the selected text italic, or type in italic. |
| Underline | `Ctrl+U` | Underline the selected text. |
| Strikethrough | `Ctrl+Shift+X` | Strike the selected text through. |
| Code | `Ctrl+E` | Show the selected text as computer code. |
| Superscript | `Ctrl+Shift++` | Raise the selected text above the line, as in x². Again to put it back on the line. |
| Subscript | `Ctrl+=` | Lower the selected text below the line, as in H₂O. Again to put it back on the line. |
| Small capitals | `Ctrl+Shift+K` | Set the selected text in small capitals. |
| Highlight | `Ctrl+Shift+H` | Mark the selected text in yellow, as with a marker pen; again to take the mark away. |
| Text colour… |  | Give the selected text a colour of its own. |
| Link… | `Ctrl+K` | Make the selected words a link to an address, or change or remove the link the caret is in. |
| Open the link |  | Open the address of the link the caret is in, in the browser or the mail program. |
| Remove the link |  | Keep the words of the link the caret is in, without the link. |
| Clear formatting | `Ctrl+\` | Remove bold, italic, colour and the like from the selected text. |
| Language of selection… |  | Say which language the selected words are in, so that they are checked and hyphenated as that language. |
| Language of text box… |  | Say which language every text of the selected box is in, when it is not the language of the presentation. |
| Language of presentation… |  | Say which language the presentation is in: its dictionary, its hyphenation and its quotes follow it. |
| Check spelling |  | Underline misspelt words in red, or stop doing so. The choice is kept for the next time. |
| Next misspelt word | `F7` | Move the caret to the next misspelt word. |
| Previous misspelt word | `Shift+F7` | Move the caret to the previous misspelt word. |

### Slide

| Command | Keys | What it does |
|---|---|---|
| New slide | `Ctrl+Shift+N` | Add a slide after the one shown, with its layout (after a title slide, with that of an ordinary slide), and type its title. |
| New plan slide |  | Add a slide titled Outline with the plan of the sections, after the slide shown. |
| New section |  | Add a slide that starts a section, after the slide shown; its title, which you type, names the section. |
| New references slide |  | Add a slide titled References with the list of the works cited, after the slide shown. |
| Slides from another presentation… |  | Choose slides of another presentation, or of a PowerPoint file, and put them after this one with their pictures, notations and references. |
| Duplicate the slide |  | Copy the slide shown, after itself. |
| Delete the slide |  | Delete the slide shown, or the slides chosen in the sorter. |
| Talk and handout |  | Show the slide in the talk and in the handout. |
| Talk only |  | Show the slide when presenting, leave it out of the handout. |
| Handout only |  | Print the slide in the handout, skip it when presenting. |
| Draft |  | Keep the slide in the editor only: out of the talk and the handout. |
| Edit layouts and themes |  | Edit on the canvas what the slides share: the layouts and the themes, their elements, fonts and colours; again to go back to the slides. |
| New layout |  | Add a layout, with a title and a text, and edit it. |
| New theme |  | Add a theme, for layouts to share its fonts, colours and elements, and edit it. |
| Delete this layout or theme |  | Remove the layout or the theme being edited; the slides keep what they hold. |
| Take layouts from a file… |  | Give this presentation the layouts and themes of a file of layouts (.dkl), or of another presentation; the slides keep what they hold. |
| Save layouts as a file… |  | Keep the layouts and themes of this presentation as a file (.dkl), for your other presentations and your colleagues. |

### Table

| Command | Keys | What it does |
|---|---|---|
| Table |  | Add a table of three rows and three columns to the slide. |
| Row above |  | Add a row above the one the caret is in. |
| Row below |  | Add a row below the one the caret is in. |
| Column to the left |  | Add a column to the left of the one the caret is in. |
| Column to the right |  | Add a column to the right of the one the caret is in. |
| Remove the row |  | Remove the row the caret is in. |
| Remove the column |  | Remove the column the caret is in. |
| Merge with the cell on the right |  | Join the cell the caret is in with the one on its right. |
| Merge with the cell below |  | Join the cell the caret is in with the one below. |
| Split the merged cell |  | Make separate cells again of the merged cell the caret is in. |

### Arrange

| Command | Keys | What it does |
|---|---|---|
| Bring to front | `Ctrl+Shift+]` | Put the elements selected in front of all the others. |
| Bring forward | `Ctrl+]` | Put the elements selected one step nearer the front. |
| Send backward | `Ctrl+[` | Put the elements selected one step nearer the back. |
| Send to back | `Ctrl+Shift+[` | Put the elements selected behind all the others. |
| Group | `Ctrl+G` | Make the elements selected one group, moved and resized together. |
| Ungroup | `Ctrl+Shift+G` | Make the elements of the group selected elements of the slide again. |
| Align left sides |  | Line up the left sides of the elements selected (of one element: with the slide). |
| Align centres |  | Line up the middles of the elements selected, across. |
| Align right sides |  | Line up the right sides of the elements selected. |
| Align tops |  | Line up the top sides of the elements selected. |
| Align middles |  | Line up the middles of the elements selected, down. |
| Align bottoms |  | Line up the bottom sides of the elements selected. |
| Spread across |  | Put equal gaps between the elements selected, left to right (across the slide when aligning to it). |
| Spread down |  | Put equal gaps between the elements selected, top to bottom (down the slide when aligning to it). |
| Align to the slide |  | When on, aligning and spreading go by the sides of the slide rather than by the elements selected. |
| Turn right 90° |  | Turn the elements selected a quarter clockwise. |
| Turn left 90° |  | Turn the elements selected a quarter anticlockwise. |
| Mirror left to right |  | Mirror the elements selected left to right; several change places too. |
| Mirror top to bottom |  | Mirror the elements selected top to bottom. |
| Edit points |  | Move, add and remove the points of the path selected, and bend it with their handles. Double-click the line for a new point. |
| Appear at the next click | `Ctrl+Shift+A` | Hide what is selected when the slide comes in, and show it at one more click (a build). |
| Locked |  | Keep the elements selected where they are: they cannot be dragged, nudged or turned; their panel still changes them. |
| Hide |  | Leave the elements selected out of the slide; the list of the slide's elements shows them again. |

### Macros

| Command | Keys | What it does |
|---|---|---|
| New macro… |  | Make a macro file from a commented starter or an example, and show it in the list. |
| Open macros folder |  | Show your macros folder in the file manager, to edit the macros with your own editor. |
| Stop macro |  | Stop the running macro; the document goes back to how it was before the macro started. |
| Macros panel |  | Show or hide the list of macros, what the running one prints, and the Python decker uses. |
| Python for macros… |  | Show which Python runs the macros, and choose another one. |

### View

| Command | Keys | What it does |
|---|---|---|
| Slides |  | Show or hide the strip of slides. |
| Notes |  | Show or hide the speaker's notes of the slide. |
| Properties |  | Show or hide the panel of what is selected. |
| Go to properties | `F4` | Show the panel of what is selected and give it the keyboard; again, give the keyboard back to the page. |
| Source | `Ctrl+Alt+S` | Show or hide the presentation as its file, presentation.toml, beside the slide. |
| Changes and comments |  | Show or hide the list of tracked changes and comments. |
| Remarks |  | Show or hide what decker has to say about what is open. |
| Snap to guides |  | Draw what is dragged to the sides and middles of the slide and of the other elements (Alt frees one drag). |
| Grid |  | Show a grid of 20-point squares on the slide, and snap to it. |
| Next click on the canvas | `Ctrl+Shift+PageDown` | Show the slide as it is after its next click, on the canvas; its builds play. |
| Previous click on the canvas | `Ctrl+Shift+PageUp` | Show the slide as it is a click before, then with everything on it. |
| Go to the next panel | `F6` | Take the keyboard to the next panel of the window; Escape brings it back to the text. |
| Go to the previous panel | `Shift+F6` | Take the keyboard to the panel before; Escape brings it back to the text. |
| Zoom in | `Ctrl++` | Show the page or the slide larger. |
| Zoom out | `Ctrl+-` | Show the page or the slide smaller. |
| Actual size | `Ctrl+0` | Show the page or the slide at its real size. |

### Help

| Command | Keys | What it does |
|---|---|---|
| Keyboard shortcuts | `F1` | Show the page of keyboard shortcuts. |
| Copy diagnostics |  | Put on the clipboard what is needed to report a problem: versions, system, the last errors. No text of the document. |
| Save a diagnostics file… |  | Write one file to send: the diagnostics, the logs and the reports of failures. No text of the document. |
| Record a problem |  | Write everything decker does from now on; make the problem happen, then choose this again and save the file to send. |
| Debug mode |  | Write everything decker does in a detailed log, until switched off. No text of the document. |
| Debug panel | `F8` | Show what has the keyboard, the last keys and the last calls (in debug mode). |
| Web inspector |  | Open the developer tools of this window (in debug mode). |

## decker Talk

These keys work in the window of the speaker and in that of the audience, so a clicker works too.

| Keys | What they do |
|---|---|
| → ↓ Space Page Down Enter | Next |
| ← ↑ Page Up Backspace | Back |
| Home / End | First slide, last slide |
| 12 Enter | Go to the slide of that number |
| R | Back to where I was |
| Tab, O | Overview |
| B, . | Black |
| W, , | White |
| F | Freeze |
| L | Laser |
| P, D | Pen |
| H | Highlighter |
| E | Eraser |
| C | Clear |
| T | Start or pause |
| S | Swap screens |
| V | Presenter view |
| Escape | Put the tool down; with none in hand, end the talk |
