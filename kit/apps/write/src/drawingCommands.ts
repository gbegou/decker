// The commands of decker Write while a drawing is edited on the canvas.
//
// A drawing is a presentation of one slide, so these are decker Stage's commands for
// the elements of a slide, with the same ids (and so the same words and shortcuts),
// run on the drawing's own session. Its undo and redo are the drawing's, not the
// document's. Their names and help are in the words table (kit/apps/ui/src/words/en.ts).

import { Registry } from "$ui/commands/registry";
import { toggled } from "$ui/document/format";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import { chosenElements } from "$ui/slides/selection";
import { starter } from "$ui/slides/starters";
import type { CharStyle } from "$ui/wire/CharStyle";
import type { NewElement } from "$ui/wire/NewElement";
import type { StyleChange } from "$ui/wire/StyleChange";

/** What the commands need from the window besides the drawing. */
export interface DrawingWindow {
  /** Asks for a picture and puts it in the drawing. */
  insertPicture: () => void;
  /** Saves the drawing and goes back to the text of the document. */
  close: () => void;
}

/** The registry of the commands of a drawing being edited. */
export function drawingCommandsOf(drawing: OpenPresentation, window: DrawingWindow): Registry {
  const registry = new Registry();
  /** Whether elements are chosen. */
  const elements = (): boolean => chosenElements(drawing.selection).length > 0;
  /** Puts something new in the drawing, where its kind suits. */
  const insert = (what: NewElement) => () => drawing.run({ type: "InsertElement", value: { what, rect: null } });
  /** Whether a style can be set: on letters, at a caret for those typed next, or on elements whose whole text it changes. */
  const styleable = (): boolean => {
    const selection = drawing.selection;
    if (selection?.type === "Elements") return selection.value.elements.length > 0;
    return selection?.type === "Text";
  };
  /** A command that switches a yes-or-no style, such as bold. */
  const toggle = (
    id: "bold" | "italic" | "underline" | "strike",
    is: (style: CharStyle) => boolean,
    change: StyleChange,
    shortcut: string,
  ) => {
    const now = (): boolean => {
      const style = drawing.text?.style;
      return style ? is(style) : false;
    };
    return { id, shortcut, enabled: styleable, active: now, run: () => drawing.run({ type: "Restyle", value: toggled(change) }) };
  };

  registry.add(
    { id: "closeDrawing", shortcut: "Mod+Enter", run: window.close, everywhere: true },
    { id: "save", shortcut: "Mod+S", run: () => drawing.save(), everywhere: true },
    { id: "undo", shortcut: "Mod+Z", run: () => drawing.undo(), enabled: () => drawing.undoName !== null || drawing.holding },
    { id: "redo", shortcut: "Mod+Shift+Z", run: () => drawing.redo(), enabled: () => drawing.redoName !== null },
    { id: "cut", shortcut: "Mod+X", run: () => void drawing.cut(), enabled: elements },
    { id: "copy", shortcut: "Mod+C", run: () => void drawing.copy(), enabled: elements },
    { id: "paste", shortcut: "Mod+V", run: () => void drawing.paste() },
    { id: "duplicate", shortcut: "Mod+D", run: () => drawing.run({ type: "Duplicate" }), enabled: elements },
    { id: "deleteSelection", run: () => drawing.run({ type: "Delete" }), enabled: elements },
    toggle("bold", (style) => style.bold, { type: "Bold", value: true }, "Mod+B"),
    toggle("italic", (style) => style.italic, { type: "Italic", value: true }, "Mod+I"),
    toggle("underline", (style) => style.underline, { type: "Underline", value: true }, "Mod+U"),
    toggle("strike", (style) => style.strike, { type: "Strike", value: true }, "Mod+Shift+X"),
    { id: "insertTextBox", shortcut: "Mod+Shift+T", run: insert({ type: "Text" }) },
    { id: "insertRectangle", run: insert({ type: "Shape", value: "Rectangle" }) },
    { id: "insertEllipse", run: insert({ type: "Shape", value: "Ellipse" }) },
    { id: "insertLine", run: insert({ type: "Shape", value: "Line" }) },
    { id: "insertArrow", run: insert({ type: "Shape", value: "Arrow" }) },
    { id: "insertPicture", run: window.insertPicture },
    { id: "insertFormulaBox", run: insert({ type: "Formula", value: { source: "E = m c^2" } }) },
    { id: "insertChart", run: insert({ type: "Typst", value: { source: starter("chart") } }) },
    { id: "bringToFront", enabled: elements, run: () => drawing.run({ type: "Reorder", value: "Front" }) },
    { id: "sendToBack", enabled: elements, run: () => drawing.run({ type: "Reorder", value: "Back" }) },
  );
  return registry;
}
