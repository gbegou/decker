# Audit of the wording, December 2026: every text, before and after

Made by a script from the words table before and after [the audit](2026-12-wording.md); only the texts that changed
are listed. Of the 1679 texts of the table, 930 were rewritten, 47 are new and 702 stayed as they were; 8 were removed.
Outside the table, 554 messages and texts were rewritten.

## All programs: editing

| Name | Before | After |
|---|---|---|
| `strike.help` | Strike the selected text through. | Draw a line through the selected text. |
| `code.help` | Show the selected text as computer code. | Set the selected text in the font of computer code. |
| `clearStyle.help` | Remove bold, italic, colour and the like from the selected text. | Remove bold, italic, color and other formatting from the selected text. |
| `superscript.help` | Raise the selected text above the line, as in x². Again to put it back on the line. | Raise the selected text, as in x². |
| `subscript.help` | Lower the selected text below the line, as in H₂O. Again to put it back on the line. | Lower the selected text, as in H₂O. |
| `smallCaps` | Small capitals | Small caps |
| `smallCaps.help` | Set the selected text in small capitals. | Set the selected text in small caps. |
| `highlight.help` | Mark the selected text in yellow, as with a marker pen; again to take the mark away. | Highlight the selected text in yellow, or remove the highlight. |
| `textColor` | Text colour… | Text color… |
| `textColor.help` | Give the selected text a colour of its own. | Choose the color of the selected text. |
| `link.help` | Make the selected words a link to an address, or change or remove the link the caret is in. | Link the selected text to an address, or edit the link at the cursor. |
| `openLink` | Open the link | Open link |
| `openLink.help` | Open the address of the link the caret is in, in the browser or the mail program. | Open the link at the cursor in the browser or the mail program. |
| `removeLink` | Remove the link | Remove link |
| `removeLink.help` | Keep the words of the link the caret is in, without the link. | Remove the link at the cursor and keep its text. |
| `charStyle.help` | Give the selected text a character style of the document by its name (Keyword, Species). | Give the selected text a character style of the document (Keyword, Species). |
| `clearCharStyle` | Remove the character style | Remove character style |
| `clearCharStyle.help` | Take the character style of one's own away from the selected text. | Remove the character style from the selected text. |
| `undo.help` | Take back the last change. | Undo the last change. |
| `redo.help` | Do again the change that was taken back. | Redo the change last undone. |
| `save.help` | Write what is open to its file. | Save the open file. |
| `exportPdf.help` | Write the pages as a PDF file. | Save the pages as a PDF file. |
| `exportTypst` | Export as a Typst project… | Export as Typst project… |
| `exportTypst.help` | Write a folder with the Typst source and all it needs, that Typst alone can typeset. | Save a folder with the Typst source and its files, ready to compile with Typst alone. |
| `exportLatex.help` | Write a folder with the document as LaTeX, its bibliography and its pictures, for a journal or a co-author. | Save a folder with the LaTeX source, the bibliography and the pictures, for a journal or a co-author. |
| `exportWord` | Export as a Word file… | Export as Word… |
| `exportWord.help` | Write a .docx file for co-authors who work in Word: tracked changes and comments stay tracked changes and comments. | Save a .docx file. Tracked changes and comments stay tracked changes and comments. |
| `exportPandoc.help` | Write a folder with the document as Markdown for pandoc, which turns it into Word, HTML or EPUB. | Save a folder with Markdown for pandoc, which converts it to Word, HTML or EPUB. |
| `mergeWord` | Merge a Word file… | Merge Word file… |
| `mergeWord.help` | Bring in what a co-author changed in the Word file you sent them: their changes show as tracked changes to accept or reject. | Bring in a co-author's edits of the Word file you exported, as tracked changes. |
| `cut.help` | Remove what is selected and keep it to paste elsewhere. | Move the selection to the clipboard. |
| `copy.help` | Keep what is selected to paste elsewhere. | Copy the selection to the clipboard. |
| `paste.help` | Put here what was cut or copied: from decker as it was, from Word or a web page with its headings, lists and tables, a picture as a figure. | Insert the clipboard with its formatting: text, headings, lists, tables or pictures. |
| `pastePlain.help` | Put here the text of the clipboard only, with no styles, a paragraph for each line. | Insert the text of the clipboard without formatting. |
| `pasteSource.help` | Paste text written as Markdown, reading its formulas, styles and headings. | Insert text written in Markdown, with its formulas, styles and headings. |
| `zoomReset.help` | Show the page or the slide at its real size. | Show the page or the slide at its printed size. |
| `toggleOutline.help` | Show or hide the list of sections. | Show or hide the outline of the sections. |
| `insertFormula.help` | Put a formula in the line of text, at the caret. | Insert a formula in the line, at the cursor. |
| `insertEquation.help` | Add an equation on a line of its own, with a number. | Insert a numbered equation on its own line. |
| `insertCitation.help` | Name a figure, a section, an acronym or a work to refer to it here. Typing @ does the same. | Cite an entry of the bibliography, or refer to a figure, an equation or a section. Typing @ does the same. |
| `addBibEntries` | Works from a .bib file… | Entries from .bib file… |
| `addBibEntries.help` | Copy the works of a bibliography file (yours, or one from a journal) here, to cite them with @. Dropping the file does the same. | Add the entries of a .bib file to the bibliography, to cite them with @. You can also drop the file on the window. |
| `insertNote.help` | Add a note at the caret; it is printed at the foot of the page. | Insert a footnote at the cursor. |
| `insertCode.help` | Add a block of code, printed as it is typed. | Insert a block of code. |
| `insertPageBreak.help` | Start a new page here: what follows is printed on the next page. | Start a new page at the cursor. |
| `insertContents.help` | Add the table of contents here: the sections, with their pages. | Insert the list of sections with their page numbers. |
| `insertFigureList.help` | Add the list of the figures here, with their captions and pages. | Insert the list of figures with their captions and page numbers. |
| `insertTableList.help` | Add the list of the tables here, with their captions and pages. | Insert the list of tables with their captions and page numbers. |
| `insertIndex.help` | Add the index here: the entries marked in the text, with their pages. | Insert the index: the marked entries with their page numbers. |
| `insertIndexEntry.help` | Mark this place for the index, under the selected words or an entry written in its panel. | Mark the selected text for the index. |
| `insertSymbolList.help` | Add the list of the notations of the document here. | Insert the list of the notations used in the document. |
| `insertAcronymList.help` | Add the list of the acronyms of the document here, with what they stand for. | Insert the list of acronyms with their long forms. |
| `insertRaw.help` | Add a block of Typst markup, printed as Typst reads it, with what the LaTeX export writes instead. | Insert a block of Typst markup, and what the LaTeX export writes in its place. |
| `heading1.help` | Make the paragraph of the caret a section title. | Make the current paragraph a section heading. |
| `heading2.help` | Make the paragraph of the caret a subsection title. | Make the current paragraph a subsection heading. |
| `heading3.help` | Make the paragraph of the caret a subsubsection title. | Make the current paragraph a subsubsection heading. |
| `bulletList.help` | Make the paragraphs selected the items of a list; Tab puts an item a level deeper. | Make the selected paragraphs a bulleted list. Tab moves an item one level down. |
| `numberList.help` | Make the paragraphs selected the numbered items of a list. | Make the selected paragraphs a numbered list. Tab moves an item one level down. |
| `insertAppendix.help` | Add the title of an appendix here. This section and those after it are lettered: Appendix A, B… | Start an appendix at the cursor. This section and those after it are lettered: Appendix A, B… |
| `paragraph.help` | Make the title or the list item of the caret an ordinary paragraph. | Make the current heading or list item an ordinary paragraph. |
| `insertFigure.help` | Add a figure: a picture with a caption and a number. | Insert a picture with a caption and a number. |
| `insertDrawing.help` | Add a figure that is a drawing, and draw it: text boxes, shapes, arrows, pictures and formulas. | Insert a figure to draw in decker, with text boxes, shapes, arrows, pictures and formulas. |
| `editDrawing` | Edit the drawing | Edit drawing |
| `editDrawing.help` | Draw in the drawing of the selected figure (or double-click the figure). | Edit the drawing of the selected figure. Double-clicking the figure does the same. |
| `closeDrawing` | Done | Close drawing |
| `closeDrawing.help` | Save the drawing and go back to the text: the figure shows it. | Save the drawing and go back to the document. |
| `insertTable.inMenu` | (new) | Insert table |
| `insertTable.help` | Add a table of three rows and three columns. | Insert a table of three rows and three columns. |
| `rowAbove` | Row above | Insert row above |
| `rowAbove.help` | Add a row above the one the caret is in. | Insert a row above the current one. |
| `rowBelow` | Row below | Insert row below |
| `rowBelow.help` | Add a row below the one the caret is in. | Insert a row below the current one. |
| `columnLeft` | Column to the left | Insert column left |
| `columnLeft.help` | Add a column to the left of the one the caret is in. | Insert a column to the left of the current one. |
| `columnRight` | Column to the right | Insert column right |
| `columnRight.help` | Add a column to the right of the one the caret is in. | Insert a column to the right of the current one. |
| `removeRow` | Remove the row | Delete row |
| `removeRow.help` | Remove the row the caret is in. | Delete the current row. |
| `removeColumn` | Remove the column | Delete column |
| `removeColumn.help` | Remove the column the caret is in. | Delete the current column. |
| `trackChanges.help` | Record what is typed and deleted from now on, to accept or reject later. | Record insertions and deletions, to accept or reject later. |
| `acceptAll.help` | Make every tracked change of the document final. | Accept every tracked change of the document. |
| `rejectAll.help` | Take back every tracked change of the document. | Reject every tracked change of the document. |
| `addComment` | Comment… | Add comment… |
| `addComment.help` | Write a comment about the selected text. | Comment on the selected text. |
| `toggleVersions.help` | Show or hide the versions of the document: save one, compare with one, go back to one. | Show or hide the versions of the document, to save, compare or restore one. |
| `toggleInspector.help` | Show or hide the panel of what is selected. | Show or hide the properties of the selection. |
| `nextPane` | Go to the next panel | Next panel |
| `nextPane.help` | Take the keyboard to the next panel of the window; Escape brings it back to the text. | Move the keyboard to the next panel. Escape goes back to the text. |
| `previousPane` | Go to the previous panel | Previous panel |
| `previousPane.help` | Take the keyboard to the panel before; Escape brings it back to the text. | Move the keyboard to the previous panel. Escape goes back to the text. |
| `toggleSource.help` | Show or hide the document as source, beside the pages. | Show or hide the source of the document beside the pages. |
| `saveAs.help` | Keep a copy of the document, as it is now, as a new file with its versions, and go on working on the copy. | Save a copy with its versions under another name, and continue in the copy. |
| `saveAsFolder` | Save as a folder… | Save as folder… |
| `saveAsFolder.help` | Keep a copy as a folder instead of a file, to keep it with git or to edit its text by hand, and go on working on the copy. | Save a copy as a folder, to keep it in git or edit its text by hand, and continue in the copy. |
| `openFolder.help` | Open a document or a presentation kept as a folder. | Open a document or a presentation saved as a folder. |
| `toggleProblems` | Remarks | Problems |
| `toggleProblems.help` | Show or hide what decker has to say about what is open. | Show or hide the errors and warnings about the document. |
| `importFile.help` | Read a LaTeX, pandoc Markdown, Typst or Word file as a new document. | Open a LaTeX, Markdown, Typst or Word file as a new document. |
| `newDocument.help` | Make a new document: one file, with its pictures and its versions. | Create a document. Its pictures and its versions are kept in the same file. |
| `settings.help` | Set the name that signs your tracked changes and comments. | Set the name shown on your tracked changes and comments. |
| `settings.lead` | It signs the changes you make while changes are tracked, and your comments. | Shown on your tracked changes and comments. |

## decker Write

| Name | Before | After |
|---|---|---|
| `format.link` | Link to | Link address |
| `format.linkHint` | example.org, a mail address, doi:… | example.org, name@example.org, doi:… |
| `format.color` | Colour of the text | Text color |
| `format.namedHint` | Its name, as the layout defines it | Keyword |
| `format.removeLink` | Remove the link | Remove link |
| `export.done` | Exported to | Exported to {path} |
| `merge.done` | Merged the changes of | Merged the changes from {name}. They show as tracked changes: accept or reject them. |
| `merge.problems` | What was not understood in the Word file | Parts not merged |
| `export.problems` | What could not be exported as it is | Parts not exported |
| `find.help` | Look for words in the document, and put others in their place. | Find text in the document and replace it. |
| `find.none` | Not found | No results |
| `find.titleBlock` | Also in the title or abstract | Show in title block |
| `find.titleBlock.help` | The title, the abstract or the keywords have these words too. They are changed in the panel Document and layout, which this opens. | The title, the abstract or the keywords contain these words too. Change them in Document and layout. |
| `find.previous` | The one before (Shift+Enter) | Previous (Shift+Enter) |
| `find.next` | The next one (Enter) | Next (Enter) |
| `find.matchCase` | Capitals count | Match case |
| `entries.imported` | {added} {added\|work\|works} added to the bibliography, {there} already there. Type @ in a text to cite one. | {added} {added\|entry\|entries} added to the bibliography, {there} already there. Type @ in the text to cite one. |
| `raw.typst` | Typst markup, printed as it is | Typst markup |
| `raw.latex` | What the LaTeX export writes instead (left out when empty) | LaTeX replacement |
| `index.entry` | Entry; a ! before a sub-entry | Entry |
| `index.entryHint` | tide!spring | tide!spring (! before a subentry) |
| `caption.here` | Type the caption, or Enter to go on | Caption |
| `drawing.size` | The area of the drawing | Drawing size |
| `drawing.width` | Width, in points | Width (pt) |
| `drawing.height` | Height, in points | Height (pt) |
| `drawing.how` | Double-click a box to type in it. Select an element to change it here. | Double-click a box to type in it. |
| `properties.help` | Show the panel of what is selected and give it the keyboard; again, give the keyboard back to the page. | Show the properties of the selection and move the keyboard there, or back to the text. |
| `properties.chip` | Show the properties of what the caret is in (F4). | Show properties (F4) |
| `source.title` | Source of the document | Document source |
| `fileChanged.question` | Someone else changed this file since you opened it. Saving would erase their changes. | Someone else changed this file since you opened it. Replace it with your version? |
| `fileChanged.replace` | Replace their version | Replace |
| `fileChanged.copy` | Save a copy… | Save copy… |
| `fileChanged.keep` | Keep working | Cancel |
| `help.help` | Show the page of keyboard shortcuts. | Show the keyboard shortcuts. |
| `call.failed` | The program did not answer: {reason}. Help, Copy diagnostics tells more. | decker did not answer: {reason}. Try again. If it happens again, choose Help ▸ Copy diagnostics and report the problem. |
| `news.close` | (new) | Close |
| `help.note` | The same list as the menus show. The command palette finds every command by its name. | To find any command by its name, open All commands. |
| `palette.help` | Find a command by typing a few letters of its name. | Find a command by its name. |
| `palette.hint` | What do you want to do? | Search commands |
| `palette.none` | No command has such a name. | No matching command |
| `help.contextMenu` | The menu key, or Shift+F10, opens the menu of the place of the caret: suggestions for a misspelt word, and the usual commands. | Press the menu key or Shift+F10 to open the context menu at the cursor. On a misspelled word, it lists suggestions. |
| `start.open` | Open a document… | Open… |
| `start.openFolder` | Open a folder… | Open folder… |
| `import.done` | Imported. | Imported |
| `import.problems` | What was not understood in the file | Parts not imported |
| `start.join` | Join a shared document… | Join shared document… |
| `start.joinLead` | Where is it shared? You will then be asked where to put your copy. | Enter the address of the shared document. You then choose where to save your copy. |
| `start.joinGo` | Get my copy… | Download copy… |
| `start.recent` | Opened lately | Recent |
| `start.name` | Your name, to sign changes and comments | Your name |
| `start.failed` | The document could not be opened. | Could not open the document. {why} |
| `status.laying` | Laying out pages… | Typesetting… |
| `outline.empty` | The document has no sections yet. | No sections yet. Add one with Format ▸ Heading 1. |
| `problems.title` | Remarks | Problems |
| `problems.empty` | Nothing to report. | No problems found. |
| `inspector.empty` | Select a formula, a citation, an equation or a figure to see what can be changed. A double click selects one in a line of text. | Select a formula, citation, equation or figure to see its properties. Inside a line, double-click the item. |
| `inspector.reference` | Reference | Cross-reference |
| `code.language` | Language, for the colours | Language |
| `code.source` | The code | Code |
| `theorem.kind` | Kind | Type |
| `theorem.name` | Name, printed after the number | Name |
| `figure.alt` | What the picture shows, for those who cannot see it | Alt text |
| `figure.altHint` | (new) | Describe the picture |
| `figure.width` | Width, in percent of the text | Width (% of text) |
| `figure.widthHint` | as the layout says | Auto |
| `figure.crop` | Crop, in points, cut from each edge | Crop (pt) |
| `figure.panelLabel` | Panel label, if not (a), (b)… | Panel label |
| `figure.removePanel` | Remove this panel | Remove panel |
| `figure.addPanel` | Add a panel… | Add panel… |
| `table.width` | Width of this column, in percent of the table | Column width (%) |
| `table.widthHint` | as wide as its content | Auto |
| `block.landscape` | On a landscape page | Landscape page |
| `block.wide` | Across the columns | Span all columns |
| `heading.appendix` | Starts the appendices | Start of appendices |
| `item.start` | Number the list from | Start at |
| `item.bullets` | This list has bullets; only a numbered list can start from another number. | Only a numbered list has a start number. |
| `table.align` | This column is aligned | Column alignment |
| `table.center` | Centre | Center |
| `formula.takeName` | Tab takes the notation; the arrows choose another. | Tab inserts the notation; the arrow keys choose another. |
| `formula.hint` | Enter to finish. For example: E = m c^2, sum_(i=1)^n x_i, alpha/beta. | Press Enter to finish. Examples: E = m c^2, sum_(i=1)^n x_i, alpha/beta. |
| `block.label` | Label, to refer to it | Label |
| `citation.form` | Printed as | Format |
| `citation.locator` | Where in {key} | Locator ({key}) |
| `reference.form` | Printed as | Format |
| `reference.page` | The page it is on | Page number |
| `completion.title` | What to refer to | Citations and cross-references |
| `completion.nothing` | Nothing to refer to yet: figures, equations and sections of the document, acronyms and works of the bibliography are offered here. | Nothing to cite or refer to yet. Figures, equations, sections, acronyms and bibliography entries are listed here. |
| `completion.unknown` | Nothing is called “{name}”. To cite a work that is not in the bibliography, add it first: Insert, Works from a .bib file. A space leaves the text as it is. | No match for “{name}”. To cite an entry that is not in the bibliography, add it first with Insert ▸ Entries from .bib file. Type a space to keep the text as it is. |
| `acronym.form` | Printed as | Format |
| `acronym.auto` | In full the first time, then short | Long on first use |
| `acronym.short` | Short | Short form |
| `acronym.long` | In full | Long form |
| `completion.Label` | In this document | Document |
| `completion.Unlabelled` | In this document | Document |
| `recovery.question` | decker stopped before this document was saved. Take the unsaved work back? | decker closed before this document was saved. Recover the unsaved changes? |
| `recovery.take` | Take it back | Recover |
| `recovery.drop` | Drop it | Discard |
| `outside.reloaded` | The document changed on disk and was read again. | Reloaded: the document changed on disk |
| `outside.madeAgain` | (new) | Saved again as {path} because the file was gone. If you moved it, you now have two copies. |
| `outside.reload` | Read the file again | Reload from disk |

## decker Write: Document panel (layout)

| Name | Before | After |
|---|---|---|
| `whole.inSource` | It holds more than plain words (a formula, italics): edit it in the source. | This text contains a formula or formatting. Edit it in the source. |
| `whole.authorName` | Name | Author name |
| `whole.authorEmail` | E-mail | Author email |
| `whole.institutionsHint` | Institutions, with semicolons between them | Institutions, separated by semicolons |
| `whole.addAuthor` | Add an author | Add author |
| `whole.removeAuthor` | Remove this author | Remove author |
| `whole.keywordsHint` | with commas between them | Separated by commas |
| `whole.date` | Date, as it is printed | Date |
| `whole.language` | Language of the text | Language |
| `layout.base` | Start from | Template |
| `layout.paper` | Paper | Paper size |
| `layout.oneColumn` | One | 1 |
| `layout.twoColumns` | Two | 2 |
| `layout.twoSided` | Printed on both sides | Two-sided |
| `layout.titlePage` | Title on a page of its own | Separate title page |
| `layout.size` | Size | Text size |
| `layout.justify` | Justified | Justify |
| `layout.hyphenate` | Words cut at the end of lines | Hyphenate |
| `layout.lineNumbers` | Lines numbered, for reviewers | Line numbers |
| `layout.headings` | Numbering | Headings |
| `layout.numbering` | (new) | Numbering |
| `layout.captions` | (new) | Captions and tables |
| `layout.numbered` | Sections numbered | Section numbers |
| `layout.chapters` | Chapters, for a thesis or a book | Chapter headings |
| `layout.equationsBySection` | Equations numbered within sections | Equations by section |
| `layout.figuresBySection` | Figures and tables numbered within sections | Figures and tables by section |
| `layout.marginTop` | Margin, top | Top margin |
| `layout.marginBottom` | Margin, bottom | Bottom margin |
| `layout.marginLeft` | Margin, left (inside) | Left margin (inside) |
| `layout.marginRight` | Margin, right (outside) | Right margin (outside) |
| `layout.gutter` | Gutter | Column spacing |
| `layout.leading` | Line spacing, as a multiple of the size | Line spacing (× size) |
| `layout.indent` | Indent of paragraphs | First-line indent |
| `layout.running` | Running heads and feet | Headers and footers |
| `layout.headerLeft` | Head, left | Header left |
| `layout.headerCenter` | Head, centre | Header center |
| `layout.headerRight` | Head, right | Header right |
| `layout.footerLeft` | Foot, left | Footer left |
| `layout.footerCenter` | Foot, centre | Footer center |
| `layout.footerRight` | Foot, right | Footer right |
| `layout.headingFont` | Font of titles | Heading font |
| `layout.headingSize1` | Size of section titles | Heading 1 size |
| `layout.headingSize2` | Size of subsection titles | Heading 2 size |
| `layout.headingSize3` | Size of subsubsection titles | Heading 3 size |
| `layout.headingBold` | Titles in bold | Bold headings |
| `layout.headingAbove` | Space above titles | Space above headings |
| `layout.headingBelow` | Space below titles | Space below headings |
| `layout.headingNumbering` | Numbering of sections | Section number format |
| `layout.romanTables` | Tables numbered with Roman numerals | Roman table numbers |
| `layout.equationsLeft` | Equation numbers on the left | Equation numbers left |
| `layout.romanFrontMatter` | Roman page numbers before the first section | Roman front matter |
| `layout.listNumbering` | Numbering of lists | List number format |
| `layout.noteNumbering` | Numbering of notes | Footnote number format |
| `layout.figureName` | Figures are called | Figure name |
| `layout.tableName` | Tables are called | Table name |
| `layout.tableGrid` | Tables ruled with a grid | Table grid |
| `layout.pdfStandardHint` | empty, or a-2b | a-2b |
| `layout.tableAbove` | Caption above tables | Captions above tables |
| `layout.endnotes` | Notes at the end instead of the foot of pages | Endnotes |
| `layout.citationsHint` | ieee, apa, or a .csl file | ieee, apa or a .csl file |

## Spelling and languages

| Name | Before | After |
|---|---|---|
| `languageSelection` | Language of selection… | Selection language… |
| `languageSelection.help` | Say which language the selected words are in, so that they are checked and hyphenated as that language. | Set the language of the selected text, for its spelling and hyphenation. |
| `languageParagraph` | Language of paragraph… | Paragraph language… |
| `languageParagraph.help` | Say which language the whole paragraph is in, when it is not the language of the document. | Set the language of the paragraph, when it differs from that of the document. |
| `toggleSpelling.help` | Underline misspelt words in red, or stop doing so. The choice is kept for the next time. | Turn on or off the red underlining of misspelled words. |
| `language.none` | No proofing | No spell check |
| `status.language` | Language at the caret: {name} | Language: {name} |
| `status.spelling.help` | Click to turn the underlining of misspelt words on or off. | Click to turn spell checking on or off. |
| `spell.ignoreDocument` | Ignore in this document | Ignore in document |
| `spell.ignorePresentation` | Ignore in this presentation | Ignore in presentation |
| `languageTextBox` | Language of text box… | Text box language… |
| `languageTextBox.help` | Say which language every text of the selected box is in, when it is not the language of the presentation. | Set the language of the selected box, when it differs from that of the presentation. |
| `languagePresentation` | Language of presentation… | Presentation language… |
| `languagePresentation.help` | Say which language the presentation is in: its dictionary, its hyphenation and its quotes follow it. | Set the language of the presentation, for its spelling, hyphenation and quotation marks. |
| `nextMisspelt` | Next misspelt word | Next misspelled word |
| `nextMisspelt.help` | Move the caret to the next misspelt word. | Go to the next misspelled word. |
| `previousMisspelt` | Previous misspelt word | Previous misspelled word |
| `previousMisspelt.help` | Move the caret to the previous misspelt word. | Go to the previous misspelled word. |
| `spell.noDictionary` | No dictionary for {language} ({tag}): not checked. | Spelling not checked: there is no dictionary for {language} ({tag}). |
| `spell.putDictionary` | To check it, put a dictionary (a .dic and a .aff file) in {folder}. | To check it, put a dictionary (.dic and .aff files) in {folder}. |
| `spell.wrappedStart` | Went on from the start of the document. | Continued from the start of the document |
| `spell.wrappedEnd` | Went on from the end of the document. | Continued from the end of the document |
| `spell.noMistakes` | No misspelt words. | No misspelled words |

## Review, versions, sharing, assistants

| Name | Before | After |
|---|---|---|
| `versions.note` | What changed? (optional) | Description (optional) |
| `versions.save` | Save a version | Save version |
| `versions.unsigned` | Your versions are not signed yet. | Your versions are not signed yet. Enter your name to sign them. |
| `versions.empty` | No version yet. A version keeps the document as it is now, so that you can compare with it or come back to it later. | No versions yet. Save one to compare with it or restore it later. |
| `versions.upToDate` | Nothing changed since the last version. | No changes since the last version |
| `versions.noNote` | (no note) | No description |
| `versions.compare.help` | Show what changed since this version, as tracked changes. Undo takes the marks away. | Show the changes since this version as tracked changes. Undo removes them. |
| `versions.restore` | Go back | Restore |
| `versions.restore.help` | Make the document what it was in this version. The document as it is now is kept as a version first. | Return the document to this version. The current state is saved as a version first. |
| `versions.elsewhere` | This folder is part of a git repository: its versions are kept there, with git, at | The versions of this folder are in its git repository, {path}. |
| `sharing.title` | Working with others | Sharing |
| `sharing.place` | Address of a shared place, or a folder everyone reaches | Shared folder or URL |
| `sharing.sharedWith` | Shared with | Shared at {place} |
| `sharing.send.help` | Send your versions to the others. What is not in a version yet is saved as one first. | Send your versions to the co-authors. Unsaved changes are saved as a version first. |
| `sharing.receive.help` | Get what the others sent. Their changes show as tracked changes under their name. | Get the changes of the co-authors, shown as tracked changes under their names. |
| `sharing.sent` | Sent. | Sent |
| `sharing.nothingNew` | The others sent nothing new. | No new changes |
| `sharing.received` | Received the changes of | Received the changes from {name}. They show as tracked changes: accept or reject them, then send. |
| `sharing.conflicts` | Places changed on both sides, where their wording is the change and rejecting it keeps yours: | {count} {count\|passage\|passages} changed on both sides. The tracked change there is the wording received: reject it to keep yours. |
| `sharing.kept` | Files changed on both sides, of which yours were kept: | Changed on both sides, your version kept: {files} |
| `sharing.needsKey` | The shared place asks who you are. | The shared repository needs you to sign in. Enter your user name and an access token, then try again. |
| `review.empty` | No tracked change and no comment. | No tracked changes or comments. Turn on Review ▸ Track changes, or select text and add a comment. |
| `review.newComment` | Comment on the selected text | Comment |
| `review.reopen` | Open again | Reopen |
| `review.passageGone` | The text this was about is gone. | Commented text deleted |
| `review.newSlide` | A new slide | Add slide |
| `review.newSlideAfter` | A new slide after slide {number} | Add slide after slide {number} |
| `review.slideRemoved` | Slide {number} is removed | Delete slide {number} |
| `review.slideChanged` | Slide {number} changes | Change slide {number} |
| `review.slideMoved` | Slide {number} moves after slide {after} | Move slide {number} after slide {after} |
| `review.slideMovedFirst` | Slide {number} moves to the start | Move slide {number} to the start |
| `review.asProposed` | The slide as it would be | Proposed slide |
| `review.onAll` | The whole presentation | Presentation |
| `review.onElement` | An element of slide {number} | Element, slide {number} |
| `review.slideGone` | A slide that is gone | Deleted slide |
| `review.newSlideComment` | New comment | Comment |
| `assistant.connected` | is connected and has done nothing here yet | Connected, no changes yet |
| `assistant.last` | Last: {what} | Last action: {what} |
| `assistant.stopped` | is stopped: it can neither read nor change this until you let it back in | Stopped. No access here until you allow it again. |
| `assistant.once` | Yes, this time | Allow once |
| `assistant.while` | Yes, until it ends | Allow until disconnected |
| `assistant.no` | No | Deny |
| `assistant.stopHelp` | Refuse everything it asks for from now on. What it did stays, and Undo takes it back. | Refuse all its requests from now on. Its past changes stay; Undo removes them. |
| `assistant.letIn` | Let it back in | Allow again |

## decker Stage

| Name | Before | After |
|---|---|---|
| `stage.lead` | Slides with formulas, citations and builds, typeset as you go. | Slides with formulas, citations and builds, typeset as you edit. |
| `stage.open` | Open a presentation… | Open… |
| `stage.openFolder` | Open a folder… | Open folder… |
| `stage.failed` | The presentation could not be opened. | Could not open the presentation. {why} |
| `start.notDocument` | This is a presentation: open it with decker Stage, or show it with decker Talk. | This file is a presentation. Open it in decker Stage, or present it with decker Talk. |
| `stage.notPresentation` | This is not a presentation: open it with decker Write. | This file is not a presentation. Open it in decker Write. |
| `newPresentation.help` | Make a new presentation: one file, with its pictures and its versions. | Create a presentation. Its pictures and its versions are kept in the same file. |
| `importPowerPoint.help` | Read a PowerPoint file (.pptx) as a new presentation. | Open a PowerPoint file (.pptx) as a new presentation. |
| `exportSlidesPdf` | Export the handout as PDF (one page per slide)… | Export handout (PDF)… |
| `exportSlidesPdf.help` | Write a PDF of the slides of the handout, one page a slide, every build shown. | Save the slides of the handout as a PDF, one page per slide, with every build shown. |
| `exportClicksPdf` | Export the talk as PDF (one page per click)… | Export talk (PDF)… |
| `exportClicksPdf.help` | Write a PDF of the slides of the talk, one page a click, the builds played: to present from a PDF viewer. | Save the slides of the talk as a PDF, one page per click, to present from a PDF viewer. |
| `exportEverythingPdf` | Export everything as PDF, drafts too… | Export all slides (PDF)… |
| `exportEverythingPdf.help` | Write a PDF of every slide, drafts too, one page a slide, numbered as in the editor: to proofread. | Save every slide as a PDF, drafts included, one page per slide, to proofread. |
| `exportNotesPdf` | Export the speaker's notes as PDF… | Export speaker notes (PDF)… |
| `exportNotesPdf.help` | Write a PDF to print: each slide of the talk with its notes under it. | Save a PDF to print, with the speaker notes under each slide. |
| `exportPng` | Export the slides as pictures (PNG)… | Export slides (PNG)… |
| `exportPng.help` | Write a folder with a picture of each slide of the handout, for a web page or another program. | Save a folder with a PNG picture of each slide of the handout. |
| `exportSvg` | Export the slides as drawings (SVG)… | Export slides (SVG)… |
| `exportSvg.help` | Write a folder with a drawing of each slide of the handout, sharp at any size. | Save a folder with an SVG drawing of each slide of the handout, sharp at any size. |
| `exportPowerPoint.help` | Write a .pptx file, with its builds and transitions, for those who work in PowerPoint. | Save a .pptx file with its builds and transitions. |
| `present` | Present in this window | Present in window |
| `present.help` | Show the slides on the whole window, from the slide shown; a click or an arrow goes on, Escape leaves. | Present in this window from the current slide. Click or press an arrow key to go on, Escape to end. |
| `duplicate.help` | Copy what is selected (elements or slides) next to itself. | Duplicate the selected elements or slides. |
| `deleteSelection.help` | Delete the elements or the slides selected. | Delete the selected elements or slides. |
| `selectAllElements.help` | Select every element of the slide shown. | Select every element of the slide. |
| `newSlide.help` | Add a slide after the one shown, with its layout (after a title slide, with that of an ordinary slide), and type its title. | Add a slide with the same layout after the current one. |
| `duplicateSlide` | Duplicate the slide | Duplicate slide |
| `duplicateSlide.help` | Copy the slide shown, after itself. | Add a copy of the current slide after it. |
| `deleteSlide` | Delete the slide | Delete slide |
| `deleteSlide.help` | Delete the slide shown, or the slides chosen in the sorter. | Delete the current slide, or the slides selected in the slide list. |
| `visibilityTalkOnly.help` | Show the slide when presenting, leave it out of the handout. | Show the slide in the talk and leave it out of the handout. |
| `visibilityHandoutOnly.help` | Print the slide in the handout, skip it when presenting. | Print the slide in the handout and skip it in the talk. |
| `visibilityDraft.help` | Keep the slide in the editor only: out of the talk and the handout. | Keep the slide in the editor only, out of the talk and the handout. |
| `editLayouts.help` | Edit on the canvas what the slides share: the layouts and the themes, their elements, fonts and colours; again to go back to the slides. | Edit the layouts and themes that the slides share, or go back to the slides. |
| `insertTextBox.help` | Add a box of text to the slide, and type in it. | Insert a text box and type in it. |
| `insertRectangle.help` | Add a rectangle to the slide. | Insert a rectangle. |
| `insertEllipse.help` | Add an ellipse to the slide. | Insert an ellipse. |
| `insertLine.help` | Add a straight line to the slide. | Insert a straight line. |
| `insertArrow.help` | Add an arrow to the slide. | Insert an arrow. |
| `insertPicture.help` | Add a picture to the slide: it is copied into the presentation's folder. | Insert a picture. It is copied into the presentation. |
| `insertSlideTable.help` | Add a table of three rows and three columns to the slide. | Insert a table of three rows and three columns. |
| `insertFormulaBox.help` | Put a formula in the text being typed or, when none is, on the slide in a box of its own. It is written in Typst's math. | Insert a formula in the text, or in a box of its own when no text is being edited. |
| `bringToFront.help` | Put the elements selected in front of all the others. | Move the selected elements in front of all others. |
| `sendToBack.help` | Put the elements selected behind all the others. | Move the selected elements behind all others. |
| `groupElements.help` | Make the elements selected one group, moved and resized together. | Group the selected elements, to move and resize them together. |
| `ungroupElements.help` | Make the elements of the group selected elements of the slide again. | Split the selected group into its elements. |
| `alignLeft` | Align left sides | Align left |
| `alignLeft.help` | Line up the left sides of the elements selected (of one element: with the slide). | Align the left edges of the selected elements. A single element aligns to the slide. |
| `alignCenter` | Align centres | Align center |
| `alignCenter.help` | Line up the middles of the elements selected, across. | Align the horizontal centers of the selected elements. |
| `alignRight` | Align right sides | Align right |
| `alignRight.help` | Line up the right sides of the elements selected. | Align the right edges of the selected elements. |
| `alignTop` | Align tops | Align top |
| `alignTop.help` | Line up the top sides of the elements selected. | Align the top edges of the selected elements. |
| `alignMiddle` | Align middles | Align middle |
| `alignMiddle.help` | Line up the middles of the elements selected, down. | Align the vertical centers of the selected elements. |
| `alignBottom` | Align bottoms | Align bottom |
| `alignBottom.help` | Line up the bottom sides of the elements selected. | Align the bottom edges of the selected elements. |
| `toggleSorter.help` | Show or hide the strip of slides. | Show or hide the slide list. |
| `toggleNotes` | Notes | Speaker notes |
| `toggleNotes.help` | Show or hide the speaker's notes of the slide. | Show or hide the speaker notes of the slide. |
| `toggleSlideSource.help` | Show or hide the presentation as its file, presentation.toml, beside the slide. | Show or hide the source of the presentation (presentation.toml). |
| `insertTriangle.help` | Add a triangle to the slide. | Insert a triangle. |
| `insertDiamond.help` | Add a diamond, a square standing on a corner, to the slide. | Insert a diamond. |
| `insertPentagon.help` | Add a pentagon to the slide. | Insert a pentagon. |
| `insertHexagon.help` | Add a hexagon to the slide. | Insert a hexagon. |
| `insertStar.help` | Add a star of five points to the slide. | Insert a five-pointed star. |
| `insertCallout.help` | Add a speech bubble to the slide, to type a comment in. | Insert a speech bubble and type in it. |
| `insertBlockArrow.help` | Add a broad arrow pointing right, which can hold text. | Insert a wide arrow that can hold text. |
| `insertVideo.help` | Add a video or an animated picture (GIF) to the slide: it is copied into the presentation's folder, and plays when presenting. | Insert a video or an animated GIF. It is copied into the presentation and plays when you present. |
| `insertTypstFigure.help` | Add an element drawn by Typst code, started with a CeTZ drawing to change. | Insert a drawing written in Typst, with a CeTZ example to edit. |
| `insertPlot.help` | Add a plot drawn by Typst code with cetz-plot, started with two curves to change. | Insert a plot written in Typst with cetz-plot, with an example of two curves to edit. |
| `insertCodeListing.help` | Add a listing of code, coloured by its language, written as Typst code. | Insert a code listing with syntax highlighting. |
| `insertOutline` | Plan | Outline |
| `insertOutline.help` | Add the plan of the sections, the slide's own section stressed. | Insert the list of sections, with the current one highlighted. |
| `insertReferences` | References | Bibliography |
| `insertReferences.help` | Add the list of the works the presentation cites. | Insert the list of the entries cited in the presentation. |
| `newOutlineSlide` | New plan slide | New outline slide |
| `newOutlineSlide.help` | Add a slide titled Outline with the plan of the sections, after the slide shown. | Add a slide with the list of sections after the current one. |
| `newSectionSlide.help` | Add a slide that starts a section, after the slide shown; its title, which you type, names the section. | Add a slide that starts a section after the current one. Its title names the section. |
| `newReferencesSlide` | New references slide | New bibliography slide |
| `newReferencesSlide.help` | Add a slide titled References with the list of the works cited, after the slide shown. | Add a slide with the list of cited entries after the current one. |
| `insertSlideNumber.help` | Put the slide number on the layout of the slide shown: every slide of that layout shows its number. | Add the slide number to the layout of the current slide, for every slide with this layout. |
| `insertDateField.help` | Put the date of the presentation on the layout of the slide shown. | Add the date of the presentation to the layout of the current slide. |
| `insertFooterField.help` | Put a footer with the title of the presentation on the layout of the slide shown; change its words in the layout. | Add a footer with the title of the presentation to the layout of the current slide. |
| `bringForward.help` | Put the elements selected one step nearer the front. | Move the selected elements one step forward. |
| `sendBackward.help` | Put the elements selected one step nearer the back. | Move the selected elements one step backward. |
| `distributeHorizontally` | Spread across | Distribute horizontally |
| `distributeHorizontally.help` | Put equal gaps between the elements selected, left to right (across the slide when aligning to it). | Space the selected elements evenly from left to right. |
| `distributeVertically` | Spread down | Distribute vertically |
| `distributeVertically.help` | Put equal gaps between the elements selected, top to bottom (down the slide when aligning to it). | Space the selected elements evenly from top to bottom. |
| `alignToSlide` | Align to the slide | Align to slide |
| `alignToSlide.help` | When on, aligning and spreading go by the sides of the slide rather than by the elements selected. | Align and distribute relative to the slide instead of the selected elements. |
| `rotateRight` | Turn right 90° | Rotate right 90° |
| `rotateRight.help` | Turn the elements selected a quarter clockwise. | Rotate the selected elements 90° clockwise. |
| `rotateLeft` | Turn left 90° | Rotate left 90° |
| `rotateLeft.help` | Turn the elements selected a quarter anticlockwise. | Rotate the selected elements 90° counterclockwise. |
| `flipHorizontal` | Mirror left to right | Flip horizontal |
| `flipHorizontal.help` | Mirror the elements selected left to right; several change places too. | Flip the selected elements left to right. |
| `flipVertical` | Mirror top to bottom | Flip vertical |
| `flipVertical.help` | Mirror the elements selected top to bottom. | Flip the selected elements top to bottom. |
| `copyStyle.help` | Remember the look of the element selected (fill, outline, text alignment, size and font), to give it to others. | Copy the formatting of the selected element: fill, outline, alignment, size and font. |
| `pasteStyle.help` | Give the elements selected the look copied with Copy style. | Apply the copied formatting to the selected elements. |
| `lockElements` | Locked | Lock |
| `lockElements.help` | Keep the elements selected where they are: they cannot be dragged, nudged or turned; their panel still changes them. | Lock the selected elements, so that they cannot be moved, resized or rotated on the slide. |
| `appearNext` | Appear at the next click | Appear on next click |
| `appearNext.help` | Hide what is selected when the slide comes in, and show it at one more click (a build). | Hide the selected elements at first and show them at the next click. |
| `hideElements.help` | Leave the elements selected out of the slide; the list of the slide's elements shows them again. | Hide the selected elements. Show them again from the list of elements. |
| `selectSameKind` | Select all of this kind | Select same type |
| `selectSameKind.help` | Select every element of the slide of the kind of the one selected: all the pictures, all the formulas. | Select every element of the slide with the type of the selected one. |
| `repeatLast.help` | Do the last insert or arrangement again: after Duplicate, it makes another copy further on. | Repeat the last insertion or arrangement. |
| `toggleSnapping.help` | Draw what is dragged to the sides and middles of the slide and of the other elements (Alt frees one drag). | Snap dragged elements to the edges and centers of the slide and of other elements. Hold Alt to move freely. |
| `toggleGrid.help` | Show a grid of 20-point squares on the slide, and snap to it. | Show a 20-point grid on the slide and snap to it. |
| `layers.title` | Elements of the slide | Elements |
| `layers.hint` | From front to back. A click selects one. | Front to back. |
| `variables.hint` | Filled in on each slide that uses this layout. A click puts one on it. | Click a variable to add it to the layout. Each slide shows its own value. |
| `variables.insert` | Put a box saying {name} on the layout | Insert {name} |
| `sorter.add` | Add a slide | Add slide |
| `visibility.talkOnly.mark` | Talk only: left out of the handout | Talk only |
| `visibility.handoutOnly.mark` | Handout only: skipped when presenting | Handout only |
| `visibility.draft.mark` | Draft: in neither the talk nor the handout | Draft |
| `sorter.menu` | What to do with slide {number} | Slide {number} |
| `sorter.newWith` | New slide after it, with the layout | New slide |
| `canvas.empty` | No slide is shown. Add one, or choose one in the strip of slides. | No slides yet. Add one with Slide ▸ New slide. |
| `canvas.editing` | Text of the box: Enter starts a paragraph, Escape leaves | Text box |
| `notes.title` | Notes | Speaker notes |
| `notes.hint` | What to say with this slide | Speaker notes |
| `slideSource.title` | Source of the presentation | Presentation source |
| `present.title` | Presenting | Presentation |
| `slideStatus.slidesTalk` | {count} {count\|slide\|slides}, {talk} in the talk | {count} {count\|slide\|slides}, {talk} in talk |

## decker Stage: Properties panel

| Name | Before | After |
|---|---|---|
| `fields.color` | Colour | Color |
| `fields.lineWidth` | Width of the line, in points | Line width (pt) |
| `inspect.subsection` | Starts a subsection named | Subsection name |
| `inspect.poster` | Still picture shown before it plays | Poster frame |
| `inspect.noPoster` | none | None |
| `inspect.play` | Plays | Video start |
| `inspect.playWhenShown` | As soon as it is shown | Automatically |
| `inspect.playOnClick` | When clicked | On click |
| `inspect.looping` | Starts again at the end | Loop video |
| `inspect.sound` | Sound on | Play sound |
| `inspect.outline` | Plan | Outline |
| `inspect.outlineColor` | A colour for the other sections | Other sections color |
| `inspect.outlineHighlight` | A colour for the current section | Current section color |
| `inspect.outlineSubsections` | Subsections listed | Show subsections |
| `inspect.references` | References | Bibliography |
| `inspect.keepRatio` | Keep proportions | Lock aspect ratio |
| `inspect.several` | {count} {count\|element is\|elements are} selected. | {count} {count\|element\|elements} selected |
| `inspect.place` | Place and size | Size and position |
| `inspect.x` | Left, in points | Left (pt) |
| `inspect.y` | Top, in points | Top (pt) |
| `inspect.width` | Width | Width (pt) |
| `inspect.height` | Height | Height (pt) |
| `inspect.rotation` | Turned, in degrees | Rotation (°) |
| `inspect.vertical` | Text sits at the | Vertical alignment |
| `inspect.shrink` | Text shrinks to fit | Shrink to fit |
| `inspect.fill` | Filled | Fill |
| `inspect.stroke` | Outlined | Outline |
| `inspect.shapeKind` | Kind | Type |
| `inspect.alt` | What it shows, for those who cannot see it | Alt text |
| `inspect.flipHorizontal` | Mirrored left to right | Flip horizontal |
| `inspect.flipVertical` | Mirrored top to bottom | Flip vertical |
| `inspect.textSize` | Size of the text, in points | Text size (pt) |
| `inspect.rules` | Lines between the cells | Cell borders |
| `inspect.addRow` | Add a row | Add row |
| `inspect.removeLast` | (new) | Delete last |
| `inspect.removeRow` | Remove the last row | Delete last row |
| `inspect.addColumn` | Add a column | Add column |
| `inspect.removeColumn` | Remove the last column | Delete last column |
| `inspect.formulaColor` | A colour of its own | Custom color |
| `inspect.typstSource` | The markup | Markup |
| `inspect.align` | Lines aligned | Alignment |
| `inspect.themeFont` | the theme's | Theme font |
| `inspect.noBuilds` | It shows as the slide comes in. | No builds yet. The element shows with the slide. |
| `builds.appears` | appears | Appear |
| `builds.disappears` | disappears | Disappear |
| `builds.moves` | moves | Move |
| `builds.rotates` | turns | Rotate |
| `builds.colors` | changes colour | Change color |
| `builds.changes` | changes | Change |
| `builds.spinNext` | Turn | Rotate |
| `builds.emphasisNext` | Colour the text | Change text color |
| `builds.emphasisColor` | Colour of the text | Text color |
| `builds.step` | When and how | Timing |
| `builds.at` | At click | Click number |
| `builds.trigger` | Starts | Start |
| `builds.with` | with the step before | With previous |
| `builds.after` | after the step before | After previous |
| `builds.duration` | Seconds it takes | Duration (s) |
| `builds.delay` | Seconds it waits first | Delay (s) |
| `builds.easing` | Pace | Easing |
| `builds.easeInOut` | Slow at both ends | Ease in and out |
| `builds.linear` | Even | Linear |
| `builds.easeIn` | Slow at the start | Ease in |
| `builds.easeOut` | Slow at the end | Ease out |
| `builds.order` | Rank among the steps of its click | Order |
| `builds.what` | What it changes | Effect |
| `builds.opacity` | Opacity, 0 to 1 (empty: unchanged) | Opacity (0 to 1) |
| `builds.fill` | Fill | Fill color |
| `builds.color` | Colour of the text | Text color |
| `builds.timeline` | Builds of the slide | Slide builds |
| `builds.play` | Play this click | Play click |
| `builds.afterShort` | (after) | After previous |
| `builds.nothing` | nothing | No builds |
| `builds.preview` | Builds of the slide, played | Build preview |
| `builds.previewAt` | Click {click} of {last}: ← and → go through the clicks, Escape closes. | Click {click} of {last}. Press ← and → to go through the clicks, Escape to close. |
| `inspect.section` | Starts a section named | Section name |
| `inspect.background` | Background of its own | Custom background |
| `inspect.duration` | Seconds | Duration (s) |
| `inspect.noSlide` | No slide is shown. | No slide selected. |
| `inspect.design` | Look | Style |
| `inspect.designFont` | decker's, or the theme's | Theme font |
| `inspect.textColor` | Colour of the text | Text color |
| `inspect.accent` | Accent colour | Accent color |
| `design.of` | of {theme} | Theme: {theme} |
| `design.shown` | Editing {name}: what is put here shows on every slide that uses it. | Editing {name}. Changes here show on every slide that uses it. |

## decker Stage: slides, layouts, builds

| Name | Before | After |
|---|---|---|
| `clicks.title` | The slide click by click | Clicks |
| `clicks.all` | Everything | All |
| `clicks.allHint` | Show the slide with everything on it, as it is edited | Show all elements |
| `clicks.start` | As the slide comes in | Start of slide |
| `clicks.previous` | The click before | Previous click |
| `clicks.next` | The click after | Next click |
| `clicks.new` | A click after the last, to make something move then | Add click |
| `clicks.hint` | Drag an element to say where it goes at click {click}. | Drag an element to its position at click {click}. |
| `clicks.hintStart` | The slide as it comes in. Drag an element to say where it starts. | Drag an element to its position at the start. |
| `nextClick` | Next click on the canvas | Show next click |
| `nextClick.help` | Show the slide as it is after its next click, on the canvas; its builds play. | Show the slide after its next click and play its builds. |
| `previousClick` | Previous click on the canvas | Show previous click |
| `previousClick.help` | Show the slide as it is a click before, then with everything on it. | Show the slide before its last click. |
| `sorter.builds` | {count} {count\|click\|clicks} of builds | {count} {count\|click\|clicks} |
| `reveal.title` | Comes | Reveal |
| `reveal.whole` | Whole | All at once |
| `reveal.Paragraphs` | One paragraph a click | By paragraph |
| `reveal.Rows` | One row a click | By row |
| `reveal.Columns` | One column a click | By column |
| `reveal.Steps` | One step of the drawing a click | By step |
| `reveal.from` | First at click | First click |
| `reveal.fromHint` | 0: the first is there when the slide comes in | Enter 0 to show the first part with the slide. |
| `reveal.stepsHint` | The Typst source reads the step it is at in the variable `step`: 1, 2, 3… | The Typst source reads the current step in the variable `step`: 1, 2, 3… |
| `cell.title` | Cell of the caret | Cell |
| `cell.none` | Double-click a cell to set its colour and its column. | Double-click a cell to set its color and its column width. |
| `cell.color` | Colour of the cell | Cell color |
| `cell.width` | Width of its column, in percent of the table | Column width (%) |
| `cell.widthHint` | what the others leave | Auto |
| `mergeRight` | Merge with the cell on the right | Merge right |
| `mergeRight.help` | Join the cell the caret is in with the one on its right. | Merge the current cell with the one on its right. |
| `mergeDown` | Merge with the cell below | Merge down |
| `mergeDown.help` | Join the cell the caret is in with the one below. | Merge the current cell with the one below. |
| `splitCell` | Split the merged cell | Split cell |
| `splitCell.help` | Make separate cells again of the merged cell the caret is in. | Split the current merged cell into its original cells. |
| `cut.shape` | Cut to | Crop to shape |
| `cut.Rectangle` | A rectangle | Rectangle |
| `cut.Rounded` | Rounded corners | Rounded rectangle |
| `cut.Ellipse` | An ellipse | Ellipse |
| `cut.radius` | Radius of the corners, % of the shorter side | Corner radius (%) |
| `cut.left` | Off the left, % | Crop left (%) |
| `cut.right` | Off the right, % | Crop right (%) |
| `cut.top` | Off the top, % | Crop top (%) |
| `cut.bottom` | Off the bottom, % | Crop bottom (%) |
| `cut.none` | Show the whole picture | Reset crop |
| `insertFreehand` | Freehand line | Freehand |
| `insertFreehand.help` | Draw a line by hand; it is made smooth. Come back to its start to close it. | Draw a line by hand. End it at its start to close it. |
| `insertPath` | Curve, point by point | Curve |
| `insertPath.help` | Click to put corners, drag to put curves; Enter ends the curve, a click on its first point closes it. | Draw a curve point by point. Click for a corner, drag for a curve, press Enter to finish. |
| `editPoints.help` | Move, add and remove the points of the path selected, and bend it with their handles. Double-click the line for a new point. | Move, add and delete the points of the selected path. |
| `path.freehand` | Drawing a line by hand | Freehand drawing |
| `path.points` | Drawing a curve point by point | Curve drawing |
| `path.edit` | The points of the path | Path points |
| `path.freehandHint` | Draw with the button held. Come back to the start to close the line. Escape: give up. | Hold the button and draw. Return to the start to close the line. Press Escape to cancel. |
| `path.pointsHint` | Click: a corner. Drag: a curve. Enter: done. Click the first point: close. Backspace: one back. | Click for a corner, drag for a curve. Click the first point to close, press Enter to finish, Backspace to remove the last point. |
| `path.editHint` | Drag points and handles. Double-click the line to add a point, a point to make it a curve or a corner. Delete removes one. Escape: done. | Drag points and handles. Double-click the line to add a point, or a point to switch between corner and curve. Press Delete to remove a point, Escape to finish. |
| `canvas.menu` | What to do with what is selected | Selection |
| `sorter.chooseSection` | Choose the slides of this section; double-click to rename it | Click to select the slides of the section. Double-click to rename it. |
| `sorter.renameSection` | Name of the section | Section name |
| `sorter.fold` | Hide the slides of {name} | Collapse {name} |
| `sorter.unfold` | Show the slides of {name} | Expand {name} |
| `slidesFrom` | Slides from another presentation… | Reuse slides… |
| `slidesFrom.help` | Choose slides of another presentation, or of a PowerPoint file, and put them after this one with their pictures, notations and references. | Insert slides from another presentation or a PowerPoint file, with their pictures, notations and citations. |
| `picker.slides` | The slides to choose from | Slides |
| `picker.empty` | This file has no slide. | This file has no slides. |
| `picker.all` | Choose all | Select all |
| `picker.none` | Choose none | Select none |
| `picker.formatting` | Look | Formatting |
| `picker.ours` | As this presentation | Use current layouts |
| `picker.oursHint` | They take the layouts of this presentation that have the same names. | The slides take the layouts of this presentation that have the same names. |
| `picker.theirs` | As they are there | Keep source formatting |
| `picker.theirsHint` | Their layouts and themes come along. | The layouts and themes of the slides are added to this presentation. |
| `reuse.missing` | Not found in the other presentation: | Not found in the other presentation: {names} |
| `reuse.notations` | Notations with another meaning here; yours are used: | Defined differently here, your notations kept: {names} |
| `reuse.definitions` | Typst definitions used on these slides, to add to your own: | Typst definitions used on these slides, missing here: {names} |
| `newFromLayouts` | New presentation from layouts… | New from layouts… |
| `newFromLayouts.help` | Make a new presentation with the look of a file of layouts (.dkl), or of any other presentation. | Create a presentation with the layouts of a layout file (.dkl) or of another presentation. |
| `applyLayouts` | Take layouts from a file… | Apply layouts… |
| `applyLayouts.help` | Give this presentation the layouts and themes of a file of layouts (.dkl), or of another presentation; the slides keep what they hold. | Use the layouts and themes of a layout file (.dkl) or of another presentation. The content of the slides stays. |
| `saveLayouts` | Save layouts as a file… | Save layouts… |
| `saveLayouts.help` | Keep the layouts and themes of this presentation as a file (.dkl), for your other presentations and your colleagues. | Save the layouts and themes as a layout file (.dkl), to use in other presentations. |
| `newLayout.help` | Add a layout, with a title and a text, and edit it. | Add a layout with a title and a text, and edit it. |
| `newTheme.help` | Add a theme, for layouts to share its fonts, colours and elements, and edit it. | Add a theme, whose fonts, colors and elements layouts can share, and edit it. |
| `deleteDesign` | Delete this layout or theme | Delete layout or theme |
| `deleteDesign.help` | Remove the layout or the theme being edited; the slides keep what they hold. | Delete the layout or theme being edited. The content of its slides stays. |
| `placeholder.heading` | Places of its slides | Placeholders |
| `placeholder.remove` | Remove this place | Delete placeholder |
| `placeholder.prefix` | Text before the slide's own | Prefix |
| `design.ofTheme` | From the theme | Theme elements |
| `design.hideTheme` | Hide its logo, footer and other elements | Hide theme elements |

## decker Talk

| Name | Before | After |
|---|---|---|
| `talk.lead` | Present a decker presentation or any PDF: your notes and the time on your screen, the slides on the projector. | Present decker slides or any PDF, with your notes and the time on your screen and the slides on the projector. |
| `talk.open` | Open a presentation or a PDF… | Open… |
| `talk.openFolder` | Open a folder… | Open folder… |
| `talk.failed` | This could not be opened. | Could not open the file. {why} |
| `talk.blocked` | (new) | The browser blocked the decker Talk window. Allow pop-up windows for this page, then try again. |
| `talk.noSlides` | This presentation has no slide to present: every slide is a draft or in the handout only. | No slides to present: every slide is a draft or for the handout only. Change the visibility of a slide in decker Stage. |
| `talk.black` | The audience sees black | Audience screen black |
| `talk.clock` | The time now | Current time |
| `talk.timer` | How long the talk has gone on | Elapsed time |
| `talk.now` | What the audience sees | Current slide |
| `talk.end` | End of the presentation | End of presentation |
| `talk.noNotes` | No notes for this slide. | No speaker notes for this slide. |
| `talk.strip` | The slides | Slides |
| `talk.lost` | The presentation is no longer open in the presenter's window. | The presentation was closed in the presenter's window. Open it again there. |
| `talkNext.help` | Show the next click, or the next slide (→, Space, Page Down). | Go to the next click or slide. |
| `talkPrevious` | Back | Previous |
| `talkPrevious.help` | Show the click before, or the slide before (←, Page Up). | Go to the previous click or slide. |
| `talkFirst.help` | Go back to the first slide (Home). | Go to the first slide. |
| `talkLast.help` | Go to the last click of the last slide (End). | Go to the end of the last slide. |
| `talkBlack` | Black | Black screen |
| `talkBlack.help` | Show the audience a black screen, or bring the slide back (B or the full stop). | Show the audience a black screen, or show the slide again. |
| `talkPointer.help` | Show the audience a red dot where you point on the slide, or stop (L; hold L to point for a moment). | Show the audience a red dot where you point. Hold L to point for a moment. |
| `talkEnd.help` | Stop presenting (Escape when no tool is in hand). | Stop presenting. |
| `timerToggle` | Start or pause | Start or pause timer |
| `timerToggle.help` | Start the timer of the talk, or pause it. | Start or pause the timer of the talk. |
| `timerReset` | Reset | Reset timer |
| `openAudience.help` | Open the window the audience sees, on the second screen when there is one. | Open the audience window, on the second screen when there is one. |
| `notesLarger.help` | Show the speaker's notes in larger letters. | Show the speaker notes in larger text. |
| `notesSmaller.help` | Show the speaker's notes in smaller letters. | Show the speaker notes in smaller text. |
| `talk.dropHere` | Or drop a presentation or a PDF here. | You can also drop a presentation or a PDF here. |
| `talk.white` | The audience sees white | Audience screen white |
| `talk.frozen` | The audience's screen is frozen | Audience screen frozen |
| `talk.audienceSees` | The audience sees | Audience view |
| `talk.color` | Colour | Ink color |
| `talk.width` | Width | Stroke width |
| `talk.keepNote` | Keep | Save |
| `talk.editNote` | Edit the note | Edit note |
| `talk.editNote.help` | Write the note of this page; it is kept in the file of notes beside the PDF. | Edit the note of this page. It is saved in a notes file next to the PDF. |
| `talk.help.title` | The keys of a speaker | Keyboard shortcuts |
| `talk.help.note` | They work in both windows, so a clicker does too. Escape closes this page. | These keys, and a clicker, control the talk from both windows. Press Escape to close this list. |
| `talk.help.ends` | First slide, last slide | First or last slide |
| `talk.help.jump` | Go to the slide of that number | Go to slide number |
| `talk.help.escape` | Put the tool down; with none in hand, end the talk | Deselect tool, end talk |
| `talk.help.ink` | Ink is kept per slide for the time of the talk, seen live by the audience, and never written into the presentation or the PDF. | The audience sees your drawings live. They stay on their slide until the talk ends, and are never saved in the presentation or the PDF. |
| `talk.help.oneScreen` | With one screen, the window shows what the audience sees; V shows your view. | With one screen, the window shows the audience view. Press V for the presenter view. |
| `talkWhite` | White | White screen |
| `talkWhite.help` | Show the audience a white screen, to write on a board under the projector, or bring the slide back (W or the comma). | Show the audience a white screen, or show the slide again. |
| `talkFreeze.help` | Keep the audience on this slide while you look at others, or let it follow you again (F). | Keep the audience on this slide while you look at others, or follow you again. |
| `talkReturn` | Back to where I was | Back to last slide |
| `talkReturn.help` | Go back to the slide shown before the last jump (R); again comes back. | Go back to the slide shown before the last jump. |
| `talkOverview.help` | Show every slide in a grid, to go to one (Tab or O). | Show all slides in a grid, to go to one. |
| `toolLaser` | Laser | Laser pointer |
| `toolLaser.help` | Show the audience a red dot where you point (L; held, only while held). | Show the audience a red dot where you point. Hold L to point for a moment. |
| `toolPen.help` | Draw on the slide; the audience sees it as you draw (P or D). | Draw on the slide. The audience sees it live. |
| `toolHighlighter.help` | Mark the slide with a broad see-through line (H). | Highlight parts of the slide. |
| `toolEraser.help` | Rub out the strokes you touch (E). | Erase the strokes you touch. |
| `inkUndo.help` | Take back the last stroke on this slide. | Remove the last stroke on this slide. |
| `inkClear` | Clear | Erase all |
| `inkClear.help` | Rub out every stroke on this slide (C). | Erase every stroke on this slide. |
| `swapScreens.help` | Put the audience's window on the other screen, and your view on this one (S). | Swap the presenter and audience screens. |
| `presenterView.help` | With one screen: show your view, or what the audience sees (V). | Switch between the presenter view and the audience view on a single screen. |
| `talkHelp.help` | Show the keys of a speaker. | Show the keyboard shortcuts of the talk. |
| `talkHalves` | Notes on the right half | Notes on right half |
| `talkHalves.help` | Show the audience the left half of each page and read the right half as notes (Beamer's notes on a second screen). | Show the audience the left half of each page and use the right half as notes, for PDFs made with Beamer's notes on the second screen. |
| `talk.oneScreen` | Only one screen: the window shows what the audience sees; V shows your view. | Only one screen: the window shows the audience view. Press V for the presenter view. |
| `talkRehearse.help` | Go through the talk alone: the time spent on each slide is kept, and shown at the next rehearsal or talk. | Practice the talk. The time spent on each slide is shown next time. |
| `talk.ahead` | {time} ahead of the rehearsal | {time} ahead |
| `talk.behind` | {time} behind the rehearsal | {time} behind |
| `talk.rehearsal.title` | The rehearsal | Rehearsal |
| `talk.rehearsal.total` | In all: {time} | Total: {time} |
| `talk.fromStage` | Presenting from decker Stage: edits made there show here. | Presenting from decker Stage. Edits made there show here. |
| `presentTalk` | Present with decker Talk | Present |
| `presentTalk.help` | Present from the first slide with decker Talk: your notes and the time on your screen, the slides on the projector, the edits not yet saved included (F5). | Present with decker Talk from the first slide, with the edits not saved yet. |
| `presentTalkHere` | Present from this slide | Present from current slide |
| `presentTalkHere.help` | Present with decker Talk from the slide shown (Shift+F5). | Present with decker Talk from the current slide. |

## Macros

| Name | Before | After |
|---|---|---|
| `toggleMacros.help` | Show or hide the list of macros, what the running one prints, and the Python decker uses. | Show or hide the list of macros, the output of the running one, and the Python used. |
| `newMacro.help` | Make a macro file from a commented starter or an example, and show it in the list. | Create a macro from a commented starter or an example. |
| `openMacroFolder.help` | Show your macros folder in the file manager, to edit the macros with your own editor. | Open your macros folder in the file manager, to edit the macros in your own editor. |
| `stopMacro.help` | Stop the running macro; the document goes back to how it was before the macro started. | Stop the running macro and undo its changes. |
| `macroInterpreter` | Python for macros… | Python interpreter… |
| `macroInterpreter.help` | Show which Python runs the macros, and choose another one. | Choose the Python that runs the macros. |
| `macros.none` | No macros yet. Make one with New macro…, or put a Python file in the macros folder. | No macros yet. Choose New macro…, or put a Python file in the macros folder. |
| `macros.person` | yours | Yours |
| `macros.document` | this document | This document |
| `macros.running` | Macro running: {name}. Editing is paused until it ends. | Running macro {name}. Editing is paused until it ends. |
| `macros.done` | Macro done. One undo takes back everything it changed. | Macro finished. Undo reverts all its changes at once. |
| `macros.failed` | The macro failed. Your document is back as it was before the macro started. | The macro failed, and its changes were undone. See its output below, correct it, then run it again. |
| `macros.stopped` | The macro was stopped. Your document is back as it was before the macro started. | Macro stopped, its changes undone |
| `macros.aborted` | The macro asked to stop. Your document is back as it was before the macro started. | Macro ended early, its changes undone |
| `macros.output` | Printed by the macro | Macro output |
| `macros.pythonAuto` | Found by itself | Automatic |
| `macros.pythonChoose` | Use this Python: | Python path |
| `macros.pythonAutomatic` | Find it by itself | Detect automatically |
| `macros.examples` | Start from | Template |
| `macros.starter` | A commented starter | Commented starter |
| `macros.newTitle` | (new) | New macro |
| `macros.newName` | Name of the macro | Macro name |
| `macros.newScope` | Keep it | Save in |
| `macros.newPerson` | for me, in my macros folder | My macros folder |
| `macros.newDocument` | with this document, in its macros folder | Document macros folder |
| `macros.make` | Make it | Create |
| `macros.consentLead` | A macro is a Python program. It runs with your rights and can read and change any of your files, not only this document. Run it only when you trust where the document came from. This is asked once for this folder. | A macro is a Python program with full access to your files, not only to this document. Run it only if you trust where the document came from. You are asked once for this folder. |
| `macros.consentAllow` | Run it | Run macro |
| `macros.consentFile` | The macro, as it is: | Macro code |

## Notations

| Name | Before | After |
|---|---|---|
| `toggleNotations.help` | Open the notation manager in its own window (or bring it forward): add, edit, rename, insert and import notations and acronyms. Its Dock button puts it beside the pages, where this command shows and hides it. | Open the notation manager, to add, edit, import and insert notations and acronyms. It opens in its own window, or beside the pages when docked. |
| `newNotation.help` | Add a notation or an acronym to the notations of the document. | Add a notation or an acronym to the document. |
| `notations.count` | {count} {count\|entry\|entries} | {count} {count\|notation or acronym\|notations and acronyms} |
| `notations.hint` | (new) | Select a notation to edit, or add a new one. |
| `notations.search` | Search the notations | Search… |
| `notations.groupKey` | Key of the group | Group key |
| `notations.groupTitle` | Title of the group | Group title |
| `notations.none` | No notation yet. | No notations yet. Add one, or import from a LaTeX preamble. |
| `notations.noMatch` | No notation matches the search. | No matching notations. Change or clear the search. |
| `notations.noFile` | This document has no notations file yet: the first notation makes it. | No notations yet. The first one you add creates the notations file of this document. |
| `notations.unusedHelp` | No formula or text uses this entry. | Not used in any formula or text. |
| `notations.undefined` | Acronyms used but not defined: {names} | Acronyms used but not defined: {names}. Add them, or correct the text. |
| `notations.renameNote` | Every use in the formulas and the text follows the new name. | The formulas and the text are updated with the new name. |
| `notations.kindLabel` | Kind | Type |
| `notations.nameForm` | A name has two letters or more and no digit; one prefix may come before a dot. | Enter a name of two letters or more, without digits. One prefix may come before a dot. |
| `notations.nameTaken` | Another entry has this name. | Another entry has this name. Enter another one. |
| `notations.typst` | Symbol in Typst | Typst symbol |
| `notations.latex` | Symbol in LaTeX | LaTeX symbol |
| `notations.preview` | The symbol, as it prints | Preview |
| `notations.arguments` | Number of arguments | Arguments |
| `notations.description` | What it stands for | Meaning |
| `notations.tags` | Tags, separated by commas | Tags (separated by commas) |
| `notations.importTitle` | Import from a LaTeX preamble | LaTeX import |
| `notations.importField` | Paste the preamble: \newcommand, \def, \DeclareMathOperator, \newacronym | LaTeX preamble (\newcommand, \def, \DeclareMathOperator, \newacronym) |
| `notations.importRead` | Read it | Read preamble |
| `notations.importFile` | Choose a file… | Choose file… |
| `notations.importNone` | No definition found. | No definitions found. Paste a preamble with \newcommand, \def, \DeclareMathOperator or \newacronym. |
| `notations.importAccept` | Add the {count} chosen | Import {count} selected |
| `notations.fallsBack` | Left empty, the {language} text is used. | When empty, the {language} text is used. |
| `notations.perLanguage` | Different per language | Vary by language |
| `notations.default` | default | Default |
| `notations.makeDefault` | Make {language} the default language | Make {language} default |
| `notations.removeLanguage` | Remove the language {language} | Remove {language} |
| `notations.addLanguage` | Add a language | Add language |
| `notations.languageForm` | A language is a code such as en, fr or pt-BR. | Enter a language code such as en, fr or pt-BR. |
| `notations.languageTaken` | The file has this language already. | This language is already in the file. |
| `notations.languagesNote` | The first language is the default: texts without a translation use it. A language cannot go while a symbol or short form exists only in it. | Texts without a translation use the default language. To remove a language, first translate the symbols and short forms that exist only in it. |
| `notations.fromLibrary` | library | Library |
| `notations.libraryNone` | No notations library chosen. Your library is your own notations.toml with all your notations: you can take them into any document. | No notation library yet. Choose your notations.toml, which holds the notations you reuse in all your documents. |
| `notations.libraryCount` | {count} {count\|entry\|entries} in the library | {count} {count\|notation or acronym\|notations and acronyms} in the library |
| `notations.clash` | {names}: the document has this name with other content. | The document has different content for {names}. Which one do you want to keep? |
| `notations.added` | Added to the document: {names}. | Added to the document: {names} |
| `notations.updated` | Updated from the library: {names}. | Updated from the library: {names} |
| `notations.removed` | Removed {count} {count\|entry\|entries}. | {count} {count\|notation or acronym\|notations and acronyms} removed |
| `notations.addMissing` | Add missing notations from library ({count}) | Add missing from library ({count}) |
| `notations.keepUsed` | Keep only used notations ({count} unused) | Remove unused notations ({count}) |
| `notations.keepUsedSure` | Remove the {count} {count\|entry\|entries} that nothing uses and no used entry needs? One undo brings {count\|it\|them} back. | Remove the {count} {count\|notation or acronym\|notations and acronyms} not used in the document? You can undo this. |
| `notations.keepUsedYes` | Remove them | Remove |
| `notations.status.Same` | Same as an entry | Already present |
| `notations.status.Conflict` | Conflicts with an entry | Conflict |
| `notations.status.CannotConvert` | Cannot be converted | Not convertible |

## Bibliography

| Name | Before | After |
|---|---|---|
| `toggleBibliography.help` | Open the bibliography manager in its own window (or bring it forward): add, edit, import and cite works. Its Dock button puts it beside the pages, where this command shows and hides it. | Open the bibliography manager, to add, edit, import and cite entries. It opens in its own window, or beside the pages when docked. |
| `newBibEntry` | New work… | New entry… |
| `newBibEntry.help` | Add a work to the bibliography. | Add an entry to the bibliography. |
| `form.unsaved` | What you changed in {name} is not saved. | Discard the changes to {name}? |
| `form.unsavedNew` | What you typed in the form is not saved. | Discard the new entry? |
| `form.stay` | Go on with it | Continue editing |
| `form.drop` | Drop the changes | Discard |
| `bibliography.hint` | (new) | Select an entry to edit, or add a new one. |
| `bibliography.count` | {count} {count\|work\|works} | {count} {count\|entry\|entries} |
| `bibliography.search` | Search the works | Search… |
| `bibliography.new` | New work | New entry |
| `bibliography.import` | Import a file… | Import file… |
| `bibliography.pasteField` | BibTeX or CSL-JSON to add | BibTeX or CSL-JSON |
| `bibliography.pasteAdd` | Add the works | Add entries |
| `bibliography.none` | No work in the bibliography yet. | No entries yet. Add one, or import a .bib file. |
| `bibliography.noMatch` | No work matches the search. | No matching entries. Change or clear the search. |
| `bibliography.unknown` | Cited but not in the bibliography: {keys} | Cited but not in the bibliography: {keys}. Add these entries, or correct the citations. |
| `bibliography.kind` | Kind of work | Type |
| `bibliography.key` | Key | Citation key |
| `bibliography.suggestKey` | Suggest a key | Generate key |
| `bibliography.keyMade` | Made from the entry | Generated from the entry |
| `bibliography.keyNote` | Citations of the old key follow the new one. | The citations are updated with the new key. |
| `bibliography.addField` | Add a field | Add field |
| `bibliography.fieldName` | Name of the field | Field name |
| `bibliography.report` | Added {added}, already there {skipped}, other key {renamed}. | {added} added, {skipped} already present, {renamed} with a new key |
| `bibliography.reportSame` | {key} is already there as {of} ({why}). | {key} is already present as {of} ({why}) |
| `bibliography.field.booktitle` | Book or proceedings | Book title |
| `bibliography.field.url` | Web address | URL |
| `bibliography.field.urldate` | Seen on | Accessed |
| `bibliography.field.howpublished` | How published | Publication type |
| `bibliography.field.eprint` | arXiv id | arXiv ID |
| `bibliography.kind.inproceedings` | Paper in proceedings | Conference paper |
| `bibliography.kind.incollection` | Chapter in a collection | Book chapter |
| `bibliography.kind.inbook` | Part of a book | Book section |
| `bibliography.kind.phdthesis` | Doctoral thesis | PhD thesis |
| `bibliography.source.document` | This document | Document |
| `bibliography.mode.entries` | Works | Entries |
| `library.path` | Library file: {path} | Library: {path} |
| `library.none` | No library chosen. Your library is your own .bib file with all your works: you can cite from it into any document. | No library yet. Choose the .bib file that holds all your entries, to cite from it in any document. |
| `library.clear` | Clear | Remove library |
| `library.outside` | Changes to the library are saved to its file at once. They are not part of this document's undo history. | Changes to the library are saved at once. Undo does not revert them. |
| `library.error` | The library cannot be read: {error} | Could not read the library. {error} |
| `library.count` | {count} {count\|work\|works} in the library | {count} {count\|entry\|entries} in the library |
| `library.inDocument` | In the document | In document |
| `library.differs` | Differs from the document's | Differs from document |
| `library.addSelected` | Add {count} selected | Add selected ({count}) |
| `library.showMore` | Show more ({count} left) | Show more ({count}) |
| `library.added` | Added to the document: {keys}. | Added to the document: {keys} |
| `library.nothingToAdd` | Nothing to copy: the document already has the same. | Already in the document |
| `library.clash` | {keys}: the document has this key with other content. | The document has different content for {keys}. Which one do you want to keep? |
| `library.keepMine` | Keep the document's | Keep document version |
| `library.takeTheirs` | Take the library's | Use library version |
| `library.sent` | Sent to the library: {count}. | Sent to the library: {count} |
| `library.differsFromLibrary` | Differs from the library's | Differs from library |
| `library.notInLibrary` | Not in the library | Not in library |
| `library.keepCited` | Keep only cited works ({count}) | Remove uncited entries ({count}) |
| `library.keepCitedSure` | Remove the {count} {count\|work that is\|works that are} never cited from {file}? One undo brings {count\|it\|them} back. | Remove the {count} uncited {count\|entry\|entries} from {file}? You can undo this. |
| `library.keepCitedYes` | Remove them | Remove |
| `library.removed` | Removed {count} {count\|work\|works}. | {count} {count\|entry\|entries} removed |
| `library.addMissing` | Add missing cited works from library ({count}) | Add missing from library ({count}) |
| `keywords.add` | Add a keyword | Add keyword |
| `keywords.remove` | Remove the keyword {keyword} | Remove keyword {keyword} |
| `keywords.suggestions` | Keywords already used | Existing keywords |
| `keywords.clearFilter` | Clear the filter | Clear filter |
| `keywords.none` | No keywords yet. | No keywords yet. Add keywords to your entries to filter by them. |
| `keywords.entries` | {count} {count\|work\|works} | {count} {count\|entry\|entries} |
| `keywords.show` | Show the works | Show entries |
| `keywords.newName` | New name of {keyword} | New name ({keyword}) |
| `keywords.renameDo` | Rename it | Rename |
| `keywords.deleteSure` | Take {keyword} out of {count} {count\|work\|works}? | Remove the keyword {keyword} from {count} {count\|entry\|entries}? |
| `keywords.deleteYes` | Delete it | Remove |
| `keywords.similar` | These look like one keyword: {keywords}. | Similar keywords: {keywords}. |
| `keywords.mergeSimilar` | Merge into {keyword} | Merge {other} into {keyword} |
| `keywords.changed` | {count} {count\|work\|works} changed. | {count} {count\|entry\|entries} changed |
| `panel.detach` | Open in its own window | Undock |
| `panel.closed` | The document was closed: this window has nothing to show. | The document was closed. Open it again to use this window. |

## decker Library

| Name | Before | After |
|---|---|---|
| `manager.lead` | Your bibliography and your notations, for all your documents. | Your bibliography and notations, for all your documents. |
| `manager.failed` | Could not open {path}: {why} | Could not open the library. {why} |
| `manager.first.Bibliography` | Keep all your entries in one .bib file, and cite from it in every document. | Keep all your entries in one .bib file and cite from it in every document. |
| `manager.first.Notations` | Keep all your symbols and acronyms in one file, and use them in every document. | Keep all your symbols and acronyms in one file and use them in every document. |
| `manager.firstHint` | A file you use already with other tools stays as it is: decker changes only what you change. | You can choose a file that other tools also use. decker changes only what you edit. |
| `manager.ownHelp` | Your own library: documents take entries from it. | Documents take entries from this file |
| `manager.otherHelp` | Not your own library. | Not your library |
| `manager.made` | This file is now your library. | Now your library |
| `manager.undoStep` | Undo: {step} | Undo {step} |
| `manager.redoStep` | Redo: {step} | Redo {step} |
| `manager.unreadable` | The file cannot be read: {why} Correct it in a text editor: it is read again when it changes. | Could not read the library. {why} decker reads the file again when it changes. |
| `manager.oldEncoding` | This file is in an old encoding (Windows-1252), which is kept. | Old encoding (Windows-1252), kept when saving |
| `manager.unread` | {count} {count\|entry\|entries} could not be read and {count\|stays\|stay} as written: {names}. | Could not read {count} {count\|entry\|entries}: {names}. They are kept unchanged in the file. Correct them in a text editor. |
| `manager.incomplete` | To complete | Incomplete |
| `manager.toRead` | Without summary | No summary |
| `manager.search` | Search | Search… |
| `manager.searchHelp` | All words count. author:roe, year:2001, keyword:tides, type:book and key: look in one place. | Entries match all the words. To search one field, type author:roe, year:2001, keyword:tides, type:book or key:roe2001. |
| `manager.nothing` | No entry matches. | No matching entries. Change or clear the search. |
| `manager.drop` | Drop to add: PDF, .bib or .ris | Drop PDF, .bib or .ris files to add them. |
| `manager.importFilesHint` | PDF, .bib, .ris. You can also drop files on the window, or paste a DOI. | Choose PDF, .bib or .ris files. You can also drop files on the window, or paste a DOI. |
| `manager.importTitle` | (new) | Import |
| `manager.mergeTitle` | (new) | Merge |
| `manager.paperNew` | New entry from the PDF: {key} | New entry from PDF: {key} |
| `manager.notTaken` | {name} is not a PDF, .bib or .ris file. | Could not add {name}: it is not a PDF, .bib or .ris file. |
| `manager.clash` | {name} has {keys} with other content. | {name} has different content for {keys}. Replace it? |
| `manager.none` | Select an entry. | No entry selected. |
| `manager.unformatted` | This style needs more fields to print the entry. | Could not format this entry: the citation style needs more fields. Complete the entry. |
| `manager.noSummary` | Your notes about the paper: what it answers for you, key points, formulas. | Your notes on the paper: what it answers, key points, formulas |
| `manager.summaryHint` | Markdown: *emphasis*, - lists, $x^2$ for a formula (Typst), [@key] for another entry. Your notes stay in your library: they are not exported unless you ask. | Write in Markdown: *emphasis*, - lists, $x^2$ for a formula (Typst), [@key] for another entry. Summaries stay in your library and are exported only when you ask. |
| `manager.proposed` | {by} proposes changes | Changes proposed by {by} |
| `manager.compare.new` | New entry proposed by {by} | Proposed entry |
| `manager.compare.change` | Changes to {key} proposed by {by} | Proposed changes to {key} |
| `manager.compare.by` | (new) | By {by} |
| `manager.compare.hint` | Choose what to take. A value can be edited before. | Select the values to use. You can edit them first. |
| `manager.compare.same` | The entry already has all of it. | No differences |
| `manager.compare.now` | Now | Current |
| `manager.compare.take` | Take {field} | Use {field} |
| `manager.identifier` | DOI or arXiv id | DOI or arXiv ID |
| `manager.askAllowMore` | decker sends the DOI or the arXiv id to doi.org, which passes it to the registry of the publisher (Crossref, DataCite), and shows the record it gets back. Nothing else is sent, and only when you ask. You can turn this off in Options. | decker sends the DOI or the arXiv ID to doi.org, which passes it to the registry of the publisher (Crossref, DataCite), and shows the record it receives. Nothing else is sent, and only when you ask. You can turn this off in Options. |
| `manager.pastedDoi` | This is an identifier, not an entry. | This is an identifier, not an entry |
| `manager.export.personal` | Include summaries and PDF paths | Summaries and PDF paths |
| `manager.export.personalHint` | Leave this off for a co-author or a journal. | Turn this off for a co-author or a journal. |
| `manager.profileHint` | Your field, your questions, what you look for in a paper. An assistant you connect reads this before it summarizes a paper for you. | Describe your field, your questions, and what you look for in a paper. A connected assistant reads this before it summarizes a paper for you. |
| `manager.focusHint` | What matters in papers with a given keyword. | Say what matters in papers with a given keyword. |
| `manager.focusText` | What to look for | Look for |
| `manager.keyPatternHint` | Parts: {parts}. Example: [auth:lower][year] makes roe2001. | Combine {parts}. Example: [auth:lower][year] gives roe2001. |
| `manager.networkAllow` | Look up DOIs at doi.org | Allow doi.org lookups |
| `manager.networkHint` | Only the DOI or the arXiv id is sent, only when you ask. | Only the DOI or the arXiv ID is sent, and only when you ask. |
| `manager.conflict` | Same symbol, different meanings: {names}. | Same symbol, different meanings: {names} |
| `manager.key.move` | Next or previous entry | Next, previous entry |
| `manager.key.extend` | Select several | Extend selection |
| `openBibliography.help` | Open your bibliography in decker Library, to cite in this document. | Open your bibliography in decker Library, to cite from it in this document. |
| `openNotations.help` | Open your notations in decker Library. | Open your notations in decker Library, to use them in this document. |
| `citation.summary` | Summary from your library | Library summary |

## Help and diagnostics

| Name | Before | After |
|---|---|---|
| `copyDiagnostics.help` | Put on the clipboard what is needed to report a problem: versions, system, the last errors. No text of the document. | Copy what is needed to report a problem: versions, system, last errors. No text of the document is included. |
| `saveDiagnostics` | Save a diagnostics file… | Save diagnostics… |
| `saveDiagnostics.help` | Write one file to send: the diagnostics, the logs and the reports of failures. No text of the document. | Save one file to send, with the diagnostics, the logs and the crash reports. No text of the document is included. |
| `recordProblem` | Record a problem | Record problem |
| `recordProblem.help` | Write everything decker does from now on; make the problem happen, then choose this again and save the file to send. | Record everything decker does. Make the problem happen, then choose this command again and save the file to send. |
| `debugMode.help` | Write everything decker does in a detailed log, until switched off. No text of the document. | Write a detailed log of everything decker does, until you turn it off. No text of the document is included. |
| `debugPanel.help` | Show what has the keyboard, the last keys and the last calls (in debug mode). | Show the keyboard focus, the last keys and the last calls. Needs the debug mode. |
| `openInspector.help` | Open the developer tools of this window (in debug mode). | Open the developer tools of this window. Needs the debug mode. |
| `diagnosis.lead` | These lines are on the clipboard: paste them in your report. They hold no text of your document. | The diagnostics are on the clipboard. Paste them in your report. They contain no text of your document. |
| `diagnosis.notCopied` | The clipboard refused these lines: select them and copy them. They hold no text of your document. | Could not copy the diagnostics to the clipboard. Select the text below and copy it. It contains no text of your document. |
| `diagnosis.recordedTitle` | The recording is ready | Recording ready |
| `diagnosis.recordedLead` | Save it as one file and send that file. It holds what decker did, not the text of your document. | Save the recording as one file and send it. It contains what decker did, not the text of your document. |
| `diagnosis.recordedPictures` | Pictures of decker's windows were taken ({count}). They show your document: they go in the file only if you choose so. | The recording has {count} {count\|screenshot\|screenshots} of decker, which show your document. You choose whether to include {count\|it\|them}. |
| `diagnosis.withPictures` | Save with the pictures… | Save with screenshots… |
| `diagnosis.withoutPictures` | Save without them… | Save without screenshots… |
| `diagnosis.discard` | Do not save | Don't save |
| `diagnosis.saved` | Saved: {path} | Saved to {path} |
| `diagnosis.recording` | Recording a problem | Recording problem |
| `diagnosis.unfinished` | decker did not end properly last time. Send us the diagnostics, so that it can be mended. | decker closed unexpectedly last time. Please send the diagnostics, so that the cause can be fixed. |
| `diagnosis.report` | The report: {path} | Crash report: {path} |
| `diagnosis.wrong` | Something is wrong? | Report problem |
| `diagnosis.needsDebug` | F8 shows the debug panel while the debug mode is on: Help, Debug mode. | Turn on Help ▸ Debug mode to use the debug panel (F8). |
| `diagnosis.panel` | Debug panel (F8 closes it) | Debug panel (F8) |
| `diagnosis.edits` | (new) | Edit to page: {time} |
| `diagnosis.keyboard` | (new) | Keyboard: {on} |
| `diagnosis.lastKeys` | last keys | Last keys |
| `diagnosis.lastCalls` | last calls | Last calls |

## File dialogs

| Name | Before | After |
|---|---|---|
| `file.document` | (new) | decker document |
| `file.presentation` | (new) | decker presentation |
| `file.layouts` | (new) | decker layouts |
| `file.notations` | (new) | decker notations |
| `file.deckerFiles` | (new) | decker files |
| `file.documentFolder` | (new) | Document folder |
| `file.presentationFolder` | (new) | Presentation folder |
| `file.typst` | (new) | Typst |
| `file.importable` | (new) | LaTeX, Markdown, Typst, Word |
| `file.word` | (new) | Word |
| `file.powerPoint` | (new) | PowerPoint |
| `file.reusable` | (new) | Presentations and layouts |
| `file.presentable` | (new) | Presentations and PDF |
| `file.pictures` | (new) | Pictures |
| `file.videos` | (new) | Videos |
| `file.pdf` | (new) | PDF |
| `file.png` | (new) | PNG picture |
| `file.svg` | (new) | SVG picture |
| `file.zip` | (new) | Zip archive |
| `file.latex` | (new) | LaTeX |
| `file.bibtex` | (new) | BibTeX |
| `file.papers` | (new) | PDF, BibTeX, RIS |
| `file.libraries` | (new) | Libraries |
| `file.folder` | (new) | Folder |
| `file.openFolder` | (new) | Open folder |
| `file.saveAsFolder` | (new) | Save as folder |
| `file.newDocument` | (new) | New document |
| `file.newPresentation` | (new) | New presentation |
| `file.newLibrary` | (new) | New library |
| `file.untitled` | (new) | Untitled |
| `file.path` | (new) | Path: {kind} |

## Removed

| Name | Before |
|---|---|
| `merge.how` | They show as tracked changes: accept or reject them. |
| `sharing.receivedHow` | They show as tracked changes: accept or reject them, then send. |
| `outside.conflict` | The document changed on disk, and here too. |
| `outside.keep` | Keep mine |
| `close.unsaved` | This document has changes that are not saved. |
| `macros.openFolder` | Open folder |
| `panel.hint` | Choose an entry to edit it, or start a new one. |
| `picker.bringOne` | Insert 1 slide |

## Messages, command line, tools for assistants, Python, installer

| Before | After |
|---|---|
| a command the editor knows | The editor does not know this command. |
| a text box or a shape | Select a text box or a shape first. |
| text or elements to be selected | Select text or an element first. |
| text, or text boxes and shapes, to be selected | Select text, a text box or a shape first. |
| slides to be selected | Select a slide first. |
| a slide to be selected | Select a slide first. |
| points that are numbers | The points of a path must be numbers. |
| a path of two points or more | A path needs at least two points. |
| a slide to be shown | Open a slide first. |
| a path to be selected | Select a path first. |
| a path outside a group to be selected | Could not edit points inside a group. Ungroup it first. |
| one element to be selected | Select a single element first. |
| elements to be selected | Select an element first. |
| an element made of such parts | This element has no such parts to reveal. |
| a table to be selected | Select a table first. |
| a slide that uses a layout | This slide has no layout. Apply a layout first. |
| a layout without that field yet | The layout already has this field. |
| a caret in a text | Place the cursor in a text first. |
| a selection inside one element | Select text in a single element. |
| a selection inside one text, or across paragraphs | Select text in a single cell or caption, or across paragraphs. |
| a picture to be selected | Select a picture first. |
| something of the picture to be left | The crop must keep part of the picture. |
| changes of slides only: the design and the title block cannot be proposed | Only changes to slides can be proposed, not changes to the design or the title block. |
| something to be selected | Select something first. |
| text to be selected | Select text first. |
| `#[error("this needs {0}")]` | `#[error("{0}")]` |
| the words say what it needs. | the sentence says what to do. |
| `this needs at least {0} elements` | `Select at least {0} elements first.` |
| the elements are not all on the same slide or in the same group | Select elements of the same slide or the same group. |
| a presentation keeps at least one slide | A presentation needs at least one slide. |
| `a layout or a theme is already named {0:?}` | `A layout or a theme named {0:?} already exists. Choose another name.` |
| there is nothing to paste | The clipboard is empty. |
| `this is done in a paragraph of a text box or a shape, not in {0:?}` | `This command works in the text of a text box or a shape, not in {0:?}.` |
| New plan slide | New outline slide |
| New references slide | New bibliography slide |
| Cell colour | Change cell color |
| Appear at the next click | Appear on next click |
| Move at a click | Move on click |
| Turn at a click | Rotate on click |
| Reveal part by part | Reveal by part |
| Header rows | Change header rows |
| Title block | Change title block |
| Plan | Outline |
| References | Bibliography |
| the slide this change is about is no longer in the presentation | The slide of this change has been deleted. |
| the same part of the slide was changed since this was proposed: refuse it, or undo that change first | This part of the slide has changed since the proposal. Reject the proposal, or undo the other change first. |
| a text of the presentation | This text is no longer in the presentation. |
| a word at the place | This word is no longer there. |
| notes that can take the word | Could not change the speaker notes. |
| Rename a work | Rename citation key |
| Rename a notation | Rename notation |
| Change the block | Change block |
| Language of the block | Change language |
| Edit the source | Edit source |
| Change the title block | Change title block |
| Change the layout | Change layout |
| Header rows | Change header rows |
| `The work "{}" is not in the bibliography.` | `The entry "{}" is not in the bibliography.` |
| `{path}: this is not a decker document or presentation` | `{path} is not a decker document or presentation.` |
| `{path}: this file was saved by a newer decker (format {found}); update decker to open it` | `{path} was saved by a newer version of decker (format {found}). Update decker, then open the file again.` |
| `{path}: the file is damaged ({why})` | `{path} is damaged ({why}).` |
| `{path}: this file is already open in another window of decker` | `{path} is already open in another decker window.` |
| `{path}: this file was changed by someone else since you opened it` | `{path} has changed on disk since you opened it.` |
| `{path}: there is already something here` | `{path} already exists. Choose another name.` |
| `{path}: a document cannot be saved inside itself` | `{path} is inside the document. Choose another folder.` |
| `{path}: this file was opened to look at, not to change` | `{path} is open as read-only.` |
| `this folder is part of the git repository at {0}: its versions are kept there, with git` | `This folder is part of the git repository at {0}. Its versions are kept there, with git.` |
| `there is no version {0}` | `Version {0} does not exist.` |
| save a version first: there is nothing to share yet | There is no version to share yet. Save a version first. |
| this document is not shared yet: say where to share it first | This document is not shared yet. Choose where to share it first. |
| someone shared changes you do not have yet: receive them first, then send | Someone else sent changes. Receive them first, then send yours. |
| the shared place holds another document, not an earlier or later state of this one | The address holds another document. Choose another address. |
| the shared place asks for a user name and an access token, or refused those given | The server refused the user name or the access token. Check them, then try again. |
| `{0}` is not a length: write a number and a unit, such as 25mm, 11pt, 2.5cm or 1in | `{0}` is not a length. Enter a number and a unit, such as 25mm, 11pt, 2.5cm or 1in. |
| Add it to a bibliography file, or correct the key. | Add the entry to a bibliography file, or correct the citation key. |
| The document names no bibliography file: add one in the title block. | The document has no bibliography file. Add one in the Document panel. |
| `Nothing has the label "{}".` | `The label "{}" does not exist.` |
| References to it point at the first block that has it. | Cross-references point to the first block with this label. |
| it is not in the folder of the document | it is not in the document folder |
| `The bibliography file {name} cannot be read: {why}.` | `Could not read the bibliography file {name}: {why}.` |
| The file itself is not changed. | The file is not changed. |
| `The Typst template {name} cannot be read.` | `Could not read the Typst template {name}.` |
| The layout's own settings typeset the document. | The document is typeset with the layout settings instead. |
| `{path}: there is already a document here` | `{path} already holds a document. Choose another folder.` |
| `{0}: this is not a picture decker can show (png, jpg, gif, webp, svg or pdf)` | `{0} is not a supported picture. Use PNG, JPEG, GIF, WebP, SVG or PDF.` |
| the name leads out of the folder | the name points outside the folder |
| Nothing was written. Convert the file to UTF-8 first, or write the character as a LaTeX command. | Nothing was saved. Convert the file to UTF-8 first, or write the character as a LaTeX command. |
| `{} is not a .bib, .ris or .json file.` | `Could not export to {}. Use a name that ends in .bib, .ris or .json.` |
| This is the library itself. Choose another name for the export. | The library has this name. Choose another name for the export. |
| `{} exists already. Open it, or choose another name.` | `{} already exists. Open it, or choose another name.` |
| The file was changed by another program since. The step cannot be undone. | Could not undo: another program has changed the file since. |
| the file is too large to be read | the file is too large |
| `{} has {pages} pages: there is no page {first}.` | `{} has no page {first}: it has {pages} pages.` |
| `The file is not there any more: {}.` | `Could not find {}. It was moved or deleted.` |
| `No PDF is attached to {key}.` | `{key} has no PDF.` |
| This library holds notations: drop a PDF on a bibliography. | This library holds notations. Drop the PDF on a bibliography. |
| There is no place to keep proposals on this computer. | Could not save the proposal: decker has no settings folder on this computer. |
| This proposal is gone. | This proposal no longer exists. |
| This answer does not suit the proposal. | This answer does not match the proposal. |
| no library file is set | no library file is chosen |
| A name has two letters or more and no digit: it becomes a command in LaTeX. | Use two letters or more and no digits: the name becomes a LaTeX command. |
| `{} already stands for {typst}.` | `{} already stands for {typst}. Choose another name.` |
| An acronym has this name already. | An acronym already has this name. |
| A name has two letters or more and no digit. | Use two letters or more and no digits. |
| An acronym of this name stands for something else. | An acronym with this name already stands for something else. |
| A notation has this name already. | A notation already has this name. |
| Keep only cited entries | Remove uncited entries |
| Keep only used notations | Remove unused notations |
| Rename entry | Rename citation key |
| Cite from the library | Cite from library |
| Refer to it | Insert cross-reference |
| `{0} is not a BibTeX file: decker edits only .bib files` | `{0} is not a BibTeX file. decker edits only .bib files.` |
| `{0} is not a bibliography file of this document` | `{0} is not a bibliography file of this document.` |
| there is no place to keep settings on this computer | Could not save the settings: decker has no settings folder on this computer. |
| `{path} is not valid TOML ({reason}); fix or remove it` | `{path} is not valid TOML ({reason}). Correct or delete the file.` |
| The slide is not there once the proposed changes are made. | The proposed changes delete this slide. |
| `{name} could not be drawn.` | `Could not draw {name}.` |
| There is nothing to bring from this presentation. | This presentation has no slides or layouts to insert. |
| Two contents | Two content |
| The clicks were not typeset. | Could not typeset the builds. |
| No slide is in the talk: each is a draft or in the handout only. | No slide is in the talk. Set the visibility of a slide to Everywhere or Talk only. |
| No slide is in the handout: each is a draft or in the talk only. | No slide is in the handout. Set the visibility of a slide to Everywhere or Handout only. |
| `The presentation cannot be typeset: {}.` | `Could not typeset the presentation: {}.` |
| The slides shown are those from before the change. | The slides shown are from before the change. |
| `The recovery copy cannot be written: {error}` | `Could not save the recovery copy: {error}` |
| decker does not know where to keep your settings on this computer | Could not save the settings: decker has no settings folder on this computer. |
| `{} cannot be used: {}.` | `Could not use {}: {}.` |
| `The document cannot be typeset: {}.` | `Could not typeset the document: {}.` |
| The pages shown are those from before the change. | The pages shown are from before the change. |
| `This block cannot be typeset: {message}.` | `Could not typeset this block: {message}.` |
| `The notations cannot be typeset: {problem}.` | `Could not typeset the notations: {problem}.` |
| The document is shown without them. | The document is shown without notations. |
| decker met a problem and could not do this. | Could not do this: decker met an internal problem. Choose Help ▸ Copy diagnostics to report it. |
| Nothing differs from that version. | There are no differences from this version. |
| `This element cannot be typeset: {message}.` | `Could not typeset this element: {message}.` |
| `{label} cannot be typeset: {message}.` | `Could not typeset {label}: {message}.` |
| It is shown as a box with this message; the rest of the presentation is typeset. | A box with this message takes its place on the slide. |
| `Typst cannot read the notations: {message}.` | `Could not read the notations: {message}.` |
| The presentation is shown without its notations. | The presentation is shown without notations. |
| `{} cannot be used: {}.` | `Could not use {}: {}.` |
| `The preamble: {message}.` | `Could not use the preamble: {message}.` |
| The presentation is shown without its preamble. | The presentation is shown without the preamble. |
| `The font "{}" is not available; "{}" is used instead. Put its file in the fonts folder of the document.` | `The font "{}" is missing: "{}" is used instead. To use it, add the font file to the fonts folder of the document.` |
| `{file} is not in the document's folder` | `{file} is not in the document folder` |
| `the PDF could not be written: {0}` | `Could not write the PDF: {0}` |
| `{0}` is not a PDF standard decker knows (a-2b, a-3b, ua-1…) | `{0}` is not a supported PDF standard. Use a-2b, a-3b or ua-1, for example. |
| `the package {spec} is not bundled with decker, and decker never downloads packages; bundled: {}` | `the package {spec} is not included in decker, and decker never downloads packages; included: {}` |
| `This file cannot be read as a PDF ({0}).` | `This file is not a readable PDF ({0}).` |
| `The formula \u{201c}{}\u{201d} cannot be typeset: {}.` | `Could not typeset the formula \u{201c}{}\u{201d}: {}.` |
| This file cannot be read as a PDF. | This file is not a readable PDF. |
| `cannot read {}: {reason}` | `Could not read {}: {reason}` |
| `cannot write {}: {reason}` | `Could not write {}: {reason}` |
| `{origin} is not a usable dictionary: {reason}` | `{origin} is not a valid dictionary: {reason}` |
| expected a list of works | expected a list of entries |
| `{address}: only web and mail addresses are opened.` | `Could not open {address}: decker opens only web and email addresses.` |
| `{address}: this is not an address that can be opened.` | `Could not open {address}: the address is not valid.` |
| the works of a presentation can only be added to | In a presentation, bibliography entries can only be added. |
| decker met a problem and wrote this report. It holds no text of a document. | decker met a problem and wrote this report. The report contains no document text. |
| `decker met a problem; a report was saved at {}.` | `decker met a problem. The report is in {}.` |
| decker met a problem, and no report could be saved. | decker met a problem and could not save a report. |
| the changes could not be written on the disk: nothing was saved | Could not save: the changes could not be written to the disk. Check the free space, then save again. |
| `{}: this file holds layouts, not slides. Apply it to a presentation, or start a new one from it.` | `{} holds layouts, not slides. Apply the layouts to a presentation, or start a new presentation from them.` |
| A set of layouts | A layout file |
| `{path}: {what} is saved as a .{} file.` | `Could not save {path}. {what} needs a name that ends in .{}.` |
| `No document is open under the number {}.` | `Document {} is no longer open.` |
| `No presentation is open under the number {}.` | `Presentation {} is no longer open.` |
| `Nothing to present is open under the number {}.` | `Presentation {} is no longer open.` |
| `The picture did not arrive whole: {error}` | `Could not read the picture: {error}` |
| `The file did not arrive whole: {error}` | `Could not read the file: {error}` |
| A document cannot be written so: this format is for presentations. | This format is only for presentations. |
| A presentation cannot be written so: this format is for documents. | This format is only for documents. |
| Give the macro a name with at least one letter. | Enter a name with at least one letter. |
| `{} already exists: choose another name.` | `{} already exists. Choose another name.` |
| `{path} is not a file: choose the Python program itself.` | `{path} is not a file. Choose the Python program.` |
| This computer has no place to keep your macros. | Could not find the macro folder: decker has no settings folder on this computer. |
| is running: wait until it ends, or stop it from the Macros menu. | is already running. Wait until it ends, or stop it in the Macros menu. |
| No Python was found. Macros need Python 3.10 or newer: install it from python.org (or with your system's package manager), then choose it in Macros, Python interpreter. | Python was not found. Macros need Python 3.10 or newer. Install it from python.org (or with the package manager of your system), then choose Macros ▸ Python interpreter. |
| `{name} cannot be started ({error}). Choose another in Macros, Python interpreter.` | `Could not start {name} ({error}). Choose another in Macros ▸ Python interpreter.` |
| `{name} does not run as Python should. Choose another in Macros, Python interpreter.` | `{name} is not a working Python. Choose another in Macros ▸ Python interpreter.` |
| Install a newer one and choose it in Macros, Python interpreter. | Install a newer version, then choose Macros ▸ Python interpreter. |
| `{name} (Python {version}) cannot import the decker package ({last}). decker's own copy was {}.` | `{name} (Python {version}) could not import the decker package ({last}). The copy included in decker was {}.` |
| `{name} cannot be started ({error}).` | `Could not start {name} ({error}).` |
| `{path} cannot be read: is the macro still there?` | `Could not read {path}. Check that the macro still exists.` |
| `{path} is not what it was when it was asked about: ask again.` | `{path} has changed since you allowed it. Run the macro again.` |
| No Python was found. | Python was not found. |
| A macro is running on this document already: stop it first. | A macro is already running on this document. Stop it first. |
| `{} cannot be started: {error}` | `Could not start {}: {error}` |
| The Python program ended unexpectedly. | Python stopped unexpectedly. |
| `{message} (the document could not be put back: {why})` | `{message} (Could not undo the changes of the macro: {why})` |
| `The registry answered something else than a record: {error}.` | `doi.org did not send a valid record: {error}. Try again later.` |
| The registry has no record of this work. | No record found for this identifier. |
| There is no DOI or arXiv id in this text. A DOI looks like 10.1000/xyz. | No DOI or arXiv ID found. A DOI looks like 10.1000/xyz. |
| `{} is not open any more.` | `{} is no longer open.` |
| The library window cannot be opened from here. | Could not open the library window from here. |
| Click in the text of the document first, where this goes. | Place the cursor in the document first. |
| decker Stage cannot add notations to a presentation yet. Export them, and add the file to its folder. | Could not add notations to a presentation: decker Stage does not support it yet. Export the notations, then add the file to the presentation folder. |
| A symbol with arguments needs both its Typst and its LaTeX form. | A symbol with arguments needs a Typst form and a LaTeX form. |
| `The Typst form has no LaTeX twin: {error}` | `Could not convert the Typst form to LaTeX: {error}` |
| `The LaTeX form has no Typst twin: {}` | `Could not convert the LaTeX form to Typst: {}` |
| The program that holds the document has closed. | The program that holds the document was closed. |
| The presentation was closed meanwhile. | The presentation was closed. |
| `{}: this is a document, not a presentation.` | `{} is a document, not a presentation.` |
| This call is for documents: the number names a presentation. | This call is for documents, not presentations. |
| `Received the changes of {}` | `Received changes from {}` |
| The document could not be saved after receiving the changes. | Could not save the document after receiving the changes. Save it again. |
| the settings folder is not known | decker has no settings folder on this computer |
| The document could not be saved, so no version was made. | Could not save the document, so no version was saved. |
| Nothing changed since the last version. | No changes since the last version. |
| That version has no document. | This version has no document. |
| `Before going back to the version of {day}` | `Before restoring the version of {day}` |
| `Back to the version of {day}{note}` | `Restored the version of {day}{note}` |
| `There is no example macro called {id}.` | `There is no example macro named {id}.` |
| described by numbers (blocks, words, pages, the kinds of remarks), counts and durations of | described by numbers (blocks, words, pages, the kinds of problems), counts and durations of |
| file kinds | file types |
| WebView2 is not installed: the apps cannot open; get it from Microsoft | WebView2 is missing: the apps cannot open. Install it from Microsoft. |
| WebKitGTK 4.1 was not found by ldconfig: without it the apps cannot open | WebKitGTK 4.1 is missing: the apps cannot open. Install it with the package manager. |
| the system names no home folder: settings and logs are not kept | no home folder: decker keeps no settings and no logs |
| `{} can be written` | `{} is writable` |
| `{} cannot be written ({why}): files cannot be opened` | `{} is not writable ({why}): decker cannot open files` |
| `{} cannot be written ({why})` | `{} is not writable ({why})` |
| `{} can be written; {left} in use or left` | `{} is writable; {left} in use or left over` |
| `{} families come with decker` | `{} font families included` |
| a double-click on a .dkw or .dks file does not open decker: install it again | double-clicking a .dkw or .dks file does not open decker: reinstall it |
| Python is there but the decker package that comes with the apps is not | Python is installed, but the decker package of the apps is missing |
| no Python was found | Python was not found |
| Debug mode is on (Help, Debug mode). | Debug mode is on (Help ▸ Debug mode). |
| decker met a problem and had to close. A report is in its folder of logs (crash-….txt). | decker met a problem and had to close. The report is in the log folder (crash-….txt). |
| The window is gone. | The window was closed. |
| The inspector opens in windows made in debug mode: close decker and start it again. | The inspector needs debug mode. Close decker, then start it again. |
| The web inspector is not in this program on macOS. | The web inspector is not available on macOS. |
| `decker could not start: {error}` | `Could not start decker: {error}` |
| `decker Talk was not found beside decker Stage (looked for {}).` | `Could not find decker Talk (looked for {}). Reinstall decker.` |
| `decker Talk could not be started: {error}` | `Could not start decker Talk: {error}` |
| decker Talk could not be started: its pipes are missing. | Could not start decker Talk: its pipes are missing. |
| decker Stage has closed. | decker Stage was closed. |
| `The comment "{}" is on words no longer in the text: it was left out.` | `The comment "{}" is on deleted text: it was left out.` |
| The document has no notations: their list was left out. | The document has no notations: the notation list was left out. |
| `The picture {} could not be put in the Word file: {why}.` | `Could not add the picture {} to the Word file: {why}.` |
| its file is not inside the document's folder | the file is outside the document folder |
| its file is not inside the presentation's folder | the file is outside the presentation folder |
| its size cannot be read | the picture size could not be read |
| `it cannot be read ({error})` | `the file could not be read ({error})` |
| it is empty | the file is empty |
| `A formula could not be written as Word math: {why}. Its source is written instead.` | `Could not convert a formula to Word math: {why}. The formula source is written instead.` |
| `The reference to {} goes nowhere: no block has this label.` | `The cross-reference to {} has no target: the label does not exist.` |
| `The acronym {} is not in the notations: its name was written.` | `The acronym {} is not in the notations: the name is written instead.` |
| `The acronym {} is not in the notations: its key was written.` | `The acronym {} is not in the notations: the key is written instead.` |
| `The acronym {key} is not in the notations: its name was written.` | `The acronym {key} is not in the notations: the name is written instead.` |
| `The bibliography {name} is not a BibTeX file: Word export reads only those.` | `The bibliography {name} is not a BibTeX file: the Word export reads only BibTeX.` |
| `The bibliography {name} could not be read: {error}.` | `Could not read the bibliography {name}: {error}.` |
| `The work {} is not in the bibliography: its key was written.` | `The entry {} is not in the bibliography: the citation key is written instead.` |
| `The drawing {} could not be made into a picture: {why}.` | `Could not convert the drawing {} to a picture: {why}.` |
| `{} cannot be read ({error})` | `{} could not be read ({error})` |
| it cannot be painted | it could not be drawn |
| `The file {name} is not beside the {what}: it was not copied.` | `Could not find the file {name} beside the {what}: it was not copied.` |
| The document kept in the Word file could not be read: the file is compared with the document as it is, and what Word does not keep may show as changes. | Could not read the original document kept in the Word file. The file is compared with the current document, so details that Word does not keep may show as changes. |
| The comments of the file could not be read: they were left out. | Could not read the comments of the file: they were left out. |
| Some citations of Zotero or Mendeley hold no works | Some citations of Zotero or Mendeley hold no entries |
| Some citations of EndNote hold no works (export the library as BibTeX) | Some citations of EndNote hold no entries (export the library as BibTeX) |
| Some citations of Word's own manager name no source of the file | Some Word citations have no source in the file |
| Some fields of Word were not understood: what they showed is kept as text. | Some Word fields are not supported: their displayed text is kept. |
| `{message}: what they show is kept as text.` | `{message}: their displayed text is kept.` |
| Some charts were left out: their data is not a picture (paste them as pictures). | Some charts were left out. In Word, paste them as pictures, then import again. |
| Some drawings were left out: they are shapes or SmartArt, not pictures. | Some drawings (shapes or SmartArt) were left out. In Word, paste them as pictures, then import again. |
| Some pictures are not in the file (they are linked to files elsewhere). | Some pictures are missing: the file only links to them. |
| Some pictures stood in the text of a paragraph: each is a figure now. | Some pictures inside paragraphs were converted to figures. |
| Some captions are not next to a figure or table: they are paragraphs. | Some captions without a figure or table were converted to paragraphs. |
| `A formula of Word could not be read as Typst ({error}); its text is kept: {short}` | `Could not convert a Word formula to Typst ({error}). The formula text is kept: {short}` |
| A note's mark names no note of the file: it was left out. | A footnote mark without a footnote was left out. |
| Some cross-references point at nothing of the document: their words are kept. | Some cross-references have no target: their text is kept. |
| Some tables stood inside the cells of others: their text is in the cell. | Some nested tables were converted to text in their cell. |
| `The environment {name} is not known: what it holds was read as text.` | `The environment {name} is not supported: its content was read as text.` |
| `Nothing has the label "{label}" a reference points at: it is written "{UNPLACED}".` | `The label "{label}" does not exist: cross-references to it are written "{UNPLACED}".` |
| The document cites works but names no bibliography: its citations show their keys. | The document has citations but no bibliography: citations show their keys. |
| `The work "{key}" is cited but is in no bibliography of the document.` | `The cited entry "{key}" is not in the bibliography.` |
| A figure holds no picture decker can read: it was left out. | A figure without a readable picture was left out. |
| `A figure is drawn in LaTeX itself: its source is in drawings/drawing-{rank}.tex. Typeset it with LaTeX to give the figure its picture, drawings/drawing-{rank}.pdf.` | `A figure is a LaTeX drawing. To show it, typeset drawings/drawing-{rank}.tex with LaTeX into drawings/drawing-{rank}.pdf.` |
| A drawing in LaTeX itself is kept for the LaTeX export: the page shows a note in its place. | A LaTeX drawing is kept for the LaTeX export: the page shows a note in its place. |
| `The picture {source} is in PostScript, which Typst cannot show: convert it to {pdf}.` | `The picture {source} is in PostScript, which Typst cannot show. Convert it to {pdf}.` |
| A table holds no tabular: it was left out. | A table without a tabular was left out. |
| `The language {name} has no tag in decker's list: its text keeps the language around it.` | `The language {name} is not supported: its text takes the language around it.` |
| The body uses too many letters to tell its arguments apart. | The body uses too many letters to tell the arguments apart. |
| `Its arguments are delimited (a \def with more than #1#2).` | `The arguments are delimited (a \def with more than #1#2).` |
| Its first argument is optional, which a notation cannot be. | The first argument is optional, which notations do not support. |
| `It is another name for a command (\let).` | `The macro only renames a command (\let).` |
| `The command \{name} is not known: it was left out.` | `The command \{name} is not supported: it was left out.` |
| A horizontal rule was left out: decker has none. | A horizontal rule was left out: decker does not support it. |
| `Raw {format} is kept as code: decker shows it, but cannot use it.` | `Raw {format} is kept as a block of code.` |
| `The class {} of a div is not known: its content was kept.` | `The div class {} is not supported: its content was kept.` |
| `The YAML header cannot be read ({error}): it was left out.` | `Could not read the YAML header ({error}): it was left out.` |
| A text of the header has several paragraphs: they were joined into one. | A header text with several paragraphs was joined into one. |
| `The note [^{id}] has several paragraphs: they were joined into one.` | `The footnote [^{id}] has several paragraphs: they were joined into one.` |
| `The note [^{id}] is not written anywhere: it was kept as text.` | `The footnote [^{id}] has no text: the mark was kept as text.` |
| `The text could not be read: {error}.` | `Could not read the text: {error}.` |
| A grid or simple table is kept as code: decker reads pipe tables. | A grid or simple table is kept as code: decker reads only pipe tables. |
| Definition lists are written as a term in bold and its definition. | Definition lists were converted to paragraphs with the term in bold. |
| Paragraphs that come in an order decker cannot play come together, at the first click of them. | Paragraphs with an unsupported order of animation appear together, at the first click. |
| An animation decker cannot play is left out. | An unsupported animation was left out. |
| PowerPoint's entrances and exits are read as fades. | Entrance and exit animations were converted to fades. |
| An animation of a shape inside a group is left out: decker builds the group. | An animation inside a group was left out: decker builds the whole group. |
| Animations started by a click on a shape are left out. | Animations started by a click on a shape were left out. |
| `The transition “{other}” is read as a fade.` | `The transition “{other}” was converted to a fade.` |
| A picture whose file is not in the PowerPoint file (a link) is left out. | A linked picture was left out: its file is not in the PowerPoint file. |
| A video outside the PowerPoint file is shown as its still picture. | A linked video was replaced by its poster frame: its file is not in the PowerPoint file. |
| Ink drawn on the slide is left out. | Ink on the slide was left out. |
| `A shape of a kind decker does not read ({other}) is left out.` | `An unsupported shape ({other}) was left out.` |
| `A shape of PowerPoint's ({other}) is read as a rectangle.` | `An unsupported shape ({other}) was converted to a rectangle.` |
| A graphic decker does not read | An unsupported graphic |
| A shape of several paths is read as its first path. | Only the first path of a shape with several paths was kept. |
| The arcs of a path are read as straight lines. | Arcs in a path were converted to straight lines. |
| A paragraph has characters of several sizes or fonts: it takes those of its first. | A paragraph with several fonts or text sizes takes those of its first characters. |
| `A formula could not be read as Typst ({error}); its text is kept: {short}` | `Could not convert a formula to Typst ({error}). The formula text is kept: {short}` |
| `The label <{}> labels nothing decker knows: it was left out.` | `The label <{}> is on unsupported content: it was left out.` |
| A merged cell of a table is written as one cell. | A merged table cell was converted to a single cell. |
| `The label <{}> in a text labels nothing decker knows: it was left out.` | `The label <{}> is on unsupported content: it was left out.` |
| The word given to a cross-reference is left out: decker writes its own. | The custom word of a cross-reference was left out: decker writes the word itself. |
| `The styles of #{name} are left out of the text; its words are kept.` | `The styles of #{name} were left out: the text is kept.` |
| The styles of #text are left out of the text; its words are kept. | The styles of #text were left out: the text is kept. |
| `This is kept as text: {}.` | `Kept as text: {}.` |
| The source is nested too deeply to be read: it is kept as a block of code. | The source is nested too deeply: it is kept as a block of code. |
| `Typst cannot read this: {}.` | `Could not read the Typst source: {}.` |
| What decker has no block for is kept as raw Typst: only Typst shows it. | Unsupported content is kept as raw Typst: only Typst shows it. |
| A block written in Typst has no LaTeX beside it: it was left out. | A block of raw Typst has no LaTeX form: it was left out. |
| `LaTeX does not read SVG pictures: {} has to be converted.` | `LaTeX does not support SVG pictures: {}.` |
| Convert it to PDF (with Inkscape for instance) and change the name in the exported file. | Convert the picture to PDF (with Inkscape, for example), then change the name in the exported file. |
| `A formula could not be written as LaTeX: {why}` | `Could not convert a formula to LaTeX: {why}` |
| Its source is in the exported file, to be rewritten by hand. | The formula source is in the exported file. Rewrite it by hand. |
| No proofing has no LaTeX form: its text is written in the language around it. | Text without spell check has no LaTeX form: it takes the language around it. |
| `babel has no name for the language {tag}: its text is written in the language around it.` | `babel does not support the language {tag}: its text takes the language around it.` |
| No proofing has no LaTeX form: the document is set as English. | A document without spell check has no LaTeX form: the language is set to English. |
| `babel has no name for the language {tag}: the document is set as English.` | `babel does not support the language {tag}: the language is set to English.` |
| `The notations could not be written as LaTeX: {error}.` | `Could not convert the notations to LaTeX: {error}.` |
| is not in the document's folder: it was not copied. | is not in the document folder: it was not copied. |
| `{0}: this path leads out of the folder` | `{0} points outside the folder.` |
| `the archive could not be made or read: {0}` | `Could not read or write the archive: {0}` |
| the file unpacks into far too much: it is damaged, or not a real document | The file is too large once unpacked. It is damaged, or it is not a document. |
| `the file is not a Word document: {0}` | `The file is not a Word document: {0}` |
| `the file is not a PowerPoint presentation: {0}` | `The file is not a PowerPoint presentation: {0}` |
| `{0}: only .tex, .md, .typ, .docx and .pptx files can be imported` | `Could not import {0}: decker imports .tex, .md, .typ, .docx and .pptx files.` |
| `{0} already holds a document or a presentation` | `{0} already holds a document or a presentation. Choose another folder.` |
| `\boxed` has no frame in Typst math: its content is shown without one. | `\boxed` has no Typst form: its content is shown without a frame. |
| The room a `\phantom` keeps is not kept in Typst math. | `\phantom` has no Typst form: its space was left out. |
| A reference in a formula is written as its key, `{key}`. | A cross-reference in a formula is written as its label, `{key}`. |
| `{source}` is not a command of LaTeX's mathematics known here: it is shown as it is. | The math command `{source}` is not supported: it is shown as is. |
| The brace of `rcases` is on the left in Typst. | `rcases` has no Typst form: the brace is on the left. |
| The environment `{}` is not one of LaTeX's mathematics known here: it is shown as it is. | The math environment `{}` is not supported: it is shown as is. |
| This is not a delimiter LaTeX can scale: it is left out. | A delimiter that LaTeX cannot scale was left out. |
| `the character {c} has no LaTeX equivalent in maths` | `the character {c} has no LaTeX equivalent in math` |
| its parts are nested too deeply | the formula is nested too deeply |
| `The text of the document could not be written: {error}.` | `Could not write the document text: {error}.` |
| `The notations could not be written as TeX commands: {error}.` | `Could not convert the notations to TeX commands: {error}.` |
| `The picture {} is not an image pandoc can show.` | `Pandoc cannot show the picture {}.` |
| Export it as PNG or SVG and put that file in the figure. | Convert the picture to PNG or SVG, then replace it in the figure. |
| Pandoc's tables cannot merge cells: the merged cells are written apart. | Pandoc tables have no merged cells: merged cells were split. |
| `A formula could not be written as TeX math: {why}` | `Could not convert a formula to TeX math: {why}` |
| Its Typst source is in the exported file, in a code span, to be rewritten by hand. | The Typst source is in the exported file, as code. Rewrite it by hand. |
| PowerPoint cannot change an element before the first click: that change is left out. | PowerPoint cannot change an element before the first click: the change was left out. |
| PowerPoint cannot show a table or a drawing part by part: it comes whole. | PowerPoint cannot reveal a table or a drawing by part: it appears whole. |
| A transition cannot take less than no time: it takes none. | A transition with a negative duration was set to 0 s. |
| `A text box fills the placeholder “{name}”, which its layout does not have.` | `A text box uses the placeholder “{name}”, which its layout does not have.` |
| The prefixes of placeholders are written in the text of each slide. | Placeholder prefixes were written in the text of each slide. |
| `A formula could not be written as Office math: {why}. Its source is written.` | `Could not convert a formula to Office math: {why}. The formula source is written instead.` |
| A Typst element cannot be drawn in PowerPoint: a placeholder stands in its place. | PowerPoint cannot show a Typst element: a placeholder takes its place. |
| A list of references cannot be made in PowerPoint: a placeholder stands in its place. | PowerPoint cannot show a bibliography: a placeholder takes its place. |
| A plan is written as the text it shows on its slide; it is not updated in PowerPoint. | The outline was converted to text: PowerPoint does not update it. |
| PowerPoint builds a group as a whole: the builds of its elements are left out. | PowerPoint builds a group as a whole: the builds inside the group were left out. |
| PowerPoint layouts cannot change the fonts and colours of their theme: those of layouts are left out. | PowerPoint layouts cannot change theme fonts and colors: the layout fonts and colors were left out. |
| A PowerPoint file has one master, made from the first theme: the layouts of the other themes are written with their theme's look. | The PowerPoint file has one slide master, made from the first theme. The layouts of other themes keep their formatting. |
| PowerPoint takes slides of 1 to 56 inches a side: the size was brought within. | PowerPoint slides measure 1 to 56 inches a side: the slide size was adjusted. |
| `The picture {source} could not be put in the PowerPoint file: {why}.` | `Could not add the picture {source} to the PowerPoint file: {why}.` |
| PowerPoint pictures have no caption: the caption is left out. | PowerPoint pictures have no caption: the caption was left out. |
| `The video {} is not put in the PowerPoint file: its still picture stands in its place.` | `The video {} was not added to the PowerPoint file: its poster frame takes its place.` |
| The slide names a layout that is not there: it is written on a blank one. | The slide layout does not exist: a blank layout is used. |
| PowerPoint's sections have no subsections: subsections are left out. | PowerPoint has no subsections: subsections were left out. |
| PowerPoint cannot turn a table: it is written upright. | PowerPoint cannot rotate a table: the rotation was left out. |
| PowerPoint tables have no caption: the caption is left out. | PowerPoint tables have no caption: the caption was left out. |
| Tracked changes are not kept: the text is written as it now reads. | Tracked changes were left out: the current text is written. |
| PowerPoint has no notes: the note is written in brackets. | PowerPoint has no footnotes: the footnote is written in brackets. |
| PowerPoint cannot print citations: their keys are written. | PowerPoint has no citations: the citation keys are written. |
| A cross-reference has nothing to point at: its label is written. | A cross-reference has no target: the label is written. |
| PowerPoint has no character styles: their names are not kept. | PowerPoint has no character styles: the style names were left out. |
| The Typst definitions of the document are left out: this format cannot use them. | The Typst definitions of the document were left out: this format does not support them. |
| Macro expansion was stopped here: a macro seems to use itself without end. The rest of the text is read without expanding macros. | Macro expansion stopped here: a macro seems to call itself endlessly. The rest of the text is read without expanding macros. |
| `{}` is inside too many other inputs; it is left as it is. | `{}` is nested in too many inputs: it is left as is. |
| The file `{name}` named by `{}` could not be read. | Could not read the file `{name}` of `{}`. |
| The files put in are too large all together: from `{name}` on they are left out. | The input files are too large together: from `{name}` on, they are left out. |
| Bring slides from another presentation | Reuse slides |
| Copies slides of another presentation into this one with their pictures, notations and works, or takes only its layouts and themes. One step the person can undo. | Copies slides of another presentation into this one with their pictures, notations and bibliography entries, or only its layouts and themes. One step the person can undo. |
| Changes are proposed here, and slides of another presentation cannot be: ask the person to bring them in decker Stage. | This server only proposes changes, and slides of another presentation cannot be proposed: ask the person to use Reuse slides in decker Stage. |
| Edit a document | Edit document |
| Edit a presentation | Edit presentation |
| Create a document | Create document |
| Save a version | Save version |
| Go back to a version | Restore version |
| Close a document | Close document |
| Open a document | Open document |
| Run a macro | Run macro |
| Add a picture | Add picture |
| Read the comments | Read comments |
| Show a page or a slide | Show page or slide |
| Read the research profile | Read research profile |
| Propose a library entry | Propose library entry |
| Propose a notation | Propose notation |
| Search the library | Search library |
| Read an attached paper | Read attached paper |
| List works, labels, notations, layouts | List entries, labels, notations, layouts |
| Edit the bibliography or the notations | Edit bibliography or notations |
| speaker notes, the look. | speaker notes, the formatting. |
| Lists what the text can use: works to cite, labels to refer to, | Lists what the text can use: bibliography entries to cite, labels for cross-references, |
| Adds works to the bibliography from BibTeX, removes one, or sets a notation or an acronym. | Adds entries to the bibliography from BibTeX, removes an entry, or sets a notation or an acronym. |
| Mend the errors above | Fix the errors above |
| The person accepts or refuses the proposal in decker. | The person accepts or rejects the proposal in decker. |
| the changes that wait for the person to accept or refuse them | the changes that wait for the person to accept or reject them |
| Whether to show the edits as changes the person accepts or refuses, instead of making | Whether to show the edits as changes the person accepts or rejects, instead of making |
| the edits show as changes to accept or refuse. | the edits show as changes to accept or reject. |
| Do it after changing the look of a slide. | Do it after changing the formatting of a slide. |
| and marks it as dealt with | and marks it as resolved |
| , dealt with | , resolved |
| Lists what is wrong: pictures that are missing, citations and references that lead nowhere, formulas Typst refuses, with the id of the place. | Lists the problems: missing pictures, citations and cross-references without a target, formulas Typst refuses, with the id of the place. |
| works and notations cannot be proposed | bibliography entries and notations cannot be proposed |
| `{} work(s) were there already and are left as they were.` | `{} of the entries were there already and are left as they were.` |
| There is no work in this text: it must be BibTeX, | There is no entry in this text: it must be BibTeX, |
| `The key {had} was taken: the work has the key {has}.` | `The key {had} was taken: the entry has the key {has}.` |
| add works | add entries |
| remove a work | remove an entry |
| The works of the bibliography, with the key to cite each: `[@key]`. | The entries of the bibliography, with the key to cite each: `[@key]`. |
| The labels that can be referred to: `@label`. | The labels a cross-reference can point to: `@label`. |
| Adds works to the bibliography. Those that are there already are skipped. Never invent | Adds entries to the bibliography. Those that are there already are skipped. Never invent |
| a work: use what the person gave or what you looked up. | an entry: use what the person gave or what you looked up. |
| The works, as BibTeX. | The entries, as BibTeX. |
| Removes a work from the bibliography. | Removes an entry from the bibliography. |
| Changes an element: where it is, its text, its look, the clicks it appears at. | Changes an element: where it is, its text, its formatting, the clicks it appears at. |
| Changes the look all the slides of a layout or a theme share. | Changes the formatting all the slides of a layout or a theme share. |
| Whether the slides keep the look they had, instead of taking the look here. | Whether the slides keep their source formatting, instead of taking the layouts here. |
| Whether capitals count. | Whether to match case. |
| The name of the layout to start from; `list_references` with `layouts` lists them. | The name of the template; `list_references` with `layouts` lists them. |
| Name these works in words. | Name these papers in words. |
| It is refused when the work is in the library already. | It is refused when the library has the entry already. |
| The library has this work already: | The library has this entry already: |
| `{} wants to {what} {shown}, which is outside the folders it was given. Allow it?` | `Allow {} to {what} {shown}? It is outside the allowed folders.` |
| `{} wants to write {}{known}. Allow it?` | `Allow {} to write {}{known}?` |
| `{} wants to run the macro {} ({}) on {}. A macro can do anything on this computer. Allow it?` | `Allow {} to run the macro {} ({}) on {}? A macro can do anything on this computer.` |
| Yes, this time | Allow once |
| Yes, until this program ends | Allow until this program ends |
| Allow it? | Allow? |
| You accept or change it in decker Library. | You review and accept it in decker Library. |
| The key of the entry. | The citation key of the entry. |
| completes the entry and writes a summary for you, from your research profile. | completes the entry and writes a summary based on your research profile. |
| Typesets a document or a presentation to PDF. | Typeset a document or presentation to PDF |
| Writes a document in another format: LaTeX, Word, pandoc Markdown, a Typst project; or a presentation as PowerPoint, pictures, a Typst project. | Export a document to LaTeX, Word, Pandoc Markdown or Typst, or a presentation to PowerPoint, pictures or Typst |
| Reads a LaTeX, Markdown, Typst or Word document as a decker document, or a PowerPoint file as a decker presentation, in a new folder. | Import a LaTeX, Markdown, Typst or Word file as a document, or a PowerPoint file as a presentation |
| Lists what is wrong with a document or a presentation: works and labels that are not found, missing pictures, what Typst refuses. | List the problems of a document or presentation: missing entries, labels and pictures, Typst errors |
| Says what a document or a presentation holds: its title, its outline or its slides. | Show the title, the authors and the outline of a document, or the slides of a presentation |
| Serves documents to a front end that runs in a browser (for development). | Serve documents to the interface in a browser (for development) |
| Speaks the host protocol on standard input and output, one JSON message a line: how the Python package (`decker-kit`) edits documents. | Run the host protocol on standard input and output, one JSON message per line (for the Python package `decker-kit`) |
| Opens a bibliography in decker Library: a `.bib` file, or your own library. | Open a bibliography in decker Library |
| Opens notations in decker Library: a notation file, or your own library. | Open notations in decker Library |
| Tells what is needed to find the cause of a problem: versions, the computer, the installation, a document by its shape, the last problems, the end of the log. No text of a document. | Collect diagnostics for a problem report: versions, system, installation, recent problems and log, without any document text |
| Checks the installation: the programs, the web view, the fonts, the dictionaries, the file types, the config folder, Python for the macros. | Check the installation: programs, web view, fonts, dictionaries, file types, settings folder, Python |
| Lets an assistant read, edit and look at documents, in any program that speaks the Model Context Protocol; that program starts this command. | Run a Model Context Protocol server, so that an assistant can read and edit documents (started by the assistant's program) |
| Writes everything the program does to `decker-debug.log`, in the folder `logs` of decker's config folder. No text of a document goes there. | Write a detailed log to `logs/decker-debug.log` in the settings folder, without any document text |
| The document or presentation: a `.dkw` or `.dks` file, a `document.md` or `presentation.toml` file, or the folder that holds one. | Document or presentation: a `.dkw` or `.dks` file, or a folder |
| The document or the presentation the problem is with, if it is with one. | Document or presentation with the problem, if any |
| Writes a file instead of printing: a `.zip` that holds the logs and the reports of failures too, or a `.txt` for the text alone. | Output file instead of printing: `.zip` with the logs and crash reports, or `.txt` with the text alone |
| The document: a `.dkw` file, a `document.md` file, or the folder that holds one. Or the presentation: a `.dks` file, a `presentation.toml` file, or the folder that holds one. | Document or presentation: a `.dkw` or `.dks` file, or a folder |
| The format to write. A presentation is written as `powerpoint`, `svg`, `png` or `typst`; a document as `latex`, `word`, `pandoc` or `typst`. | Format: `latex`, `word`, `pandoc` or `typst` for a document; `powerpoint`, `svg`, `png` or `typst` for a presentation |
| For a presentation written as `svg`, `png` or `typst`, which pages: those of the handout (one a slide), of the talk (one a click), or of everything, drafts too. | Pages of a presentation exported as `svg`, `png` or `typst`: `handout` (one per slide), `talk` (one per click) or `everything` (drafts included) |
| The folder to write in (the file, for Word and PowerPoint). Without it, next to the document, named after it and the format (`report-latex`, `report.docx`, `talk.pptx`). | Output folder, or file for Word and PowerPoint [default: beside the document, such as `report-latex` or `report.docx`] |
| The file to read: the main `.tex` file of a LaTeX document, a pandoc Markdown file (`.md`), a Typst file (`.typ`), a Word file (`.docx`) or a PowerPoint file (`.pptx`, read as a presentation). | File to import: `.tex` (the main file), `.md`, `.typ`, `.docx` or `.pptx` |
| Where to write the document: a `.dkw` file (a `.dks` file for a presentation), or a folder. Without it, a file: for LaTeX, next to the folder of the source and named after it (`paper.dkw`); for a single file, next to it and named after it (`thesis.docx` gives `thesis.dkw`, `talk.pptx` `talk.dks`). | Output file (`.dkw`, or `.dks` for a presentation) or folder [default: a file beside the source; for LaTeX, beside the source folder] |
| Also print how many remarks there are of each kind, one kind a line (`latex.unknown-command&lt;TAB>3`): what the run over the arXiv set counts. | Also print the number of problems of each type, one type per line |
| The file to open; your own library when left out. | File to open [default: your library] |
| A folder whose documents the assistant may work on without asking; may be given several times. Without it, the folder the command is started in. | Folder with documents the assistant may use without asking; can be repeated [default: the current folder] |
| What the assistant may do without asking: `export` (write PDF, Word… files), `macros` (run your macros, which can do anything on this computer), `files` (touch files outside the folders); several are separated by commas. | What the assistant may do without asking, separated by commas: `export` (write PDF, Word and other files), `macros` (run your macros, which can do anything on this computer), `files` (use files outside the folders) |
| Shows every edit of a document as a change to accept or refuse, instead of making it. | Show every edit as a change to accept or reject, instead of making it |
| The port to listen on. | Port to listen on |
| Also lets assistants (`decker mcp`) work on what the pages have open, as the apps do. | Let assistants (`decker mcp`) use the documents open in the pages |
| Where to write the PDF. Without it, next to the document, with `.pdf`. | Output file [default: beside the document, with `.pdf`] |
| Prints the Typst source instead of writing a PDF. | Print the Typst source instead of writing a PDF |
| For a presentation, which PDF: `handout` (one page a slide, the slides of the handout), `talk` (one page a click, the slides of the talk), `everything` (one page a slide, drafts too, to proofread), or `notes` (each slide of the talk with the speaker's notes under it, to print). | Pages of a presentation: `handout` (one per slide), `talk` (one per click), `everything` (one per slide, drafts included) or `notes` (slides with speaker notes) |
| For a presentation, also writes the speaker's notes beside the PDF, page by page (`talk.notes.md` for `talk.pdf`): decker Talk shows them when it presents that PDF. | Also write the speaker notes of a presentation beside the PDF (`talk.notes.md` for `talk.pdf`), for decker Talk |
| about = "Typesets and converts decker documents | about = "Typeset, convert and check decker documents and presentations |
| `{missing} of these need mending` | `{missing} of these need fixing` |
| `there is no file or folder {}` | `Could not find {}` |
| a document is written as latex, word, pandoc or typst | A document can be exported as latex, word, pandoc or typst. |
| a presentation is written as powerpoint, svg, png or typst | A presentation can be exported as powerpoint, svg, png or typst. |
| A presentation is a .dks file | a presentation needs a name that ends in .dks |
| A document is a .dkw file | a document needs a name that ends in .dkw |
| `format!("{}: {what}.", output.display())` | `format!("Could not write {}: {what}.", output.display())` |
| it is one of export, macros, files | use export, macros or files |
| the document cannot be typeset | Could not typeset the document. |
| the document has errors | The document has errors. |
| the presentation has errors | The presentation has errors. |
| `{} page(s), {words} word(s), {} remark(s)", delta.page_count, delta.diagnostics.len()` | `{}, {}, {}", counted(delta.page_count, "page"), counted(words, "word"), counted(delta.diagnostics.len(), "problem")` |
| `{} slide(s), {} remark(s)", delta.slides.len(), delta.diagnostics.len()` | `{}, {}", counted(delta.slides.len(), "slide"), counted(delta.diagnostics.len(), "problem")` |
| `{} ({} file{})", output.display(), files.len(), if files.len() == 1 { "" } else { "s" }` | `{} ({})", output.display(), counted(files.len(), "file")` |
| `{} ({files} file{})", to.display(), if files == 1 { "" } else { "s" }` | `{} ({})", to.display(), counted(files, "file")` |
| `{} ({remarks} remark{})", output.display(), if remarks == 1 { "" } else { "s" }` | `{} ({})", output.display(), counted(diagnostics.len(), "problem")` |
| `{} ({pages} page{})", output.display(), if pages == 1 { "" } else { "s" }` | `{} ({})", output.display(), counted(pages, "page")` |
| `{} words, {} blocks", count(document).words, document.blocks().len()` | `{}, {}", counted(count(document).words, "word"), counted(document.blocks().len(), "block")` |
| `{} x {} points, {} slides, {clicks} clicks", size.width, size.height, presentation.slides().len()` | `{} x {} points, {}, {}", size.width, size.height, counted(presentation.slides().len(), "slide"), counted(clicks as usize, "click")` |
| the macro's .py file | macro file (.py) |
| the .dkw or .dks file, or the folder, of the document or presentation | document or presentation: a .dkw or .dks file, or a folder |
| do not save what the macro changed | do not save the changes of the macro |
| A Typst project is not a decker document: it cannot be scripted. | Could not open the Typst project: scripts work only on decker documents and presentations. |
| `No shape is called {kind!r}; the shapes are {known}.` | `{kind!r} is not a shape. Use one of: {known}.` |
| A table needs a row of one cell at least. | A table needs at least one cell. |
| `Every row of the table needs {width} cells, as the first has.` | `Every row of the table needs {width} cells, like the first row.` |
| `{value!r} is not a colour: write it '#d03030'.` | `{value!r} is not a color. Write it like '#d03030'.` |
| Each part of a colour is from 0 to 255. | Each part of a color must be from 0 to 255. |
| `A build happens at a click: 0 (as the slide comes in), 1, 2…, not {at!r}.` | `{at!r} is not a click. Use 0 (when the slide appears), 1, 2…` |
| A build takes no time or some seconds, not less. | The duration of a build cannot be negative. |
| `No pace is called {easing!r}; the paces are {', '.join(EASINGS)}.` | `{easing!r} is not an easing. Use one of: {', '.join(EASINGS)}.` |
| `An element comes by {', '.join(REVEALS)}, not by {by!r}.` | `{by!r} is not a way to reveal an element. Use one of: {', '.join(REVEALS)}.` |
| `A {kind} does not come by {by}: only a {' or a '.join(kinds)} does.` | `Could not reveal a {kind} by {by}: only a {' or a '.join(kinds)} can.` |
| `The first part comes at click 0, 1, 2…, not {start!r}.` | `{start!r} is not a click. Use 0, 1, 2…` |
| Say how many steps a Typst figure has, and only for one: steps=3. | Give the number of steps for a Typst figure, and only for that: steps=3. |
| `A figure has 1 step or more, not {steps!r}.` | `{steps!r} is not a number of steps. Use 1 or more.` |
| `DECKER_BIN names {named}, which is not a file.` | `DECKER_BIN is set to {named}, which is not a file.` |
| `The decker program {self.program} cannot be started: {error}` | `Could not start the decker program {self.program}: {error}` |
| `The macro cannot reach decker at {address}: {error}` | `Could not reach decker at {address}: {error}` |
| they were not built from the same messages. Install the same version of both | the versions differ. Install the same version of both |
| `A {self.kind} has no text of its own to set.` | `A {self.kind} has no text to set.` |
| direction is "up" or "down | direction must be "up" or "down |
| `A {self.kind} has no words to comment on.` | `A {self.kind} has no text to comment on.` |
| A heading's level is from 1 to 6. | The level of a heading must be from 1 to 6. |
| align is "left", "center" or "right | align must be "left", "center" or "right |
| `format is one of {', '.join(sorted(_FORMATS))}` | `format must be one of: {', '.join(sorted(_FORMATS))}` |
| `The block #{block_id} is not in the document any more.` | `The block #{block_id} is no longer in the document.` |
| Give the picture a name that ends as a picture does: 'decay.svg'. | Give the picture a file name with an extension, such as 'decay.svg'. |
| A picture is a path, bytes with a name, or a matplotlib figure. | A picture must be a path, bytes with a name, or a matplotlib figure. |
| `look is one of {', '.join(_LOOKS)}` | `look must be one of: {', '.join(_LOOKS)}` |
| `of is one of {', '.join(_PDFS)}` | `of must be one of: {', '.join(_PDFS)}` |
| `visibility is one of {', '.join(_VISIBILITY)}` | `visibility must be one of: {', '.join(_VISIBILITY)}` |
| `The presentation has {len(ids)} slides: {slide} is not one of them.` | `The presentation has {len(ids)} slides: there is no slide {slide}.` |
| `The slide #{slide} is not in the presentation any more.` | `The slide #{slide} is no longer in the presentation.` |
| The program did not add the slide. | Could not add the slide. |
| The program did not add the element. | Could not add the element. |
| `The element #{self.id} is not on its slide any more.` | `The element #{self.id} is no longer on the slide.` |
| `The text of a {kind['type'].lower()} cannot be set from a script.` | `Could not set the text of a {kind['type'].lower()}: scripts do not support it.` |
| `An element appears at click 1, 2…, not {at!r}.` | `{at!r} is not a click. Use 1, 2…` |
| Say where it goes: x, y, width, height or turn. | Give at least one of x, y, width, height or turn. |
| A width or a height is not below 0. | The width and the height cannot be negative. |
| The colour goes back at a click after the one it comes at. | The click where the color ends must come after the click where it starts. |
| `No box of this slide fills {name!r}; it has {', '.join(known) or 'none'}.` | `The slide has no placeholder {name!r}. It has: {', '.join(known) or 'none'}.` |
| `No video at {path}.` | `Could not find the video {path}.` |
| Comment | Add comment |
| Flip horizontally | Flip horizontal |
| Flip vertically | Flip vertical |
| transaction("Notes | transaction("Edit speaker notes |
| transaction("Settings | transaction("Change settings |
| Set the visibility of a slide to Everywhere or Talk only. | Set the visibility of a slide to Talk and handout, or Talk only. |
| Set the visibility of a slide to Everywhere or Handout only. | Set the visibility of a slide to Talk and handout, or Handout only. |
| join_since(depth, "Cite") | join_since(depth, "Insert citation") |
