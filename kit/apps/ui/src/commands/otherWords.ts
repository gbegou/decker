// The other words people type in the command palette for what decker names otherwise: what the
// command is called in another program, or what is in the panel it opens. A person who types
// "margin" has no way to know that margins are in "Document and layout".
//
// The words are shown beside the command they find. A translation replaces them by those its
// readers would type.

import type { CommandId } from "./registry";

export const OTHER_WORDS: Partial<Record<CommandId, readonly string[]>> = {
  toggleDocument: [
    "title", "author", "affiliation", "abstract", "keywords", "date", "journal", "template", "font size", "text size", "margins",
    "paper size", "columns", "justify", "line spacing", "line numbers", "page numbers", "header", "footer", "watermark", "citation style", "language",
  ],
  toggleInspector: ["align", "alignment", "width", "size", "crop", "caption", "label", "color", "position"],
  showLabels: ["showkeys", "keys", "index entries"],
  toggleSource: ["markdown", "typst", "code"],
  toggleSlideSource: ["toml", "typst", "code"],
  chaptersInFiles: ["split", "include", "subfile", "thesis", "parts"],
  exportPdf: ["print"],
  exportWord: ["docx"],
  exportLatex: ["tex"],
  exportPandoc: ["markdown"],
  settings: ["preferences", "options", "author name"],
  cut: ["delete", "remove", "move"],
  deleteSelection: ["remove"],
  closeFile: ["exit", "quit"],
  save: ["write"],
  saveAs: ["duplicate", "rename"],
  undo: ["back"],
  insertFigure: ["picture", "image", "photo", "graphic"],
  insertPicture: ["image", "photo", "figure"],
  insertDrawing: ["diagram", "shapes", "arrows"],
  insertFormula: ["math", "inline equation"],
  insertFormulaBox: ["math", "equation"],
  insertEquation: ["math", "display formula"],
  insertCitation: ["reference", "cite", "link to figure"],
  insertNote: ["endnote", "comment at the foot"],
  insertTable: ["grid", "rows", "columns"],
  insertCode: ["program", "verbatim"],
  insertContents: ["summary"],
  chooseShape: ["theorem", "lemma", "proposition", "corollary", "definition", "proof", "remark", "example", "quotation", "style"],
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
