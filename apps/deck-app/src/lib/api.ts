// The calls to the Rust side. One command per user action; every command
// returns the new View, and Rust also emits "view-changed" to every window.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { watchView as watchShowView, presentationKeys } from "$shared";

export interface Rect { x: number; y: number; w: number; h: number }
export interface Crop { left: number; top: number; right: number; bottom: number }
export type Mask = { kind: "rectangle" } | { kind: "ellipse" } | { kind: "rounded_rectangle"; radius: number };

export interface ElementInfo {
  index: number;
  /** The name given to it ("" for none), and what lists show for it. */
  name: string;
  label: string;
  kind: "text" | "image" | "media" | "figure" | "table" | "shape" | "math" | "placeholder" | "outline" | "group";
  rect: Rect;
  /** Degrees clockwise about the box's center, at the viewed click. */
  rotation: number;
  text: string;
  last_step: number;
  size: number;
  crop?: Crop;
  mask?: Mask;
  steps: Step[];
  fill?: string;
  stroke?: { color: string; width: number };
  highlight?: string;
  subsections?: boolean;
  media?: MediaInfo;
  /** Shapes: their kind, and whether a line or arrow is flipped. */
  shape?: "rectangle" | "ellipse" | "line" | "arrow" | "path";
  flip: boolean;
  /** Text boxes and shapes: where their text sits, top to bottom. */
  valign: VAlign;
  /** Text boxes and shapes: the text shrinks when it overflows. */
  autofit: boolean;
  /** Placeholders: their default text style. */
  placeholder?: PlaceholderStyle & { name: string; own?: string[] };
  /** Tables: the cells' texts and fills by row, and the settings. */
  /** Paths: the nodes in slide points (handles as offsets), closed or not. */
  path?: { nodes: import("./paths").PathNode[]; closed: boolean } | null;
  table?: { cells: string[][]; fills: (string | null)[][]; header: boolean; columns: number[]; rects: Rect[][]; spans: [number, number][][] };
}
/** An edit of a table: one cell, the grid, the header, the column widths. */
export type TableEdit =
  | { op: "cell"; row: number; column: number; text: string }
  | { op: "fill"; row: number; column: number; color: string }
  | { op: "add_row" | "add_column" | "remove_row" | "remove_column"; at: number }
  | { op: "header"; on: boolean }
  | { op: "columns"; widths: number[] }
  | { op: "merge"; from: [number, number]; to: [number, number] }
  | { op: "split"; row: number; column: number };
export interface PlaceholderStyle {
  size?: number; bold?: boolean; color?: string; font?: string; align?: Align; bullets?: boolean;
  /** Where the text sits in the box, top to bottom. */
  valign?: VAlign;
  /** Text before the slide's own text in this placeholder ({{ }} variables allowed). */
  prefix?: string;
}

export type Align = "left" | "center" | "right" | "justify";

/** A build step: what changes at click `at`, played over `duration` seconds after `delay`. */
export interface Step {
  at: number;
  set: { x?: number; y?: number; w?: number; h?: number; rotation?: number; opacity?: number; fill?: string; color?: string };
  duration?: number;
  delay?: number;
  easing?: "ease_in_out" | "linear" | "ease_in" | "ease_out";
  /** Within its click: with the effect before it (default), or after it has ended. */
  trigger?: "with" | "after";
  /** Its place among the effects of its click. */
  seq?: number;
}

/** A run style change; absent fields keep their value; size 0, color "" and font "" reset. */
export interface StyleChange {
  bold?: boolean; italic?: boolean; toggle_bold?: boolean; toggle_italic?: boolean;
  size?: number; color?: string; font?: string;
}
export interface ParagraphChange { align?: Align; bullet?: number }
export interface StyleInfo {
  bold: boolean; italic: boolean; size: number | null; color: string | null; font: string | null; align: Align; bullet: number | null;
}
export interface ElementStyle {
  fill?: string; stroke?: string; stroke_width?: number; size?: number; highlight?: string; subsections?: boolean;
  /** Media: "appear" or "button"; loop; sound. */
  play?: "appear" | "button"; looping?: boolean; sound?: boolean;
  /** Lines and arrows: run bottom-left to top-right. */
  flip?: boolean;
  /** Text boxes and shapes: where their text sits, top to bottom. */
  valign?: VAlign;
  /** Text boxes and shapes: shrink the text on overflow. */
  autofit?: boolean;
}
export type VAlign = "top" | "middle" | "bottom";

/** A BibTeX entry: its type, key and fields in file order. */
export interface BibEntry { kind: string; key: string; fields: { name: string; value: string; raw?: boolean }[] }
/** The deck's bibliography, for its editor. */
export interface BibInfo {
  file: string | null;
  saved: boolean;
  editable: boolean;
  entries: (BibEntry & { author: string; problems: string[]; cited: boolean })[];
  types: { kind: string; required: string[]; optional: string[] }[];
}

/** A text written once per format. */
export interface Rendered { latex: string; typst: string }
/** A text written once per language: [language, text] pairs. */
export type Translated = [string, Rendered][];
export interface NStyle { name: string; template: Rendered; description: Translated }
export interface NNotation {
  name: string; group: string; style: string; arguments: number; sort: string; tags: string[];
  symbol: Rendered; description: Translated; units: Rendered;
}
export interface NAcronym {
  name: string; group: string; sort: string; tags: string[];
  short: Translated; long: Translated; description: Translated; abbreviation: boolean;
}
export interface NGroup { key: string; title: Translated }
export interface NotationSet { languages: string[]; styles: NStyle[]; groups: NGroup[]; notations: NNotation[]; acronyms: NAcronym[] }
export type NEntry = ({ kind: "style" } & NStyle) | ({ kind: "notation" } & NNotation) | ({ kind: "acronym" } & NAcronym);
export type NotationEdit =
  | { op: "put"; old: string | null; entry: NEntry }
  | { op: "remove"; name: string }
  | { op: "put_group"; old: string | null; group: NGroup }
  | { op: "remove_group"; key: string }
  | { op: "languages"; languages: string[] };

/** The deck's notations and acronyms (its notations.toml), as the deck uses them. */
export interface NotationsInfo {
  present: boolean;
  languages: string[];
  language: string;
  tags: string[];
  used_tags: string[];
  entries: { name: string; kind: "notation" | "acronym" | "abbreviation"; text: string; description: string; arguments: number }[];
}

/** The deck's Typst setup: notations (preamble, modules of typst/) and bibliography. */
export interface TypstInfo {
  preamble: string;
  modules: string[];
  bibliography: { file: string; style: string } | null;
  keys: string[];
  cited: string[];
  styles: [string, string][];
  saved: boolean;
}
export interface MediaInfo { play: "on_appear" | "button"; looping: boolean; sound: boolean; duration: number | null; poster: string | null }

export interface Theme {
  font?: string; size?: number; color?: string; accent?: string; palette?: string[];
}
export interface ThemeChange {
  font?: string; size?: number; color?: string; accent?: string; palette?: string[];
}
/** `own`: what the edited deck or layout sets; `effective`: with the deck's fallback. */
export interface ThemeInfo { own: Theme; effective: Theme; fonts: string[]; /** On a slide: the theme its fonts and colors come from. */ of_theme?: string | null }

export interface View {
  title: string;
  dir: string;
  width: number;
  height: number;
  slide: number;
  slide_count: number;
  step: number;
  last_step: number;
  svg: string;
  next_svg: string | null;
  notes: string;
  elements: ElementInfo[];
  presenting: boolean;
  /** "", "black" or "white": the audience window shows that instead of the slide. */
  blank: string;
  warnings: string[];
  layouts: string[];
  layout: string | null;
  section: string | null;
  subsection: string | null;
  in_section: string | null;
  in_subsection: string | null;
  starts: { section: string | null; subsection: string | null; clicks: number }[];
  /** The layout shown on the canvas instead of a slide, when editing one. */
  editing_layout: string | null;
  /** The theme under edit, when the canvas shows a theme. */
  editing_theme: string | null;
  /** The layouts by theme; layouts without a theme under "". */
  layout_groups: { theme: string; layouts: string[] }[];
  /** The layout under edit, against its theme. */
  layout_meta: { parent: string | null; hide_theme_elements: boolean; overrides: string[]; themes: string[] } | null;
  /** The theme under edit: the default style of each kind of placeholder. */
  theme_placeholders: (PlaceholderStyle & { name: string })[];
  theme: ThemeInfo;
  can_undo: boolean;
  can_redo: boolean;
  /** The editor shows every element, not the slide at a click. */
  all: boolean;
  /** Unsaved changes. */
  dirty: boolean;
}

/** Character boxes of a text element, in slide points; the last is the caret after the end. */
export interface TextLayout {
  /** The box being edited: the element's, or a table cell's. */
  rect: Rect;
  text: string;
  chars: { x: number; right: number; top: number; bottom: number }[];
}

export const api = {
  open: (path: string) => invoke<View>("open", { path }),
  newDeck: () => invoke<View>("new_deck"),
  save: (path?: string) => invoke<string>("save", { path: path ?? null }),
  exportPptx: (path: string) => invoke<string[]>("export_pptx", { path }),
  /** `slides`: a page per slide; `steps`: a page per build step; `notes`: the handout with notes. */
  exportTypst: (path: string) => invoke<string[]>("export_typst", { path }),
  exportPdf: (path: string, mode: "slides" | "steps" | "notes" = "slides") => invoke<void>("export_pdf", { path, mode }),
  setSection: (section: string | null, subsection: string | null) => invoke<View>("set_section", { section, subsection }),
  setSectionOf: (slide: number, section: string | null, subsection: string | null) =>
    invoke<View>("set_section_of", { slide, section, subsection }),
  getView: () => invoke<View>("get_view"),
  undo: () => invoke<View>("undo"),
  /** The deck's macros (scripts/*.py) and the Python found, if any. */
  listScripts: () => invoke<{ scripts: string[]; python: string | null }>("list_scripts"),
  /** Runs a macro (a name in scripts/ or an absolute path) against the open deck. */
  runScript: (name: string, selection: number[]) =>
    invoke<{ ok: boolean; changed: boolean; stdout: string; stderr: string; python: string }>("run_script", { name, selection }),
  redo: () => invoke<View>("redo"),
  getThumbnails: () => invoke<string[]>("get_thumbnails"),
  navigate: (action: "next" | "prev" | "first" | "last" | "next_slide" | "prev_slide" | "black" | "white") =>
    invoke<View>("navigate", { action }),
  /** Without `step`: the editor's view of every element of the slide. */
  goto: (slide: number, step: number | null = null) => invoke<View>("goto", { slide, step }),
  setRect: (element: number, rect: Rect) => invoke<View>("set_rect", { element, rect }),
  /** Turns an element to `degrees` clockwise at the viewed click. */
  setRotation: (element: number, degrees: number) => invoke<View>("set_rotation", { element, degrees }),
  /** Moves several elements as one undo step. */
  setRects: (rects: [number, Rect][]) => invoke<View>("set_rects", { rects }),
  /** Aligns, distributes, mirrors or reorders elements; returns their indices afterwards. */
  arrange: (indices: number[], op: string) => invoke<number[]>("arrange", { indices, op }),
  setText: (element: number, text: string) => invoke<View>("set_text", { element, text }),
  setNotes: (notes: string) => invoke<View>("set_notes", { notes }),
  /** The size of a drawing's canvas, in points. */
  setCanvas: (width: number, height: number) => invoke<View>("set_canvas", { width, height }),
  setImage: (element: number, crop: Crop, mask: Mask) => invoke<View>("set_image", { element, crop, mask }),
  textLayout: (element: number) => invoke<TextLayout | null>("text_layout", { element }),
  setCaret: (element: number | null, caret: number) => invoke<boolean>("set_caret", { element, caret }),
  textEdit: (element: number, from: number, to: number, insert: string) => invoke<number>("text_edit", { element, from, to, insert }),
  addSlide: () => invoke<View>("add_slide"),
  deleteSlide: () => invoke<View>("delete_slide"),
  duplicateSlide: () => invoke<View>("duplicate_slide"),
  moveSlide: (from: number, to: number) => invoke<View>("move_slide", { from, to }),
  editLayout: (name: string | null) => invoke<View>("edit_layout", { name }),
  /** A layout from a preset: title, content, section, two, compare, title-only, blank. */
  newLayout: (kind = "blank", theme: string | null = null) => invoke<View>("new_layout", { kind, theme }),
  designTree: () => invoke<{ kind: "theme" | "layout"; name: string; theme: string | null; svg: string; used: number }[]>("design_tree"),
  renameLayout: (name: string) => invoke<View>("rename_layout", { name }),
  deleteLayout: () => invoke<View>("delete_layout"),
  /** A placeholder named after its kind: title, subtitle or body. */
  addPlaceholder: (kind: "title" | "subtitle" | "body" = "body") => invoke<View>("add_placeholder", { kind }),
  addOutline: () => invoke<View>("add_outline"),
  addFigure: () => invoke<View>("add_figure"),
  /** A video's poster from a captured frame (PNG as base64), or null to remove it. */
  setPoster: (element: number, data: string | null) => invoke<View>("set_poster", { element, data }),
  /** Adds a table and returns its index. */
  addTable: (rows: number, columns: number) => invoke<number>("add_table", { rows, columns }),
  editTable: (element: number, edit: TableEdit) => invoke<View>("edit_table", { element, edit }),
  /** Aims in-place text editing at a cell of a table. */
  focusCell: (element: number, row: number, column: number) => invoke<void>("focus_cell", { element, row, column }),
  /** Adds a shape and returns its index. */
  addShape: (kind: "rectangle" | "ellipse" | "line" | "arrow") => invoke<number>("add_shape", { kind }),
  stylePlaceholder: (element: number, change: PlaceholderStyle) => invoke<View>("style_placeholder", { element, change }),
  groupElements: (indices: number[]) => invoke<number>("group_elements", { indices }),
  setSteps: (element: number, steps: Step[]) => invoke<View>("set_steps", { element, steps }),
  setTheme: (change: ThemeChange) => invoke<View>("set_theme", { change }),
  ungroupElement: (index: number) => invoke<number>("ungroup_element", { index }),
  styleText: (element: number, from: number | null, to: number | null, change: StyleChange) =>
    invoke<View>("style_text", { element, from, to, change }),
  styleParagraphs: (element: number, from: number | null, to: number | null, change: ParagraphChange) =>
    invoke<View>("style_paragraphs", { element, from, to, change }),
  styleInfo: (element: number, from: number | null, to: number | null) => invoke<StyleInfo>("style_info", { element, from, to }),
  styleElement: (element: number, change: ElementStyle) => invoke<View>("style_element", { element, change }),
  saveLayout: (path: string) => invoke<string>("save_layout", { path }),
  loadLayout: (path: string) => invoke<View>("load_layout", { path }),
  moveStep: (element: number, step: number, to: number, insert: boolean, position: number | null = null) =>
    invoke<View>("move_step", { element, step, to, insert, position }),
  setTrigger: (element: number, step: number, mode: "click" | "with" | "after") => invoke<View>("set_trigger", { element, step, mode }),
  quit: () => invoke<void>("quit"),
  setName: (element: number, name: string) => invoke<View>("set_name", { element, name }),
  addPath: (nodes: import("./paths").PathNode[], closed: boolean) => invoke<number>("add_path", { nodes, closed }),
  setPath: (element: number, nodes: import("./paths").PathNode[], closed: boolean) => invoke<View>("set_path", { element, nodes, closed }),
  setLayoutOf: (slides: number[], name: string | null) => invoke<View>("set_layout_of", { slides, name }),
  editTheme: (name: string | null) => invoke<View>("edit_theme", { name }),
  newTheme: () => invoke<View>("new_theme"),
  renameTheme: (name: string) => invoke<View>("rename_theme", { name }),
  deleteTheme: () => invoke<View>("delete_theme"),
  styleThemePlaceholder: (kind: string, change: PlaceholderStyle) => invoke<View>("style_theme_placeholder", { kind, change }),
  typstInfo: () => invoke<TypstInfo>("typst_info"),
  bibInfo: () => invoke<BibInfo>("bib_info"),
  newBibliography: () => invoke<View>("new_bibliography"),
  bibPut: (old: string | null, entry: BibEntry) => invoke<View>("bib_put", { old, entry }),
  bibDrop: (key: string) => invoke<View>("bib_remove", { key }),
  bibMerge: (text: string) => invoke<string[]>("bib_merge", { text }),
  notationsInfo: () => invoke<NotationsInfo>("notations_info"),
  notationsData: () => invoke<{ set: NotationSet | null; used: string[] }>("notations_data"),
  newNotations: () => invoke<View>("new_notations"),
  editNotations: (edit: NotationEdit) => invoke<View>("edit_notations", { edit }),
  exportNotations: (path: string, target: "nomencl_acro" | "glossaries" = "nomencl_acro") => invoke<void>("export_notations", { path, target }),
  importLatexNotations: (path: string, options: { language?: string; styles?: string[]; group?: string; acronym_group?: string }) =>
    invoke<{ imported: string[]; review: string[]; skipped: string[] }>("import_latex_notations", { path, options }),
  previewMath: (source: string) => invoke<string>("preview_math", { source }),
  importNotations: (path: string) => invoke<View>("import_notations", { path }),
  setNotationUse: (language: string | null, tags: string[] | null) => invoke<View>("set_notation_use", { language, tags }),
  dropNotations: () => invoke<View>("remove_notations"),
  addNotationList: (kind: "nomenclature" | "acronyms") => invoke<View>("add_notation_list", { kind }),
  importTypstModule: (path: string, namespace = false) => invoke<View>("import_typst_module", { path, namespace }),
  setPreamble: (text: string) => invoke<View>("set_preamble", { text }),
  importBibliography: (path: string) => invoke<View>("import_bibliography", { path }),
  setCitationStyle: (style: string) => invoke<View>("set_citation_style", { style }),
  removeBibliography: () => invoke<View>("remove_bibliography"),
  addReferences: () => invoke<View>("add_references"),
  setLayoutTheme: (theme: string | null) => invoke<View>("set_layout_theme", { theme }),
  hideThemeElements: (hide: boolean) => invoke<View>("hide_theme_elements", { hide }),
  resetToTheme: (element: number | null = null, prop: string | null = null) => invoke<View>("reset_to_theme", { element, prop }),
  pushToTheme: (element: number, prop: string) => invoke<View>("push_to_theme", { element, prop }),
  setLayout: (name: string | null) => invoke<View>("set_layout", { name }),
  peekDeck: (path: string) => invoke<string[]>("peek_deck", { path }),
  importSlides: (path: string, indices: number[]) => invoke<View>("import_slides", { path, indices }),
  addText: () => invoke<View>("add_text"),
  /** Adds an image from bytes (base64), centered at (x, y) in slide points when given; returns its index. */
  addImage: (name: string, data: string, x?: number, y?: number) =>
    invoke<number>("add_image", { name, data, x: x ?? null, y: y ?? null }),
  /** Copies elements of the current slide to the system clipboard. */
  copyElements: (indices: number[]) => invoke<void>("copy_elements", { indices }),
  /** Pastes the system clipboard: copied elements or an image (their indices), else its text. */
  paste: () => invoke<{ added: number[]; text: string | null }>("paste"),
  /** Adds an image from a file on disk (a drop); returns its index. */
  addImageFile: (path: string, x?: number, y?: number) => invoke<number>("add_image_file", { path, x: x ?? null, y: y ?? null }),
  deleteElement: (element: number) => invoke<View>("delete_element", { element }),
  startPresentation: (withPresenter = false) => invoke<void>("start_presentation", { withPresenter }),
  stopPresentation: () => invoke<void>("stop_presentation"),
};

/** Calls `cb` with the view now and after every change, until unsubscribed. */
/** The view now and after every change (see the shared `watchView`), typed as the editor's View. */
export function watchView(cb: (v: View) => void): () => void {
  return watchShowView<View>(cb);
}

export function watchThumbnails(cb: (t: string[]) => void): () => void {
  let alive = true;
  api.getThumbnails().then((t) => alive && cb(t));
  const un = listen("deck-changed", async () => {
    const t = await api.getThumbnails();
    if (alive) cb(t);
  });
  return () => {
    alive = false;
    un.then((f) => f());
  };
}

export { presentationKeys };
