// The commands of decker Write for an open document.
//
// Each command is described once here; the toolbar, the shortcuts and (later) the
// menus read the registry. Their names and help are in the words table
// (kit/apps/ui/src/words/en.ts) under the same id.

import { say } from "$ui/words/words";
import { Registry, type CommandId } from "$ui/commands/registry";
import { diagnosisCommands } from "$ui/diagnosis/commands";
import { macroCommands } from "$ui/macros/commands";
import type { Macros } from "$ui/macros/macros.svelte";
import type { WayBack } from "$ui/commands/panes";
import type { OpenDocument } from "$ui/document/open.svelte";
import { toggled } from "$ui/document/format";
import { passageOf } from "$ui/document/review";
import type { Panels } from "$ui/panels/panels.svelte";
import { cellOf, emptyTable, tableCommand, type TableAction, mergeAt, widerMerge } from "$ui/document/tables";
import type { CharStyle } from "$ui/wire/CharStyle";
import type { StyleChange } from "$ui/wire/StyleChange";
import { formatCommands, type FormatWindow } from "$ui/commands/format";
import { libraryCommands } from "$ui/library/commands";
import { insertCommands, type InsertWindow } from "./insertCommands";
import { languageCommands, type LanguageWindow } from "./languageCommands";

/** The commands about the file itself: their keys work while a drawing is on the canvas too. */
export const OF_THE_FILE = ["closeFile", "quit", "newDocument", "open"] as const satisfies readonly CommandId[];

/** What the commands need from the window besides the document. */
export interface Window extends FormatWindow, InsertWindow, LanguageWindow {
  /** The zoom the person chose; `null` until then: `fits`. */
  zoom: number | null;
  /** The size the pages print at, or smaller so that their whole width shows (Pages.svelte says it). */
  fits: number;
  outline: boolean;
  problems: boolean;
  /** Whether the document is also shown as source, beside the pages. */
  source: boolean;
  /** How many times the source of the selection was asked for: the panel shows it again each time. */
  sought: number;
  /** Whether the panel of what is selected shows. */
  inspector: boolean;
  /**
   * The panel of what is selected, from F4 or the status bar: opens it with the keyboard in
   * it, or takes the keyboard to it when it shows; when the keyboard is in it already, gives
   * the keyboard back to the page (the panel stays and follows the caret).
   */
  toggleProperties: () => void;
  /** Where a click goes between F4 and what it does (panes.ts). */
  propertiesKey: WayBack;
  /** Gives the keyboard to a panel that was just opened, by the name of its pane (panes.ts). */
  entered: (pane: string) => void;
  /** Takes the keyboard to the next panel of the window, or the one before. */
  movePane: (forward: boolean) => void;
  /** Puts a formula in the line and opens its panel. */
  insertFormula: () => void;
  /** Adds an equation and opens its panel. */
  insertEquation: () => void;
  /** Asks for a `.bib` file and adds its entries to the bibliography. */
  addBibEntries: () => void;
  /** Starts naming what to refer to at the caret, as `@` does. */
  insertCitation: () => void;
  /** Whether the panel of the title block and the layout shows. */
  whole: boolean;
  /** Shows that panel, at the field another word of the palette is about. */
  openDocument: (word: string) => void;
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
  /** Selects the next tracked change, or the one before. */
  gotoChange: (forward: boolean) => void;
  /** Opens the list of the kinds of paragraph, in the toolbar. */
  chooseShape: () => void;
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
  /** Whether the list of the editions to see the pages in is open. */
  editions: boolean;
  /** Gives the keyboard to the field that says which editions the selected blocks are in. */
  onlyIn: () => void;
  /** Whether the box of the PDF export is open. */
  pdf: boolean;
  /** Whether the page of keyboard shortcuts is open. */
  help: boolean;
  /** Asks where and keeps a copy of the document there, opened instead of this one. */
  saveAs: () => void;
  /** Asks where and keeps a copy as a folder, opened instead of this one. */
  saveAsFolder: () => void;
  /** Asks which folder and opens it as a document instead of this one. */
  openFolder: () => void;
  /** Closes the file, once its changes are saved or dropped, and shows the start screen. */
  close: () => void;
  /** Quits the app; `null` where there is none to quit, in a browser. */
  quit: (() => void) | null;
  /** Opens the box that asks how, then where, and writes the PDF. */
  exportPdf: () => void;
  /** Asks where and writes the document as a Typst project. */
  exportTypst: () => void;
  exportLatex: () => void;
  exportWord: () => void;
  exportPandoc: () => void;
  /** Asks for a Word file a co-author sent back and merges it. */
  mergeWord: () => void;
  /** Shows the whole document, from a chapter that is open alone. */
  openMain: () => void;
  /** Opens a chapter alone, by its file, in a window of its own. */
  openChapter: (file: string) => void;
  /** Asks which document and opens it. */
  open: () => void;
  /** Asks where and makes a new document. */
  create: () => void;
  /** Asks where and makes a new exam. */
  createExam: () => void;
  /** Shows the questions of another document, to copy some. */
  insertQuestions: () => void;
  /** Asks for a file of another format and reads it as a new document. */
  importFile: () => void;
  /** Opens the box where the person sets their name. */
  settings: () => void;
}

/** The commands of the Table menu on the cell of the caret, in its order; `|` draws a line. */
export const TABLE_MENU: (CommandId | "|")[] = [
  "rowAbove", "rowBelow", "columnLeft", "columnRight", "|", "removeRow", "removeColumn", "|", "mergeRight", "mergeDown", "splitCell",
];

/** The zoom steps: each "zoom in" goes to the next one. */
const ZOOMS = [0.5, 0.67, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 3];

/** The zoom after a step up (+1) or down (-1). */
export function zoomStep(zoom: number, direction: 1 | -1): number {
  const next = direction > 0 ? ZOOMS.find((step) => step > zoom + 0.001) : ZOOMS.findLast((step) => step < zoom - 0.001);
  return next ?? zoom;
}

export function commandsOf(document: OpenDocument, window: Window): Registry {
  const registry = new Registry(document.order);
  /** Whether the document is whole: what is common to its chapters is not changed from one of them. */
  const whole = (): boolean => !document.chapter;
  /** The style at the selection, as the session last told. */
  const style = (): CharStyle | undefined => document.shown?.style;
  /** A command that switches a yes-or-no style, such as bold. */
  const toggle = (
    id: "bold" | "italic" | "underline" | "strike" | "code",
    is: (style: CharStyle) => boolean,
    change: StyleChange,
    shortcut?: string,
  ) => ({
    id,
    shortcut,
    active: () => (style() ? is(style()!) : false),
    run: () => document.input({ type: "Style", value: toggled(change) }),
  });

  /** Whether something is selected: text, or a whole block. */
  const selected = (): boolean => {
    const selection = document.shown?.selection;
    if (selection?.type === "Block") return true;
    if (selection?.type !== "Text") return false;
    return JSON.stringify(selection.value.anchor) !== JSON.stringify(selection.value.focus);
  };

  /** Whether words are selected, not a whole block. */
  const inWords = (): boolean => document.shown?.selection.type === "Text" && selected();

  /** Merges the cell of the caret with the next, or splits it: the table is asked for first. */
  const joinCells = async (way: "right" | "down" | "split"): Promise<void> => {
    const cell = cellOf(document.shown?.selection);
    const kind = cell && (await document.block(cell.block))?.kind;
    if (!cell || !kind || kind.type !== "Table") return;
    if (way === "split") {
      const merged = mergeAt(kind.value, cell);
      if (merged) document.run({ type: "UnmergeCells", value: { block: cell.block, row: merged.row, column: merged.column } });
      else document.refused = say("splitCell.none");
      return;
    }
    const merge = widerMerge(kind.value, cell, way);
    if (merge) document.run({ type: "MergeCells", value: { block: cell.block, merge } });
    else document.refused = say("mergeCells.none");
  };
  const inCell = (): boolean => cellOf(document.shown?.selection) !== null;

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
      enabled: () => document.modified || document.fileChanged || document.macro !== null,
      everywhere: true,
    },
    // A Typst project is a file among others of its folder: decker does not know which to copy.
    { id: "saveAs", shortcut: "Mod+Shift+S", run: window.saveAs, enabled: () => !document.sourceOnly && whole(), everywhere: true },
    { id: "saveAsFolder", run: window.saveAsFolder, enabled: () => !document.sourceOnly && whole(), everywhere: true },
    { id: "openFolder", run: window.openFolder, everywhere: true },
    { id: "openMain", run: window.openMain, enabled: () => !whole(), everywhere: true },
    { id: "closeFile", shortcut: "Mod+W", run: window.close, everywhere: true },
    { id: "newDocument", shortcut: "Mod+N", run: window.create, everywhere: true },
    { id: "newExam", run: window.createExam, everywhere: true },
    { id: "open", shortcut: "Mod+O", run: window.open, everywhere: true },
    { id: "importFile", run: window.importFile, everywhere: true },
    { id: "settings", shortcut: "Mod+,", run: window.settings, everywhere: true, opens: true },
    { id: "quit", shortcut: "Mod+Q", run: () => window.quit?.(), enabled: () => window.quit !== null, everywhere: true },
    { id: "exportPdf", shortcut: "Mod+Shift+E", also: ["Mod+P"], run: window.exportPdf, everywhere: true, opens: true },
    { id: "exportTypst", run: window.exportTypst },
    { id: "exportLatex", run: window.exportLatex },
    { id: "exportWord", run: window.exportWord },
    { id: "exportPandoc", run: window.exportPandoc, enabled: whole },
    { id: "insertQuestions", run: window.insertQuestions, opens: true },
    { id: "mergeWord", run: window.mergeWord, enabled: whole },
    {
      id: "undo",
      about: () => document.undoName,
      shortcut: "Mod+Z",
      run: () => {
        // What a field holds is a change too: it is the one to take back.
        document.flush();
        document.input({ type: "Undo" });
      },
      enabled: () => document.undoName !== null || document.holding,
    },
    {
      id: "redo",
      about: () => document.redoName,
      shortcut: "Mod+Shift+Z",
      also: ["Mod+Y"],
      run: () => document.input({ type: "Redo" }),
      enabled: () => document.redoName !== null,
    },
    { id: "cut", shortcut: "Mod+X", run: () => void document.cut(), enabled: selected },
    { id: "copy", shortcut: "Mod+C", run: () => void document.copy(), enabled: selected },
    { id: "paste", shortcut: "Mod+V", run: () => void document.paste() },
    { id: "pastePlain", shortcut: "Mod+Shift+V", run: () => void document.paste("plain") },
    { id: "pasteSource", run: () => void document.paste("source") },
    { id: "find", shortcut: "Mod+F", run: () => (window.find = true), everywhere: true, atOnce: true, opens: true },
    { id: "selectAll", shortcut: "Mod+A", run: () => document.input({ type: "SelectAll" }) },
    toggle("bold", (s) => s.bold, { type: "Bold", value: true }, "Mod+B"),
    toggle("italic", (s) => s.italic, { type: "Italic", value: true }, "Mod+I"),
    toggle("underline", (s) => s.underline, { type: "Underline", value: true }, "Mod+U"),
    toggle("strike", (s) => s.strike, { type: "Strike", value: true }, "Mod+Shift+X"),
    toggle("code", (s) => s.code, { type: "Code", value: true }, "Mod+E"),
    { id: "clearStyle", shortcut: "Mod+\\", run: () => document.input({ type: "Style", value: { type: "Clear" } }) },
    ...formatCommands({ style, enabled: () => true, selected: inWords, change: (value) => document.input({ type: "Style", value }) }, window),
    ...languageCommands(document, window),
    { id: "insertFormula", shortcut: "Mod+M", run: window.insertFormula, opens: true },
    { id: "insertEquation", shortcut: "Mod+Shift+M", run: window.insertEquation, opens: true },
    { id: "addBibEntries", run: window.addBibEntries },
    { id: "insertCitation", shortcut: "Mod+Shift+R", run: window.insertCitation },
    { id: "insertNote", shortcut: "Mod+Alt+F", run: () => document.input({ type: "PutNote" }) },
    { id: "insertCode", run: window.insertCode },
    ...insertCommands(document, window),
    { id: "chooseShape", run: window.chooseShape },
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
    { id: "mergeRight", enabled: inCell, run: () => void joinCells("right") },
    { id: "mergeDown", enabled: inCell, run: () => void joinCells("down") },
    { id: "splitCell", enabled: inCell, run: () => void joinCells("split") },
    {
      id: "trackChanges",
      shortcut: "Mod+Shift+T",
      run: () => {
        // Changes that nobody signs are of no use to who reviews them.
        if (!window.tracking && document.author === "") window.settings();
        document.run({ type: "SetTracking", value: !window.tracking });
      },
      active: () => window.tracking,
      enabled: whole,
      // It asks for the name first.
      opens: () => !window.tracking && document.author === "",
    },
    { id: "nextChange", run: () => window.gotoChange(true), enabled: () => window.changes > 0 },
    { id: "previousChange", run: () => window.gotoChange(false), enabled: () => window.changes > 0 },
    { id: "updateNumbers", shortcut: "F9", enabled: () => document.numbersOnDemand, run: () => document.updateNumbers(), everywhere: true },
    {
      id: "numbersOnDemand",
      run: () => document.run({ type: "SetNumbersOnDemand", value: !document.numbersOnDemand }),
      active: () => document.numbersOnDemand,
      enabled: whole,
    },
    {
      id: "chaptersInFiles",
      run: () => document.keepChapters(document.chapters.in_files < document.chapters.all),
      enabled: () => whole() && document.chapters.all > 0,
      active: () => document.chapters.all > 0 && document.chapters.in_files === document.chapters.all,
    },
    {
      id: "openChapter",
      run: () => {
        const file = document.shown?.chapter_file;
        if (file) window.openChapter(file);
      },
      enabled: () => whole() && Boolean(document.shown?.chapter_file),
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
      opens: true,
      enabled: () => passageOf(document.shown?.selection) !== null,
    },
    {
      id: "toggleDocument",
      // Open already, it gets the keyboard: closing it would look as if the command had done nothing.
      run: () => ((window.whole = true), window.entered("whole")),
      runFor: window.openDocument,
      active: () => window.whole,
    },
    { id: "toggleVersions", run: () => ((window.versions = !window.versions), window.entered("versions")), active: () => window.versions },
    // The bibliography manager.
    { id: "toggleBibliography", run: () => (window.panels.show("bibliography"), window.entered("bibliography")), active: () => window.panels.isDocked("bibliography") },
    ...libraryCommands(document),
    { id: "newBibEntry", run: () => window.panels.create("bibliography") },
    // The notation manager.
    { id: "toggleNotations", run: () => (window.panels.show("notations"), window.entered("notations")), active: () => window.panels.isDocked("notations") },
    { id: "newNotation", run: () => window.panels.create("notations") },
    ...macroCommands(window.macros),
    { id: "toggleReview", run: () => (window.review = !window.review), active: () => window.review },
    // Mod+= is subscript; Mod++ is the plus key without Shift.
    { id: "zoomIn", shortcut: "Mod++", run: () => (window.zoom = zoomStep(window.zoom ?? window.fits, 1)), everywhere: true },
    { id: "zoomOut", shortcut: "Mod+-", run: () => (window.zoom = zoomStep(window.zoom ?? window.fits, -1)), everywhere: true },
    { id: "zoomReset", shortcut: "Mod+0", run: () => (window.zoom = null), everywhere: true },
    {
      id: "toggleInspector",
      run: () => (window.inspector = !window.inspector),
      active: () => window.inspector,
    },
    // F4, as the properties of Visual Studio and others: see `toggleProperties`.
    { id: "properties", shortcut: "F4", before: window.propertiesKey.asked, run: () => window.toggleProperties(), everywhere: true, opens: "perhaps" },
    { id: "nextPane", shortcut: "F6", run: () => window.movePane(true), everywhere: true, opens: "perhaps" },
    { id: "previousPane", shortcut: "Shift+F6", run: () => window.movePane(false), everywhere: true, opens: "perhaps" },
    { id: "toggleOutline", run: () => (window.outline = !window.outline), active: () => window.outline },
    {
      id: "toggleSource",
      shortcut: "Mod+Alt+S",
      run: () => (window.source = !window.source),
      active: () => window.source,
      everywhere: true,
    },
    {
      id: "showInSource",
      run: () => ((window.source = true), window.sought++),
      enabled: () => document.shown !== null && document.shown.selection.type !== "Nothing",
    },
    { id: "viewEdition", run: () => (window.editions = true), active: () => document.edition.chosen !== null },
    { id: "onlyIn", run: window.onlyIn, enabled: () => (document.shown?.selection.type ?? "Nothing") !== "Nothing", opens: true },
    { id: "showLabels", run: () => document.labels.toggle(), active: () => document.labels.on },
    { id: "help", shortcut: "F1", run: () => (window.help = true), everywhere: true, opens: true },
    ...diagnosisCommands(),
    { id: "palette", shortcut: "Mod+Shift+P", run: () => (window.palette = true), everywhere: true, atOnce: true, opens: true },
    { id: "toggleProblems", run: () => (window.problems = !window.problems), active: () => window.problems },
  );
  return registry;
}
