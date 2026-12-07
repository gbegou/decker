import type { Pasted } from "./pasteHtml";
// Written documents: the calls to the Rust side and what they return.
// The pages are typeset by Typst after every edit; the geometry of the
// blocks (lines of characters with their x positions) places the caret.
import { invoke } from "@tauri-apps/api/core";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import type { BibEntry, BibInfo, NotationEdit, NotationSet, NotationsInfo } from "./api";

/** A place in the text: a block and an offset in characters. */
export interface Pos { block: number; offset: number }

export interface PageRect { page: number; x: number; y: number; width: number; height: number }
export interface CharLine { page: number; start: number; y: number; height: number; xs: number[] }
/** `pieces`: where the pieces of the text after the first start (the cells of a table, after its caption). */
export interface BlockGeometry { id: number; page: number; rects: PageRect[]; chars: number; lines: CharLine[]; pieces?: number[] }
export interface PaperPage { width: number; height: number; hash: string; columns: [number, number][]; svg: string | null }

/** The document as LaTeX typesets it; `program` is null when no LaTeX is installed. */
export interface LatexPreview {
  program: string | null;
  pages: { width: number; height: number; svg: string }[];
  errors: string[];
  warnings: string[];
  seconds: number;
  folder: string;
}

/** Merged cells of a table: the cell at `row`, `column` spans `rows` rows and `columns` columns. */
export interface Span { row: number; column: number; rows: number; columns: number }
export type ColumnAlign = "left" | "center" | "right" | "justify";
export type BlockKindName = "heading" | "paragraph" | "list_item" | "theorem" | "quote" | "styled" | "equation" | "figure" | "table" | "code" | "raw";
export interface BlockInfo {
  id: number;
  kind: BlockKindName;
  /** The caret moves in its text on the page. */
  text: boolean;
  level: number;
  ordered: boolean;
  /** A numbered item's own number, when the list starts again there. */
  start?: number | null;
  numbered: boolean;
  /** The appendices start at this section. */
  appendix: boolean;
  label: string;
  source: string;
  /** The language of a listing (`python`); empty for plain text. */
  language: string;
  /** A theorem-like block's kind (`lemma`) and name (`Stokes`). */
  theorem: string;
  /** The paragraph style of a styled paragraph (`note`). */
  style: string;
  name: string;
  latex: string;
  src: string;
  width: number;
  /** What a figure's picture shows, for those who cannot see it. */
  alt?: string;
  /** Points cut off a figure's picture: left, bottom, right, top; empty for none. */
  crop?: number[];
  /** A figure or a table on a page of its own turned sideways. */
  landscape?: boolean;
  /** A figure or a table across the columns of a two-column page. */
  wide?: boolean;
  /** A figure's panels, (a), (b)…, side by side; empty for one picture. */
  panels: PanelInfo[];
  rows: string[][];
  header: boolean;
  /** How each column of a table is aligned (left where not given). */
  align: ColumnAlign[];
  /** A table's merged cells. */
  spans: Span[];
  /** The width of each column of a table: a fraction of the text's width, 0 for as wide as its text. */
  widths: number[];
  caption: string;
  /** `null` when unchanged since the last view. */
  geometry: BlockGeometry | null;
}

export interface PanelInfo { src: string; caption: string; label: string }

export interface Author { name: string; affiliations?: number[]; email?: string; corresponding?: boolean }
export interface Meta {
  title: string;
  authors?: Author[];
  affiliations?: string[];
  abstract?: string;
  keywords?: string[];
  date?: string;
  language?: string;
  /** Edits are recorded as tracked changes. */
  track_changes?: boolean;
}
export interface Running { left?: string; center?: string; right?: string }
export interface Layout {
  name: string;
  width: number;
  height: number;
  margins: { top: number; bottom: number; left: number; right: number };
  columns: number;
  gutter: number;
  font?: string | null;
  size: number;
  leading: number;
  justify: boolean;
  indent: number;
  par_spacing?: number | null;
  heading_numbers: boolean;
  /** A Typst numbering pattern: "1.1", "1.1.", "I.A.1", "A.1". */
  heading_numbering?: string;
  heading_font?: string | null;
  /** Level 1, 2 and 3, in points. */
  heading_sizes?: [number, number, number];
  heading_bold: boolean;
  table_caption_above?: boolean;
  page_numbers: boolean;
  /** Absent when the lines are not numbered. */
  line_numbers?: boolean;
  header?: Running;
  footer?: Running;
  /** What captions and references call figures and tables ("Fig."); absent: the language's word. */
  figure_name?: string;
  table_name?: string;
  /** Tables numbered I, II, III… */
  roman_tables?: boolean;
  equations_by_section?: boolean;
  figures_by_section?: boolean;
  /** Level 1 headings are chapters, each starting a page. */
  chapters?: boolean;
  /** The pages before the first numbered level 1 heading are numbered i, ii…, the main matter from 1. */
  roman_front_matter?: boolean;
  endnotes?: boolean;
  two_sided?: boolean;
  watermark?: string;
  title_page?: boolean;
  table_grid?: boolean;
  equation_numbers_left?: boolean;
  /** A Typst numbering pattern for numbered lists: "1.", "1.a.i.", "1)a)i)", "(1)(a)(i)". */
  list_numbering?: string;
  /** Words hyphenated at the end of lines of justified text (true when absent). */
  hyphenate?: boolean;
  /** How footnotes are numbered: `1`, `*`, `a`, `i`. */
  footnote_numbering?: string;
  /** The standard the PDF conforms to (`a-2b`); empty for none. */
  pdf_standard?: string;
  typst_template?: string | null;
  [other: string]: unknown;
}

export interface PaperView {
  open: boolean;
  /** The words the dictionary does not know, and the dictionary of the document's language ("bundled" or its file; null: none). */
  misspelled: Found[];
  dictionary: string | null;
  comments: CommentInfo[];
  name: string;
  path: string;
  dirty: boolean;
  /** A recovery copy newer than the file, offered back: when it was written (seconds since 1970). */
  recovery?: number | null;
  can_undo: boolean;
  can_redo: boolean;
  pages: PaperPage[];
  blocks: BlockInfo[];
  errors: { id: number; message: string }[];
  error: string;
  outline: { id: number; level: number; text: string; page: number }[];
  meta: Meta;
  layout: Layout;
  presets: string[];
  /** The document's Typst definitions, and the paragraph styles they define. */
  definitions: string;
  paragraph_styles: string[];
  labels: string[];
  keys: string[];
  words: number;
  /** The tracked changes of the text (side by side, one). */
  changes: number;
  warnings: string[];
  typst_files: string[];
  template_error?: string | null;
  bibliography: { file: string; style: string } | null;
  /** The citation styles: their Typst name (or CSL file of `typst/`) and what to call them. */
  styles: [string, string][];
  caret: Pos | null;
  anchor: Pos | null;
  select: number | null;
}

export type Kind =
  | { type: "paragraph" }
  | { type: "heading"; level: number }
  | { type: "list_item"; ordered: boolean }
  | { type: "equation" }
  | { type: "theorem"; kind: string }
  | { type: "quote" }
  | { type: "styled"; style: string };

export interface StyleChange { toggle_bold?: boolean; toggle_italic?: boolean; toggle_underline?: boolean; toggle_strike?: boolean; toggle_smallcaps?: boolean; toggle_highlight?: boolean; toggle_script?: "super" | "sub"; bold?: boolean; italic?: boolean; color?: string; size?: number; index?: string | null; style?: string | null }

/** A reply to a comment. */
export interface Reply { text: string; author?: string; date?: string }
/** The style of the selected text: each is on when all of it has it. */
export interface CharacterStyle {
  bold: boolean;
  italic: boolean;
  underline?: boolean;
  strike?: boolean;
  smallcaps?: boolean;
  highlight?: boolean;
  /** Raised or lowered when all of it is. */
  script?: "normal" | "super" | "sub";
  /** The term of the index entry it is in ("": its own words). */
  index?: string | null;
  /** Its character style of the document's own. */
  style?: string | null;
}

/** Words and characters (spaces included, and not). */
export interface Tally {
  words: number;
  characters: number;
  characters_no_spaces: number;
}

/** The word count of a document, by parts, and of the selection when there is one. */
export interface WordCount {
  count: {
    text: Tally;
    abstract_text: Tally;
    footnotes: Tally;
    captions_and_tables: Tally;
    paragraphs: number;
    headings: number;
    equations: number;
    figures: number;
    tables: number;
    citations: number;
  };
  selection: Tally | null;
}

/** A comment on a passage of the text, with where the passage is now (null: its words changed). */
export interface CommentInfo { quote: string; occurrence?: number; text: string; author?: string; date?: string; replies?: Reply[]; resolved?: boolean; place: Found | null }

/** A copy of changes lost when decker stopped. */
export interface Recovery { key: string; title: string; file: string; placed: boolean; time: number }

export type Op =
  | { op: "comment"; from: Pos; to: Pos; text: string; author: string; date: string }
  | { op: "comment_edit"; index: number; text: string }
  | { op: "comment_reply"; index: number; text: string; author: string; date: string }
  | { op: "comment_resolve"; index: number; resolved: boolean }
  | { op: "comment_remove"; index: number }
  | { op: "type"; from: Pos; to: Pos; text: string }
  | { op: "enter"; from: Pos; to: Pos }
  | { op: "page_break"; from: Pos; to: Pos }
  | { op: "landscape"; block: number; on: boolean }
  | { op: "wide"; block: number; on: boolean }
  | { op: "list_start"; block: number; start: number | null }
  | { op: "cell"; at: Pos; back: boolean }
  | { op: "backspace"; at: Pos }
  | { op: "delete_forward"; at: Pos }
  | { op: "kind"; blocks: number[]; kind: Kind }
  | { op: "indent"; blocks: number[]; deeper: boolean }
  | { op: "style"; from: Pos; to: Pos; change: StyleChange }
  | { op: "insert"; after: number | null; what: "paragraph" | "equation" | "table" | "code" | "raw" | "figure" | "drawing" | "nomenclature" | "acronyms" | "contents" | "figures-list" | "tables-list" | "index"; path?: string | null }
  | { op: "remove"; block: number }
  | { op: "move"; block: number; up: boolean }
  | { op: "section"; block: number; before?: number | null; step?: number; level?: number }
  | { op: "label"; block: number; label: string }
  | { op: "track"; on: boolean }
  | { op: "changes"; from?: Pos | null; to?: Pos | null; accept: boolean }
  | { op: "numbered"; block: number; on: boolean }
  | { op: "appendix"; block: number; on: boolean }
  | { op: "theorem_name"; block: number; name: string }
  | { op: "source"; block: number; typst: string; latex?: string | null; language?: string | null }
  | { op: "figure"; block: number; path?: string | null; width?: number | null; alt?: string; crop?: number[] }
  | { op: "panel"; block: number; index?: number | null; path?: string | null; caption?: string | null; label?: string | null; shift?: number; remove?: boolean }
  | { op: "table"; block: number; rows: string[][]; header: boolean; align?: ColumnAlign[]; widths?: number[] }
  | { op: "merge"; block: number; span: Span; split?: boolean }
  | { op: "line"; block: number; at: number; column?: boolean; remove?: boolean }
  | { op: "caption"; block: number; text: string }
  | { op: "meta"; meta: Meta }
  | { op: "layout"; layout: Layout }
  | { op: "definitions"; typst: string }
  | { op: "paste"; from: Pos; to: Pos; after?: number | null; text: string; blocks?: Pasted[]; plain?: boolean }
  | { op: "replace"; query: string; with: string; case: boolean; only: Found | null }
  | { op: "preset"; name: string };

/** An occurrence of a searched text: offsets in characters in a block's text. */
export interface Found { block: number; start: number; end: number }

export type Move = "left" | "right" | "up" | "down" | "home" | "end" | "word_left" | "word_right" | "start" | "finish";

/** What reading a LaTeX document reported. */
export interface ImportReport { source: string; kind: "latex" | "word" | "markdown" | "typst"; folder: string; warnings: string[] }

/** Asks for a LaTeX document and for the folder of the document made of it. */
/** Asks for a LaTeX (`.tex`) or Word (`.docx`) document to import, then for the folder of the document made of it. */
export async function pickImport(kind: "latex" | "word" | "markdown" | "typst"): Promise<{ source: string; folder: string } | null> {
  const source = await openDialog(
    kind === "latex"
      ? { multiple: false, title: "The main .tex file of a LaTeX document", filters: [{ name: "LaTeX", extensions: ["tex", "ltx"] }] }
      : kind === "word"
        ? { multiple: false, title: "A Word document", filters: [{ name: "Word", extensions: ["docx"] }] }
        : kind === "typst"
          ? { multiple: false, title: "The main .typ file of a Typst document", filters: [{ name: "Typst", extensions: ["typ"] }] }
          : { multiple: false, title: "A Markdown document for pandoc", filters: [{ name: "Markdown", extensions: ["md", "markdown", "txt"] }] },
  );
  if (typeof source !== "string") return null;
  const folder = await saveDialog({ defaultPath: source.replace(/\.[^./\\]+$/, ""), title: "A folder for the document (paper.md, its figures and its bibliography)" });
  return folder ? { source, folder } : null;
}

export const paper = {
  create: () => invoke<PaperView>("paper_new"),
  open: (path: string) => invoke<PaperView>("paper_open", { path }),
  /** Reads the LaTeX (`.tex`), Word (`.docx`), pandoc Markdown (`.md`) or Typst (`.typ`) document `source` into the new document folder `folder`, and opens it. */
  importDocument: (source: string, folder: string) => invoke<PaperView>("paper_import", { source, folder }),
  /** The report of the import that made the document: given once. */
  importReport: () => invoke<ImportReport | null>("paper_import_report"),
  save: (path?: string) => invoke<string>("paper_save", { path: path ?? null }),
  close: () => invoke<void>("paper_close"),
  view: (known: string[], fresh: boolean) => invoke<PaperView>("paper_view", { known, fresh }),
  edit: (op: Op, known: string[]) => invoke<PaperView>("paper_edit", { op, known }),
  undo: (redo: boolean, known: string[]) => invoke<PaperView>("paper_undo", { redo, known }),
  move: (from: Pos, how: Move, x: number | null) => invoke<Pos | null>("paper_move", { from, how, x }),
  /** Tells where the caret is (`null` with a selection); true when the pages change with it. */
  caret: (caret: Pos | null) => invoke<boolean>("paper_caret", { caret }),
  hit: (page: number, x: number, y: number) => invoke<Pos | null>("paper_hit", { page, x, y }),
  word: (at: Pos) => invoke<[number, number]>("paper_word", { at }),
  styleInfo: (from: Pos, to: Pos) => invoke<CharacterStyle>("paper_style_info", { from, to }),
  text: (from: Pos, to: Pos) => invoke<string>("paper_text", { from, to }),
  nextChange: (at: Pos, back: boolean) => invoke<[Pos, Pos] | null>("paper_next_change", { at, back }),
  setAuthor: (name: string) => invoke<void>("paper_set_author", { name }),
  find: (query: string, matchCase: boolean) => invoke<Found[]>("paper_find", { query, case: matchCase }),
  /** The misspelled word at `found`, and what could replace it. */
  spellingSuggest: (found: Found) => invoke<[string, string[]]>("paper_spelling_suggest", { found }),
  /** A word is right: kept in the user's words (`save`) or ignored until the app closes. */
  spellingAccept: (word: string, save: boolean) => invoke<void>("paper_spelling_accept", { word, save }),
  /** A Hunspell dictionary (.dic with its .aff) added to the user's; returns its name. */
  addDictionary: (path: string) => invoke<string>("paper_add_dictionary", { path }),
  /** Opens a web or mail address of the document in the browser. */
  openLink: (url: string) => invoke<void>("paper_open_link", { url }),
  /** Keeps a recovery copy of the changes not saved. */
  autosave: () => invoke<void>("paper_autosave"),
  /** Takes the recovery copy offered, or deletes it. */
  restore: (restore: boolean) => invoke<PaperView>("paper_restore", { restore }),
  recoveries: () => invoke<Recovery[]>("paper_recoveries"),
  /** Opens the document of a recovery copy (`open`), or deletes the copy. */
  recover: (key: string, open: boolean) => invoke<PaperView | null>("paper_recover", { key, open }),
  /** `pdf`, `docx` and `markdown` write a file, `latex` and `typst` a folder; returns warnings. */
  export: (kind: "pdf" | "pdf-accepted" | "latex" | "typst" | "docx" | "markdown" | "pandoc", path: string) => invoke<string[]>("paper_export", { kind, path }),
  /** Typesets the document with the LaTeX of the computer; takes seconds. */
  latexPreview: () => invoke<LatexPreview>("paper_latex_preview"),
  bibInfo: () => invoke<BibInfo>("paper_bib_info"),
  newBibliography: () => invoke<void>("paper_new_bibliography"),
  importBibliography: (path: string) => invoke<number>("paper_import_bibliography", { path }),
  /** Copies a Typst template (with the Typst files beside it) into the document and applies it; the number of files copied. */
  addTemplate: (path: string) => invoke<number>("paper_add_template", { path }),
  /** `null` drops the bibliography (its file stays). */
  citationStyle: (style: string | null) => invoke<void>("paper_citation_style", { style }),
  /** Copies a CSL file into the document's `typst/` and cites with it; its title. */
  layoutFrom: (path: string) => invoke<string[]>("paper_layout_from", { path }),
  addCitationStyle: (path: string) => invoke<string>("paper_add_citation_style", { path }),
  bibPut: (old: string | null, entry: BibEntry) => invoke<void>("paper_bib_put", { old, entry }),
  bibDrop: (key: string) => invoke<void>("paper_bib_remove", { key }),
  bibMerge: (text: string) => invoke<string[]>("paper_bib_merge", { text }),
  notationsInfo: () => invoke<NotationsInfo>("paper_notations_info"),
  notationsData: () => invoke<{ set: NotationSet | null; used: string[] }>("paper_notations_data"),
  newNotations: () => invoke<void>("paper_new_notations"),
  importNotations: (path: string) => invoke<number>("paper_import_notations", { path }),
  /** The language and tags the document reads its notations with; `remove` stops using them (the file stays). */
  notationUse: (language: string | null, tags: string[] | null, remove = false) => invoke<void>("paper_notation_use", { language, tags, remove }),
  editNotations: (edit: NotationEdit) => invoke<void>("paper_edit_notations", { edit }),
  exportNotations: (path: string, target: "nomencl_acro" | "glossaries" = "nomencl_acro") => invoke<void>("paper_export_notations", { path, target }),
  importLatexNotations: (path: string, options: { language?: string; styles?: string[]; group?: string; acronym_group?: string }) =>
    invoke<{ imported: string[]; review: string[]; skipped: string[] }>("paper_import_latex_notations", { path, options }),
  previewMath: (source: string) => invoke<string>("paper_preview_math", { source }),
  /** The word count of the document, and of the selection between `from` and `to`. */
  count: (from: Pos | null, to: Pos | null) => invoke<WordCount>("paper_count", { from, to }),
  /** Copies a selection or a block: remembered for pasting here, and put on the clipboard as HTML and text. */
  copy: async (from: Pos | null, to: Pos | null, block: number | null) => {
    const copied = await invoke<{ text: string; html: string }>("paper_copy", { from, to, block });
    await invoke<void>("copy_html", copied);
  },
  /** Opens the drawing of a figure in the slide editor; its file. */
  editDrawing: (block: number) => invoke<string>("paper_edit_drawing", { block }),
  /** Leaves the drawing for the document, saving it or not. */
  closeDrawing: (save: boolean) => invoke<void>("paper_close_drawing", { save }),
  /** The file of the drawing being edited in the slide editor, if one is. */
  drawing: () => invoke<string | null>("paper_drawing"),
  copyText: (text: string) => invoke<void>("copy_text", { text }),
  clipboardText: () => invoke<string>("clipboard_text"),
  /** What a path opens as. */
  kindOf: (path: string) => invoke<"paper" | "deck">("kind_of", { path }),
  quit: () => invoke<void>("quit"),
};

/** Where the caret stands at a place, from the block's geometry. */
export function caretOf(g: BlockGeometry | undefined, offset: number): { page: number; x: number; y: number; height: number } | null {
  if (!g) return null;
  const o = Math.min(offset, g.chars);
  const len = (l: CharLine) => Math.max(0, l.xs.length - 1);
  let line = g.lines.find((l) => l.start <= o && o < l.start + len(l));
  if (!line) {
    for (let i = g.lines.length - 1; i >= 0 && !line; i--) {
      const l = g.lines[i];
      if (l.start <= o && o === l.start + len(l)) line = l;
    }
  }
  if (!line || !line.xs.length) return null;
  return { page: line.page, x: line.xs[o - line.start], y: line.y, height: line.height };
}

/** The rectangles of a block's text between two offsets, by line. */
export function selectionRects(g: BlockGeometry, from: number, to: number): PageRect[] {
  const out: PageRect[] = [];
  for (const l of g.lines) {
    const n = l.xs.length - 1;
    const a = Math.max(from, l.start), b = Math.min(to, l.start + n);
    if (a < b) out.push({ page: l.page, x: l.xs[a - l.start], y: l.y, width: l.xs[b - l.start] - l.xs[a - l.start], height: l.height });
  }
  // Rectangles that touch on one line become one.
  const merged: PageRect[] = [];
  for (const r of out) {
    const last = merged[merged.length - 1];
    if (last && last.page === r.page && Math.abs(last.y - r.y) < 0.5 && Math.abs(last.x + last.width - r.x) < 0.5) last.width = r.x + r.width - last.x;
    else merged.push({ ...r });
  }
  return merged;
}
