// Every word the person reads in the apps, in English.
//
// Components never hold a sentence of their own: they take it from here, by name.
// Another language is another file with the same names (the type `Words` below makes
// the compiler say which ones are missing).

export const en = {
  // Commands: the name on the button or in the menu, then what it does.
  "bold": "Bold",
  "bold.help": "Make the selected text bold, or type in bold.",
  "italic": "Italic",
  "italic.help": "Make the selected text italic, or type in italic.",
  "underline": "Underline",
  "underline.help": "Underline the selected text.",
  "strike": "Strikethrough",
  "strike.help": "Strike the selected text through.",
  "code": "Code",
  "code.help": "Show the selected text as computer code.",
  "clearStyle": "Clear formatting",
  "clearStyle.help": "Remove bold, italic, colour and the like from the selected text.",
  "undo": "Undo",
  "undo.help": "Take back the last change.",
  "redo": "Redo",
  "redo.help": "Do again the change that was taken back.",
  "save": "Save",
  "save.help": "Write the document to its file.",
  "exportPdf": "Export as PDF…",
  "exportPdf.help": "Write the pages as a PDF file.",
  "selectAll": "Select all",
  "selectAll.help": "Select the whole document.",
  "zoomIn": "Zoom in",
  "zoomIn.help": "Show the pages larger.",
  "zoomOut": "Zoom out",
  "zoomOut.help": "Show the pages smaller.",
  "zoomReset": "Actual size",
  "zoomReset.help": "Show the pages at the size they print.",
  "open": "Open…",
  "open.help": "Open another document.",
  "toggleOutline": "Outline",
  "toggleOutline.help": "Show or hide the list of sections.",
  "insertFormula": "Formula",
  "insertFormula.help": "Put a formula in the line of text, at the caret.",
  "insertEquation": "Equation",
  "insertEquation.help": "Add an equation on a line of its own, with a number.",
  "toggleInspector": "Properties",
  "toggleInspector.help": "Show or hide the panel of what is selected.",
  "toggleSource": "Source",
  "toggleSource.help": "Show or hide the document as source, beside the pages.",
  "source.title": "Source of the document",
  "palette": "All commands…",
  "palette.help": "Find a command by typing a few letters of its name.",
  "palette.title": "Commands",
  "palette.hint": "What do you want to do?",
  "palette.none": "No command has such a name.",
  "toggleRemarks": "Remarks",
  "toggleRemarks.help": "Show or hide what decker has to say about the document.",

  // The menu bar.
  "menu.file": "File",
  "menu.edit": "Edit",
  "menu.format": "Format",
  "menu.insert": "Insert",
  "menu.view": "View",

  // The kinds of text of a block.
  "shape.title": "Paragraph style",
  "shape.paragraph": "Paragraph",
  "shape.heading1": "Heading 1",
  "shape.heading2": "Heading 2",
  "shape.heading3": "Heading 3",
  "shape.heading": "Heading {level}",
  "shape.bullets": "Bulleted list",
  "shape.numbers": "Numbered list",
  "shape.quote": "Quotation",

  // The start screen.
  "start.title": "decker Write",
  "start.lead": "Scientific documents, typeset as you write.",
  "start.open": "Open a document…",
  "start.failed": "The document could not be opened.",

  // The status bar.
  "status.pages": "{count} pages",
  "status.page": "1 page",
  "status.words": "{count} words",
  "status.word": "1 word",
  "status.modified": "Not saved",
  "status.saved": "Saved",
  "status.zoom": "{percent} %",

  // Panels.
  "outline.title": "Outline",
  "outline.empty": "The document has no sections yet.",
  "remarks.title": "Remarks",
  "remarks.empty": "Nothing to report.",
  "remarks.error": "Error",
  "remarks.warning": "Warning",
  "remarks.note": "Note",

  // The panel of what is selected.
  "inspector.title": "Properties",
  "inspector.empty": "Select a formula, a citation or an equation to see what can be changed. A double click selects one in a line of text.",
  "inspector.formula": "Formula",
  "inspector.equation": "Equation",
  "inspector.citation": "Citation",
  "inspector.reference": "Reference",
  "formula.title": "Typst math",
  "formula.hint": "Enter to finish. For example: E = m c^2, sum_(i=1)^n x_i, alpha/beta.",
  "equation.numbered": "Numbered",
  "block.label": "Label, to refer to it",
  "block.labelHint": "eq:energy",
  "citation.form": "Printed as",
  "citation.parenthetical": "(Author 2020)",
  "citation.narrative": "Author (2020)",
  "citation.yearOnly": "(2020)",
  "citation.locator": "Where in {key}",
  "citation.locatorHint": "p. 12",
  "reference.form": "Printed as",
  "reference.full": "Figure 3",
  "reference.number": "3",
  "reference.page": "The page it is on",

  // Completion after "@".
  "completion.title": "What to refer to",
  "completion.Label": "In this document",
  "completion.Work": "Bibliography",
  "completion.Acronym": "Acronym",
  "completion.Notation": "Notation",

  // Questions and news.
  "recovery.question": "decker stopped before this document was saved. Take the unsaved work back?",
  "recovery.take": "Take it back",
  "recovery.drop": "Drop it",
  "outside.reloaded": "The document changed on disk and was read again.",
  "outside.conflict": "The document changed on disk, and here too.",
  "outside.keep": "Keep mine",
  "outside.reload": "Read the file again",
  "close.unsaved": "This document has changes that are not saved.",
  "page.label": "Page {label}",
} as const;

/** The names of the words: a language is a table with all of them. */
export type Words = Record<keyof typeof en, string>;
