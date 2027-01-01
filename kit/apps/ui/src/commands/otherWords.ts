// The other words people type in the command palette for what decker names otherwise: what the
// command is called in another program, or what is in the panel it opens. A person who types
// "margin" has no way to know that margins are in "Document and layout".
//
// The words are shown beside the command they find. A translation replaces them by those its
// readers would type.

import type { CommandId } from "./registry";

/**
 * What is in the panel "Document and layout", with the field each word is about: that field shows and has the keyboard
 * when the panel is found by the word. A name with a dot is a path of the layout (document/fields.ts).
 */
export const DOCUMENT_FIELDS: Readonly<Record<string, string>> = {
  title: "Title",
  author: "Authors",
  affiliation: "Authors",
  abstract: "Summary",
  keywords: "Keywords",
  date: "date",
  journal: "base",
  template: "base",
  "font size": "text.size",
  "text size": "text.size",
  margins: "page.margins.top",
  "paper size": "paper",
  columns: "page.columns",
  justify: "text.justify",
  "line spacing": "text.leading",
  "line numbers": "text.line_numbers",
  "page numbers": "running.page_numbers",
  header: "running.header.left",
  footer: "running.footer.left",
  watermark: "page.watermark",
  "citation style": "citations.style",
  language: "language",
  "math font": "text.math_font",
  "first-line indent": "text.indent",
  "running head": "running.header.left",
  "left-hand pages": "running.left_header.left",
  "two-sided": "page.two_sided",
  binding: "page.two_sided",
  "heading size": "headings.sizes.0",
  "section numbers": "headings.numbered",
  caption: "captions.label",
  "fig. 1": "captions.label",
  separator: "captions.separator",
  "base layout": "base",
  "caption style": "captions.style",
  "caption separator": "captions.separator",
  "cross-reference style": "references.form",
  endnotes: "notes.endnotes",
  editions: "editions",
  nomenclature: "symbols.title",
};

export const OTHER_WORDS: Partial<Record<CommandId, readonly string[]>> = {
  toggleDocument: Object.keys(DOCUMENT_FIELDS),
  toggleInspector: ["align", "alignment", "width", "size", "crop", "caption", "label", "color", "position", "section language"],
  showLabels: ["showkeys", "keys", "index entries"],
  viewEdition: ["dim", "hide solutions", "preview", "variant"],
  onlyIn: ["edition", "tag", "conditional", "hide", "show in"],
  onlyInTalk: ["show in", "edition"],
  onlyInHandout: ["show in", "edition"],
  toggleSource: ["markdown", "typst", "code"],
  toggleSlideSource: ["toml", "typst", "code"],
  chaptersInFiles: ["split", "include", "subfile", "thesis", "parts"],
  openChapter: ["split", "part", "thesis"],
  applyLayouts: ["change theme", "template", "design", "master"],
  editLayouts: ["colors", "fonts", "master", "design"],
  exportPdf: ["print", "handout", "edition", "answer key", "solutions", "booklet"],
  exportWord: ["docx"],
  exportLatex: ["tex"],
  exportPandoc: ["markdown"],
  settings: ["preferences", "options", "author name", "interface language"],
  cut: ["delete", "remove", "move"],
  deleteSelection: ["remove"],
  quit: ["exit"],
  save: ["write"],
  saveAs: ["duplicate", "rename"],
  undo: ["back"],
  insertLibraryPicture: ["image", "photo", "reuse"],
  insertFigure: ["picture", "image", "photo", "graphic"],
  insertPicture: ["image", "photo", "figure"],
  insertDrawing: ["diagram", "shapes", "arrows"],
  insertFormula: ["math", "inline equation"],
  insertFormulaBox: ["math", "equation"],
  insertEquation: ["math", "display formula"],
  insertCitation: ["reference", "cite", "link to figure", "bibliography entry"],
  insertNote: ["endnote", "comment at the foot"],
  insertTable: ["grid", "rows", "columns"],
  insertCode: ["program", "verbatim"],
  insertQuestions: ["exam", "exercise", "pick", "copy", "import", "reuse"],
  newExam: ["test", "midterm", "quiz", "teacher", "booklet"],
  insertExercisePoints: ["question", "sum", "mark", "grade"],
  insertPoints: ["exam", "sum", "mark", "grade", "out of 20"],
  insertAnswer: ["exam", "lines", "box", "squared paper", "student", "question"],
  insertContents: ["summary"],
  chooseShape: ["theorem", "lemma", "proposition", "corollary", "definition", "proof", "solution", "answer", "remark", "example", "quotation", "style"],
  bulletList: ["itemize", "unordered list"],
  numberList: ["enumerate", "ordered list"],
  heading1: ["section", "chapter"],
  heading2: ["subsection"],
  heading3: ["subsubsection"],
  link: ["address", "url", "hyperlink"],
  textColor: ["font color"],
  code: ["monospace", "typewriter"],
  trackChanges: ["suggest", "revisions"],
  addComment: ["note", "annotate"],
  toggleVersions: ["history", "backup", "share", "git"],
  toggleBibliography: ["references", "citations"],
  openBibliography: ["references", "citations"],
  toggleNotations: ["symbols", "acronyms", "nomenclature"],
  openNotations: ["symbols", "acronyms", "nomenclature"],
  zoomReset: ["100 %"],
  toggleSpelling: ["spell check"],
  find: ["search"],
  help: ["keys"],
};

/**
 * The words a command comes first for, before those that have them in their name. In decker Write a picture is put in the
 * text with "Figure…": someone who types "picture" wants that before the picture library, which has the word in its name.
 */
export const FIRST_FOR: Partial<Record<CommandId, readonly string[]>> = {
  insertFigure: ["picture", "image", "photo"],
  // How captions look, and the layout the others start from, are in that panel, and its name says neither.
  toggleDocument: ["caption", "separator", "fig. 1", "base layout"],
};
