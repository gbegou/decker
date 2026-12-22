// The commands of decker Write for an open document.
//
// Each command is described once here; the toolbar, the shortcuts and (later) the
// menus read the registry. Their names and help are in the words table
// (kit/apps/ui/src/words/en.ts) under the same id.

import { Registry } from "$ui/commands/registry";
import { macroCommands } from "$ui/macros/commands";
import type { Macros } from "$ui/macros/macros.svelte";
import type { OpenDocument } from "$ui/document/open.svelte";
import { passageOf } from "$ui/document/review";
import type { Panels } from "$ui/panels/panels.svelte";
import { cellOf, emptyTable, tableCommand, type TableAction } from "$ui/document/tables";
import type { CharStyle } from "$ui/wire/CharStyle";
import type { StyleChange } from "$ui/wire/StyleChange";
import { formatCommands, type FormatWindow } from "./formatCommands";
import { insertCommands, type InsertWindow } from "./insertCommands";
import { languageCommands, type LanguageWindow } from "./languageCommands";

/** What the commands need from the window besides the document. */
export interface Window extends FormatWindow, InsertWindow, LanguageWindow {
  zoom: number;
  outline: boolean;
  remarks: boolean;
  /** Whether the document is also shown as source, beside the pages. */
  source: boolean;
  /** Whether the panel of what is selected shows. */
  inspector: boolean;
  /**
   * The panel of what is selected, from F4 or the status bar: opens it with the keyboard in
   * it, or takes the keyboard to it when it shows; when the keyboard is in it already, gives
   * the keyboard back to the page (the panel stays and follows the caret).
   */
  toggleProperties: () => void;
  /** Puts a formula in the line and opens its panel. */
  insertFormula: () => void;
  /** Adds an equation and opens its panel. */
  insertEquation: () => void;
  /** Whether the panel of the title block and the layout shows. */
  whole: boolean;
  /** Whether the list of tracked changes and comments shows. */
  review: boolean;
  /** Whether the list of versions shows. */
  versions: boolean;
  /** The panels that can have a window of their own: the managers (bibliography, notations). */
  panels: Panels;
  /** The macros of this document: the list, the run, the panel. */
  macros: Macros;
  /** Whether the document records edits as tracked changes. */
  tracking: boolean;
  /** How many tracked changes the document has. */
  changes: number;
  /** Opens the field of a new comment on the selected text. */
  comment: () => void;
  /** Adds a block of code and opens its panel. */
  insertCode: () => void;
  /** Asks for a picture and adds a figure with it. */
  insertFigure: () => void;
  /** Makes a new drawing, adds a figure with it and opens it on the canvas. */
  insertDrawing: () => void;
  /** Opens the drawing of the selected figure on the canvas. */
  editDrawing: () => void;
  /** The drawing of the selected figure, `null` when no such figure is selected. */
  drawing: string | null;
  /** Whether the bar of find and replace shows. */
  find: boolean;
  /** Whether the command palette is open. */
  palette: boolean;
  /** Whether the page of keyboard shortcuts is open. */
  help: boolean;
  /** Puts the diagnostics on the clipboard and shows them (Help menu). */
  diagnostics: () => void;
  /** Asks where and keeps a copy of the document there, opened instead of this one. */
  saveAs: () => void;
  /** Asks where and keeps a copy as a folder, opened instead of this one. */
  saveAsFolder: () => void;
  /** Asks which folder and opens it as a document instead of this one. */
  openFolder: () => void;
  /** Asks where and writes the PDF. */
  exportPdf: () => void;
  /** Asks where and writes the document as a Typst project. */
  exportTypst: () => void;
  exportLatex: () => void;
  exportWord: () => void;
  exportPandoc: () => void;
  /** Asks for a Word file a co-author sent back and merges it. */
  mergeWord: () => void;
  /** Asks which document and opens it. */
  open: () => void;
  /** Asks where and makes a new document. */
  create: () => void;
  /** Asks for a file of another format and reads it as a new document. */
  importFile: () => void;
  /** Opens the box where the person sets their name. */
  settings: () => void;
}

/** The zoom steps: each "zoom in" goes to the next one. */
const ZOOMS = [0.5, 0.67, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 3];

/** The zoom after a step up (+1) or down (-1). */
export function zoomStep(zoom: number, direction: 1 | -1): number {
  const next = direction > 0 ? ZOOMS.find((step) => step > zoom + 0.001) : ZOOMS.findLast((step) => step < zoom - 0.001);
  return next ?? zoom;
}

export function commandsOf(document: OpenDocument, window: Window): Registry {
  const registry = new Registry();
  /** The style at the selection, as the session last told. */
  const style = (): CharStyle | undefined => document.shown?.style;
  /** A command that switches a yes-or-no style, such as bold. */
  const toggle = (
    id: "bold" | "italic" | "underline" | "strike" | "code",
    is: (style: CharStyle) => boolean,
    change: (on: boolean) => StyleChange,
    shortcut?: string,
  ) => ({
    id,
    shortcut,
    active: () => (style() ? is(style()!) : false),
    run: () => document.input({ type: "Style", value: change(!(style() ? is(style()!) : false)) }),
  });

  /** Whether something is selected: text, or a whole block. */
  const selected = (): boolean => {
    const selection = document.shown?.selection;
    if (selection?.type === "Block") return true;
    if (selection?.type !== "Text") return false;
    return JSON.stringify(selection.value.anchor) !== JSON.stringify(selection.value.focus);
  };

  /** A command of the Table menu: it needs the caret in a cell. */
  const inTable = (id: TableAction) => ({
    id,
    enabled: () => cellOf(document.shown?.selection) !== null,
    run: () => {
      const cell = cellOf(document.shown?.selection);
      if (cell) document.run(tableCommand(id, cell));
    },
  });

  registry.add(
    {
      id: "save",
      shortcut: "Mod+S",
      run: () => document.save(),
      // Also when the file was changed by someone else: the person may ask again.
      enabled: () => document.modified || document.fileChanged,
      everywhere: true,
    },
    { id: "saveAs", shortcut: "Mod+Shift+S", run: window.saveAs, everywhere: true },
    { id: "saveAsFolder", run: window.saveAsFolder, everywhere: true },
    { id: "openFolder", run: window.openFolder, everywhere: true },
    { id: "newDocument", shortcut: "Mod+N", run: window.create, everywhere: true },
    { id: "open", shortcut: "Mod+O", run: window.open, everywhere: true },
    { id: "importFile", run: window.importFile, everywhere: true },
    { id: "settings", shortcut: "Mod+,", run: window.settings, everywhere: true },
    { id: "exportPdf", shortcut: "Mod+Shift+E", run: window.exportPdf, everywhere: true },
    { id: "exportTypst", run: window.exportTypst },
    { id: "exportLatex", run: window.exportLatex },
    { id: "exportWord", run: window.exportWord },
    { id: "exportPandoc", run: window.exportPandoc },
    { id: "mergeWord", run: window.mergeWord },
    {
      id: "undo",
      shortcut: "Mod+Z",
      run: () => document.input({ type: "Undo" }),
      enabled: () => document.undoName !== null,
    },
    {
      id: "redo",
      shortcut: "Mod+Shift+Z",
      run: () => document.input({ type: "Redo" }),
      enabled: () => document.redoName !== null,
    },
    { id: "cut", shortcut: "Mod+X", run: () => void document.cut(), enabled: selected },
    { id: "copy", shortcut: "Mod+C", run: () => void document.copy(), enabled: selected },
    { id: "paste", shortcut: "Mod+V", run: () => void document.paste() },
    { id: "pastePlain", shortcut: "Mod+Shift+V", run: () => void document.paste("plain") },
    { id: "pasteSource", run: () => void document.paste("source") },
    { id: "find", shortcut: "Mod+F", run: () => (window.find = true), everywhere: true },
    { id: "selectAll", shortcut: "Mod+A", run: () => document.input({ type: "SelectAll" }) },
    toggle("bold", (s) => s.bold, (on) => ({ type: "Bold", value: on }), "Mod+B"),
    toggle("italic", (s) => s.italic, (on) => ({ type: "Italic", value: on }), "Mod+I"),
    toggle("underline", (s) => s.underline, (on) => ({ type: "Underline", value: on }), "Mod+U"),
    toggle("strike", (s) => s.strike, (on) => ({ type: "Strike", value: on }), "Mod+Shift+X"),
    toggle("code", (s) => s.code, (on) => ({ type: "Code", value: on }), "Mod+E"),
    { id: "clearStyle", shortcut: "Mod+\\", run: () => document.input({ type: "Style", value: { type: "Clear" } }) },
    ...formatCommands(document, window),
    ...languageCommands(document, window),
    { id: "insertFormula", shortcut: "Mod+M", run: window.insertFormula },
    { id: "insertEquation", shortcut: "Mod+Shift+M", run: window.insertEquation },
    { id: "insertNote", shortcut: "Mod+Alt+F", run: () => document.input({ type: "PutNote" }) },
    { id: "insertCode", run: window.insertCode },
    ...insertCommands(document, window),
    { id: "insertFigure", run: window.insertFigure },
    { id: "insertDrawing", run: window.insertDrawing },
    { id: "editDrawing", enabled: () => window.drawing !== null, run: window.editDrawing },
    { id: "insertTable", run: () => document.input({ type: "PutBlock", value: emptyTable(3, 3) }) },
    inTable("rowAbove"),
    inTable("rowBelow"),
    inTable("columnLeft"),
    inTable("columnRight"),
    inTable("removeRow"),
    inTable("removeColumn"),
    {
      id: "trackChanges",
      shortcut: "Mod+Shift+T",
      run: () => document.run({ type: "SetTracking", value: !window.tracking }),
      active: () => window.tracking,
    },
    {
      id: "acceptAll",
      run: () => document.run({ type: "Decide", value: { scope: { type: "All" }, decision: "Accept" } }),
      enabled: () => window.changes > 0,
    },
    {
      id: "rejectAll",
      run: () => document.run({ type: "Decide", value: { scope: { type: "All" }, decision: "Reject" } }),
      enabled: () => window.changes > 0,
    },
    {
      id: "addComment",
      shortcut: "Mod+Alt+M",
      run: window.comment,
      enabled: () => passageOf(document.shown?.selection) !== null,
    },
    { id: "toggleDocument", run: () => (window.whole = !window.whole), active: () => window.whole },
    { id: "toggleVersions", run: () => (window.versions = !window.versions), active: () => window.versions },
    // The bibliography manager.
    { id: "toggleBibliography", run: () => window.panels.show("bibliography"), active: () => window.panels.isDocked("bibliography") },
    { id: "newWork", run: () => window.panels.create("bibliography") },
    // The notation manager.
    { id: "toggleNotations", run: () => window.panels.show("notations"), active: () => window.panels.isDocked("notations") },
    { id: "newNotation", run: () => window.panels.create("notations") },
    ...macroCommands(window.macros),
    { id: "toggleReview", run: () => (window.review = !window.review), active: () => window.review },
    // Mod+= is subscript, as in the old decker; Mod++ is the plus key without Shift.
    { id: "zoomIn", shortcut: "Mod++", run: () => (window.zoom = zoomStep(window.zoom, 1)), everywhere: true },
    { id: "zoomOut", shortcut: "Mod+-", run: () => (window.zoom = zoomStep(window.zoom, -1)), everywhere: true },
    { id: "zoomReset", shortcut: "Mod+0", run: () => (window.zoom = 1), everywhere: true },
    {
      id: "toggleInspector",
      run: () => (window.inspector = !window.inspector),
      active: () => window.inspector,
    },
    // F4, as the properties of Visual Studio and others: see `toggleProperties`.
    { id: "properties", shortcut: "F4", run: () => window.toggleProperties(), everywhere: true },
    { id: "toggleOutline", run: () => (window.outline = !window.outline), active: () => window.outline },
    {
      id: "toggleSource",
      shortcut: "Mod+Alt+S",
      run: () => (window.source = !window.source),
      active: () => window.source,
      everywhere: true,
    },
    { id: "help", shortcut: "F1", run: () => (window.help = true), everywhere: true },
    { id: "copyDiagnostics", run: () => window.diagnostics(), everywhere: true },
    { id: "palette", shortcut: "Mod+Shift+P", run: () => (window.palette = true), everywhere: true },
    { id: "toggleRemarks", run: () => (window.remarks = !window.remarks), active: () => window.remarks },
  );
  return registry;
}
