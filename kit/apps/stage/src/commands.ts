// The commands of decker Stage for an open presentation.
//
// Each command is described once here; the menus, the toolbar, the shortcuts and the
// command palette read the registry. Their names and help are in the words table
// (kit/apps/ui/src/words/en.ts) under the same id.

import { macroCommands } from "$ui/macros/commands";
import type { Macros } from "$ui/macros/macros.svelte";
import { Registry, type Command, type CommandId } from "$ui/commands/registry";
import { designToEdit, findSlide } from "$ui/slides/model";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import { chosenElements, chosenSlides, nothingIn } from "$ui/slides/selection";
import type { Container } from "$ui/wire/Container";
import type { SlideId } from "$ui/wire/SlideId";
import type { Alignment } from "$ui/wire/Alignment";
import type { CharStyle } from "$ui/wire/CharStyle";
import type { NewElement } from "$ui/wire/NewElement";
import type { StyleChange } from "$ui/wire/StyleChange";
import type { Visibility } from "$ui/wire/Visibility";
import { toggledDraft } from "$ui/slides/visibility";
import type { SlideLanguageTarget } from "$ui/slides/languageChoice";
import { languageCommands } from "./languageCommands";

/** What the commands need from the window besides the presentation. */
export interface Window {
  /** The macros of this presentation: the list, the run, the panel. */
  macros: Macros;
  zoom: number;
  /** Whether the strip of slides shows. */
  sorter: boolean;
  /** Whether the notes of the slide show under it. */
  notes: boolean;
  /** Whether the panel of what is selected shows. */
  inspector: boolean;
  /** Whether the remarks show. */
  remarks: boolean;
  /** Whether the presentation shows as its file, beside the slide. */
  source: boolean;
  /** Whether the command palette is open. */
  palette: boolean;
  /** Whether the slides are being presented on the whole window. */
  presenting: boolean;
  /** Presents with decker Talk: from the first slide, or from the one shown (talk.ts). */
  presentWithTalk: (fromHere: boolean) => void;
  /** What the list of languages that shows is for; `null` when none shows. */
  language: SlideLanguageTarget | null;
  /** Asks which presentation and opens it. */
  open: () => void;
  /** Asks which folder and opens it as a presentation. */
  openFolder: () => void;
  /** Asks where and keeps a copy of the presentation there (a file), opened instead of this one. */
  saveAs: () => void;
  /** Asks where and keeps a copy as a folder, opened instead of this one. */
  saveAsFolder: () => void;
  /** Asks where and makes a new presentation. */
  create: () => void;
  /** Asks for a PowerPoint file and reads it as a new presentation. */
  importFile: () => void;
  /** Opens the box where the person sets their name. */
  settings: () => void;
  /** Asks where and writes a PDF of the handout, of the talk, or of every slide. */
  exportSlidesPdf: () => void;
  exportClicksPdf: () => void;
  exportEverythingPdf: () => void;
  /** Asks where and writes a PowerPoint file. */
  exportPowerPoint: () => void;
  /** Asks for a picture and puts it on the slide. */
  insertPicture: () => void;
}

/** The zoom steps of the canvas: each "zoom in" goes to the next one. */
const ZOOMS = [0.5, 0.67, 0.8, 0.9, 1, 1.25, 1.5, 2, 3];

/** The zoom after a step up (+1) or down (-1). */
export function zoomStep(zoom: number, direction: 1 | -1): number {
  const next = direction > 0 ? ZOOMS.find((step) => step > zoom + 0.001) : ZOOMS.findLast((step) => step < zoom - 0.001);
  return next ?? zoom;
}

/** The registry of decker Stage's commands, for a presentation and its window. */
export function commandsOf(presentation: OpenPresentation, window: Window): Registry {
  const registry = new Registry();
  /** Whether a slide is shown. */
  const shown = (): boolean => presentation.slide !== null;
  /** Whether the canvas shows something to put elements on: a slide, a layout or a theme. */
  const onCanvas = (): boolean => shown() || presentation.design !== null;
  /** The slide shown before layouts were edited, to come back to. */
  let slideBefore: SlideId | null = null;
  /** Goes into editing the layouts (the one of the slide shown first), or back to the slides. */
  const editLayouts = (): void => {
    if (presentation.design !== null) {
      const back = slideBefore !== null && presentation.slides.includes(slideBefore) ? slideBefore : presentation.slides[0];
      if (back !== undefined) presentation.show(back);
      return;
    }
    slideBefore = presentation.slide;
    const design = designToEdit(presentation.model, findSlide(presentation.model, presentation.slide)?.attrs.layout ?? null);
    if (design) presentation.select(nothingIn(design));
  };
  /** Whether elements (or slides) are chosen. */
  const elements = (): boolean => chosenElements(presentation.selection).length > 0;
  const anything = (): boolean => elements() || chosenSlides(presentation.selection).length > 0;
  /** Puts something new on the slide shown, where its kind suits. */
  const insert = (what: NewElement) => () => presentation.run({ type: "InsertElement", value: { what, rect: null } });
  /** A command that lines up the elements selected. */
  const align = (id: "alignLeft" | "alignCenter" | "alignRight" | "alignTop" | "alignMiddle" | "alignBottom", alignment: Alignment) => ({
    id,
    enabled: elements,
    run: () => presentation.run({ type: "Align", value: alignment }),
  });
  /** Whether a text is being typed on the canvas. */
  const inText = (): boolean => presentation.selection?.type === "Text";
  /**
   * Whether a style can be set: on letters selected, at a bare caret (for the letters
   * typed next), or on elements whose whole text it changes.
   */
  const styleable = (): boolean => {
    const selection = presentation.selection;
    if (selection?.type === "Elements") return selection.value.elements.length > 0;
    return selection?.type === "Text";
  };
  /** A command that switches a yes-or-no style, such as bold: as Write's, on the text of a slide. */
  const toggle = (
    id: "bold" | "italic" | "underline" | "strike",
    is: (style: CharStyle) => boolean,
    change: (on: boolean) => StyleChange,
    shortcut: string,
  ) => {
    const now = (): boolean => {
      const style = presentation.text?.style;
      return style ? is(style) : false;
    };
    return { id, shortcut, enabled: styleable, active: now, run: () => presentation.run({ type: "Restyle", value: change(!now()) }) };
  };
  /** Chooses the slide shown in the sorter (unless slides are chosen there), then runs a command on it. */
  const onSlides = (command: () => void) => () => {
    if (chosenSlides(presentation.selection).length === 0 && presentation.slide !== null) {
      presentation.select({ type: "Slides", value: [presentation.slide] });
    }
    command();
  };
  /** The visibility of the first slide chosen, else of the slide shown. */
  const visibilityShown = (): Visibility =>
    findSlide(presentation.model, chosenSlides(presentation.selection)[0] ?? presentation.slide)?.attrs.visibility ??
    "Everywhere";
  /** Gives the slides chosen (or the one shown) a visibility. */
  const setVisibility = (visibility: Visibility): void =>
    presentation.run({ type: "ChangeSlides", value: { type: "Visibility", value: visibility } });
  /** The command that gives the slides chosen a visibility, on when the slide shown has it. */
  const visibilityCommand = (id: CommandId, visibility: Visibility): Command => ({
    id,
    enabled: shown,
    active: () => visibilityShown() === visibility,
    run: onSlides(() => setVisibility(visibility)),
  });

  registry.add(
    // Also when the file was changed by someone else: the person may ask again.
    {
      id: "save",
      shortcut: "Mod+S",
      run: () => presentation.save(),
      enabled: () => presentation.modified || presentation.fileChanged,
      everywhere: true,
    },
    { id: "saveAs", shortcut: "Mod+Shift+S", run: window.saveAs, everywhere: true },
    { id: "saveAsFolder", run: window.saveAsFolder, everywhere: true },
    { id: "openFolder", run: window.openFolder, everywhere: true },
    { id: "newPresentation", shortcut: "Mod+N", run: window.create, everywhere: true },
    { id: "openPresentation", shortcut: "Mod+O", run: window.open, everywhere: true },
    { id: "importPowerPoint", run: window.importFile, everywhere: true },
    { id: "settings", shortcut: "Mod+,", run: window.settings, everywhere: true },
    { id: "exportSlidesPdf", shortcut: "Mod+Shift+E", run: window.exportSlidesPdf, everywhere: true },
    { id: "exportClicksPdf", run: window.exportClicksPdf },
    { id: "exportEverythingPdf", run: window.exportEverythingPdf },
    { id: "exportPowerPoint", run: window.exportPowerPoint },
    { id: "present", shortcut: "Mod+Enter", run: () => (window.presenting = true), enabled: () => presentation.slides.length > 0, everywhere: true },
    { id: "presentTalk", shortcut: "F5", run: () => window.presentWithTalk(false), enabled: () => presentation.slides.length > 0, everywhere: true },
    { id: "presentTalkHere", shortcut: "Shift+F5", run: () => window.presentWithTalk(true), enabled: () => presentation.slides.length > 0, everywhere: true },
    { id: "undo", shortcut: "Mod+Z", run: () => presentation.undo(), enabled: () => presentation.undoName !== null },
    { id: "redo", shortcut: "Mod+Shift+Z", run: () => presentation.redo(), enabled: () => presentation.redoName !== null },
    { id: "cut", shortcut: "Mod+X", run: () => void presentation.cut(), enabled: anything },
    { id: "copy", shortcut: "Mod+C", run: () => void presentation.copy(), enabled: anything },
    { id: "paste", shortcut: "Mod+V", run: () => void presentation.paste(), enabled: onCanvas },
    { id: "duplicate", shortcut: "Mod+D", run: () => presentation.run({ type: "Duplicate" }), enabled: anything },
    { id: "deleteSelection", run: () => presentation.run({ type: "Delete" }), enabled: anything },
    {
      id: "selectAllElements",
      shortcut: "Mod+A",
      enabled: onCanvas,
      run: () => {
        // While a text is typed, its whole text.
        if (inText()) return presentation.input({ type: "SelectAll" });
        const slide = presentation.slide;
        const container: Container | null = presentation.design ?? (slide === null ? null : { type: "Slide", value: slide });
        if (container === null) return;
        const elements = presentation.frames.filter((frame) => frame.group === null).map((frame) => frame.element);
        presentation.select({ type: "Elements", value: { container, elements } });
      },
    },
    {
      id: "newSlide",
      shortcut: "Mod+Shift+N",
      run: () => {
        const layout = findSlide(presentation.model, presentation.slide)?.attrs.layout ?? null;
        presentation.run({ type: "AddSlide", value: { layout } });
      },
    },
    toggle("bold", (style) => style.bold, (on) => ({ type: "Bold", value: on }), "Mod+B"),
    toggle("italic", (style) => style.italic, (on) => ({ type: "Italic", value: on }), "Mod+I"),
    toggle("underline", (style) => style.underline, (on) => ({ type: "Underline", value: on }), "Mod+U"),
    toggle("strike", (style) => style.strike, (on) => ({ type: "Strike", value: on }), "Mod+Shift+X"),
    { id: "clearStyle", shortcut: "Mod+\\", enabled: styleable, run: () => presentation.run({ type: "Restyle", value: { type: "Clear" } }) },
    { id: "duplicateSlide", enabled: shown, run: onSlides(() => presentation.run({ type: "Duplicate" })) },
    { id: "deleteSlide", enabled: shown, run: onSlides(() => presentation.run({ type: "Delete" })) },
    {
      id: "draftSlide",
      enabled: shown,
      active: () => visibilityShown() === "Draft",
      run: onSlides(() => setVisibility(toggledDraft(visibilityShown()))),
    },
    visibilityCommand("visibilityEverywhere", "Everywhere"),
    visibilityCommand("visibilityTalkOnly", "TalkOnly"),
    visibilityCommand("visibilityHandoutOnly", "HandoutOnly"),
    visibilityCommand("visibilityDraft", "Draft"),
    { id: "insertTextBox", shortcut: "Mod+Shift+T", enabled: onCanvas, run: insert({ type: "Text" }) },
    { id: "insertRectangle", enabled: onCanvas, run: insert({ type: "Shape", value: "Rectangle" }) },
    { id: "insertEllipse", enabled: onCanvas, run: insert({ type: "Shape", value: "Ellipse" }) },
    { id: "insertLine", enabled: onCanvas, run: insert({ type: "Shape", value: "Line" }) },
    { id: "insertArrow", enabled: onCanvas, run: insert({ type: "Shape", value: "Arrow" }) },
    { id: "insertPicture", enabled: onCanvas, run: window.insertPicture },
    { id: "insertSlideTable", enabled: onCanvas, run: insert({ type: "Table", value: { rows: 3, columns: 3 } }) },
    { id: "insertFormulaBox", enabled: onCanvas, run: insert({ type: "Formula", value: { source: "E = m c^2" } }) },
    { id: "bringToFront", enabled: elements, run: () => presentation.run({ type: "Reorder", value: "Front" }) },
    { id: "sendToBack", enabled: elements, run: () => presentation.run({ type: "Reorder", value: "Back" }) },
    { id: "groupElements", shortcut: "Mod+G", enabled: elements, run: () => presentation.run({ type: "Group" }) },
    { id: "ungroupElements", shortcut: "Mod+Shift+G", enabled: elements, run: () => presentation.run({ type: "Ungroup" }) },
    align("alignLeft", "Left"),
    align("alignCenter", "Center"),
    align("alignRight", "Right"),
    align("alignTop", "Top"),
    align("alignMiddle", "Middle"),
    align("alignBottom", "Bottom"),
    { id: "zoomIn", shortcut: "Mod+=", run: () => (window.zoom = zoomStep(window.zoom, 1)), everywhere: true },
    { id: "zoomOut", shortcut: "Mod+-", run: () => (window.zoom = zoomStep(window.zoom, -1)), everywhere: true },
    { id: "zoomReset", shortcut: "Mod+0", run: () => (window.zoom = 1), everywhere: true },
    { id: "editLayouts", run: editLayouts, active: () => presentation.design !== null, enabled: () => presentation.model !== null },
    { id: "toggleSorter", run: () => (window.sorter = !window.sorter), active: () => window.sorter },
    { id: "toggleNotes", run: () => (window.notes = !window.notes), active: () => window.notes },
    { id: "toggleInspector", run: () => (window.inspector = !window.inspector), active: () => window.inspector },
    { id: "toggleRemarks", run: () => (window.remarks = !window.remarks), active: () => window.remarks },
    {
      id: "toggleSlideSource",
      shortcut: "Mod+Alt+S",
      run: () => (window.source = !window.source),
      active: () => window.source,
      everywhere: true,
    },
    { id: "palette", shortcut: "Mod+Shift+P", run: () => (window.palette = true), everywhere: true },
    ...languageCommands(presentation, window),
    ...macroCommands(window.macros),
  );
  return registry;
}
