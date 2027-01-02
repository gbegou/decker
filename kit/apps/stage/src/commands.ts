// The commands of decker Stage for an open presentation.
//
// Each command is described once here; the menus, the toolbar, the shortcuts and the
// command palette read the registry. Their names and help are in the words table
// (kit/apps/ui/src/words/en.ts) under the same id.

import { diagnosisCommands } from "$ui/diagnosis/commands";
import { macroCommands } from "$ui/macros/commands";
import type { Macros } from "$ui/macros/macros.svelte";
import type { Panels } from "$ui/panels/panels.svelte";
import type { WayBack } from "$ui/commands/panes";
import { opensOf, Registry, type Command, type CommandId } from "$ui/commands/registry";
import { toggled } from "$ui/document/format";
import { designToEdit, findSlide, layoutAfter } from "$ui/slides/model";
import { DRAFT, HANDOUT, TALK, toggled as withTag } from "$ui/document/editions.svelte";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import { chosenElements, chosenSlides, isCaret, nothingIn } from "$ui/slides/selection";
import type { Container } from "$ui/wire/Container";
import type { SlideId } from "$ui/wire/SlideId";
import type { CharStyle } from "$ui/wire/CharStyle";
import type { StyleChange } from "$ui/wire/StyleChange";
import type { SlideLanguageTarget } from "$ui/slides/languageChoice";
import { formatCommands, type FormatWindow } from "$ui/commands/format";
import { arrangeCommands, REPEATABLE, type ArrangeWindow } from "./arrangeCommands";
import { insertCommands, type InsertWindow } from "./insertCommands";
import { languageCommands } from "./languageCommands";
import { tableCommands } from "./tableCommands";
import { pathCommands, type PathWindow } from "./pathCommands";
import { reuseCommands, type ReuseWindow } from "./reuseCommands";

/** What the commands need from the window besides the presentation. */
export interface Window extends InsertWindow, ArrangeWindow, ReuseWindow, PathWindow, FormatWindow {
  /** The macros of this presentation: the list, the run, the panel. */
  macros: Macros;
  /** The panel of the notations, beside the slide or in a window of its own. */
  panels: Panels;
  zoom: number;
  /** Whether the strip of slides shows. */
  sorter: boolean;
  /** Whether the notes of the slide show under it. */
  notes: boolean;
  /** Whether the panel of what is selected shows. */
  inspector: boolean;
  /** Shows or closes it because the person asked for that, which a small window remembers. */
  showInspector: (isOpen: boolean) => void;
  /** Takes the keyboard to that panel, which opens; from the panel, back to the slide. */
  toggleProperties: () => void;
  /** Where a click goes between F4 and what it does (panes.ts). */
  propertiesKey: WayBack;
  /** Takes the keyboard to the next panel of the window, or the one before. */
  movePane: (forward: boolean) => void;
  /** Whether the comments and the proposed changes show. */
  review: boolean;
  /** Whether the find and replace bar shows. */
  find: boolean;
  /** Whether the versions show. */
  versions: boolean;
  /** Whether the problems show. */
  problems: boolean;
  /** Whether the presentation shows as its file, beside the slide. */
  source: boolean;
  /** How many times the source of the selection was asked for: the panel shows it again each time. */
  sought: number;
  /** Whether the command palette is open. */
  palette: boolean;
  /** Whether the slides are being presented on the whole window. */
  presenting: boolean;
  /** Whether the list of the editions to see the slides in is open. */
  editions: boolean;
  /** Gives the keyboard to the field that says which editions the slides are in. */
  onlyIn: () => void;
  /** Presents in this window the edition seen, or the talk. */
  present: () => void;
  /** Presents with decker Talk: from the first slide, or from the one shown (talk.ts). */
  presentWithTalk: (fromHere: boolean) => void;
  /** What the list of languages that shows is for; `null` when none shows. */
  language: SlideLanguageTarget | null;
  /** Asks which presentation and opens it. */
  open: () => void;
  /** Asks which folder and opens it as a presentation. */
  openFolder: () => void;
  /** Closes the file, once its changes are saved or dropped, and shows the start screen. */
  close: () => void;
  /** Quits the app; `null` where there is none to quit, in a browser. */
  quit: (() => void) | null;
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
  /** Opens the box that asks of which slides and how, then where, and writes the PDF. */
  exportPdf: () => void;
  /** Asks where and writes a PowerPoint file, pictures of the slides, or a Typst project. */
  exportPowerPoint: () => void;
  exportPng: () => void;
  exportSvg: () => void;
  exportTypst: () => void;
  /** Whether the page of keys (F1) shows. */
  help: boolean;
  /** Whether the box of the PDF export is open. */
  pdf: boolean;
}

/** The inserts that put a tool in hand: doing them "again" would draw nothing. */
const HELD: readonly CommandId[] = ["insertFreehand", "insertPath"];

/** The zoom steps of the canvas: each "zoom in" goes to the next one. */
const ZOOMS = [0.5, 0.67, 0.8, 0.9, 1, 1.25, 1.5, 2, 3];

/** The zoom after a step up (+1) or down (-1). */
export function zoomStep(zoom: number, direction: 1 | -1): number {
  const next = direction > 0 ? ZOOMS.find((step) => step > zoom + 0.001) : ZOOMS.findLast((step) => step < zoom - 0.001);
  return next ?? zoom;
}

/** The registry of decker Stage's commands, for a presentation and its window. */
export function commandsOf(presentation: OpenPresentation, window: Window): Registry {
  const registry = new Registry(presentation.order);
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
    id: "bold" | "italic" | "underline" | "strike" | "code",
    is: (style: CharStyle) => boolean,
    change: StyleChange,
    shortcut: string,
  ) => {
    const now = (): boolean => {
      const style = presentation.text?.style;
      return style ? is(style) : false;
    };
    return { id, shortcut, enabled: styleable, active: now, run: () => presentation.run({ type: "Restyle", value: toggled(change) }) };
  };
  /** Chooses the slide shown in the sorter (unless slides are chosen there), then runs a command on it. */
  const onSlides = (command: () => void) => () => {
    if (chosenSlides(presentation.selection).length === 0 && presentation.slide !== null) {
      presentation.select({ type: "Slides", value: [presentation.slide] });
    }
    command();
  };
  /** The tags of the first slide chosen, else of the slide shown. */
  const tagsShown = (): string[] =>
    findSlide(presentation.model, chosenSlides(presentation.selection)[0] ?? presentation.slide)?.attrs.only ?? [];
  /** The command that has the slides chosen only where a tag says, or no longer; on when the slide shown has the tag. */
  const onlyInCommand = (id: CommandId, tag: string): Command => ({
    id,
    enabled: shown,
    active: () => tagsShown().includes(tag),
    run: onSlides(() => presentation.run({ type: "ChangeSlides", value: { type: "Only", value: withTag(tagsShown(), tag) } })),
  });

  registry.add(
    // Also when the file was changed by someone else: the person may ask again.
    {
      id: "save",
      shortcut: "Mod+S",
      run: () => presentation.save(),
      enabled: () => presentation.modified || presentation.fileChanged || presentation.macro !== null,
      everywhere: true,
    },
    { id: "saveAs", shortcut: "Mod+Shift+S", run: window.saveAs, everywhere: true },
    { id: "saveAsFolder", run: window.saveAsFolder, everywhere: true },
    { id: "openFolder", run: window.openFolder, everywhere: true },
    { id: "closeFile", shortcut: "Mod+W", run: window.close, everywhere: true },
    { id: "newPresentation", shortcut: "Mod+N", run: window.create, everywhere: true },
    { id: "openPresentation", shortcut: "Mod+O", run: window.open, everywhere: true },
    { id: "importPowerPoint", run: window.importFile, everywhere: true },
    { id: "settings", shortcut: "Mod+,", run: window.settings, everywhere: true, opens: true },
    { id: "quit", shortcut: "Mod+Q", run: () => window.quit?.(), enabled: () => window.quit !== null, everywhere: true },
    { id: "exportPdf", shortcut: "Mod+Shift+E", also: ["Mod+P"], run: window.exportPdf, everywhere: true, opens: true },
    { id: "exportPowerPoint", run: window.exportPowerPoint },
    { id: "exportPng", run: window.exportPng },
    { id: "exportSvg", run: window.exportSvg },
    { id: "exportTypst", run: window.exportTypst },
    { id: "present", shortcut: "Mod+Enter", run: window.present, enabled: () => presentation.slides.length > 0, everywhere: true, opens: true },
    { id: "presentTalk", shortcut: "F5", run: () => window.presentWithTalk(false), enabled: () => presentation.slides.length > 0, everywhere: true },
    { id: "presentTalkHere", shortcut: "Shift+F5", run: () => window.presentWithTalk(true), enabled: () => presentation.slides.length > 0, everywhere: true },
    { id: "undo", about: () => presentation.undoName, shortcut: "Mod+Z", run: () => presentation.undo(), enabled: () => presentation.undoName !== null || presentation.holding },
    { id: "redo", about: () => presentation.redoName, shortcut: "Mod+Shift+Z", run: () => presentation.redo(), enabled: () => presentation.redoName !== null },
    { id: "cut", shortcut: "Mod+X", run: () => void presentation.cut(), enabled: anything },
    { id: "copy", shortcut: "Mod+C", run: () => void presentation.copy(), enabled: anything },
    { id: "paste", shortcut: "Mod+V", run: () => void presentation.paste(), enabled: onCanvas },
    { id: "pastePlain", shortcut: "Mod+Shift+V", run: () => void presentation.paste("plain"), enabled: onCanvas },
    { id: "duplicate", shortcut: "Mod+D", run: () => presentation.run({ type: "Duplicate" }), enabled: anything },
    { id: "deleteSelection", run: () => presentation.run({ type: "Delete" }), enabled: anything },
    { id: "find", shortcut: "Mod+F", run: () => (window.find = true), everywhere: true, atOnce: true, opens: true },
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
      // From the notes too: one writes those of a slide, then goes on with the next.
      everywhere: true,
      before: window.typeNext,
      run: () => {
        const layout = layoutAfter(presentation.model, presentation.slide);
        presentation.run({ type: "AddSlide", value: { layout } });
      },
    },
    toggle("bold", (style) => style.bold, { type: "Bold", value: true }, "Mod+B"),
    toggle("italic", (style) => style.italic, { type: "Italic", value: true }, "Mod+I"),
    toggle("underline", (style) => style.underline, { type: "Underline", value: true }, "Mod+U"),
    toggle("strike", (style) => style.strike, { type: "Strike", value: true }, "Mod+Shift+X"),
    toggle("code", (style) => style.code, { type: "Code", value: true }, "Mod+E"),
    ...formatCommands(
      {
        style: () => presentation.text?.style,
        enabled: styleable,
        selected: () => styleable() && !isCaret(presentation.selection),
        change: (value) => presentation.run({ type: "Restyle", value }),
      },
      window,
    ),
    { id: "clearStyle", shortcut: "Mod+\\", enabled: styleable, run: () => presentation.run({ type: "Restyle", value: { type: "Clear" } }) },
    { id: "duplicateSlide", enabled: shown, run: onSlides(() => presentation.run({ type: "Duplicate" })) },
    { id: "deleteSlide", enabled: shown, run: onSlides(() => presentation.run({ type: "Delete" })) },
    onlyInCommand("onlyInTalk", TALK),
    onlyInCommand("onlyInHandout", HANDOUT),
    onlyInCommand("slideDraft", DRAFT),
    { id: "onlyIn", enabled: shown, opens: true, run: onSlides(window.onlyIn) },
    { id: "viewEdition", run: () => (window.editions = true), active: () => presentation.seen !== null },
    { id: "zoomIn", shortcut: "Mod++", run: () => (window.zoom = zoomStep(window.zoom, 1)), everywhere: true },
    { id: "zoomOut", shortcut: "Mod+-", run: () => (window.zoom = zoomStep(window.zoom, -1)), everywhere: true },
    { id: "zoomReset", shortcut: "Mod+0", run: () => (window.zoom = 1), everywhere: true },
    { id: "editLayouts", run: editLayouts, active: () => presentation.design !== null, enabled: () => presentation.model !== null },
    { id: "toggleSorter", run: () => (window.sorter = !window.sorter), active: () => window.sorter },
    { id: "toggleNotes", run: () => (window.notes = !window.notes), active: () => window.notes },
    { id: "toggleInspector", run: () => window.showInspector(!window.inspector), active: () => window.inspector },
    { id: "properties", shortcut: "F4", before: window.propertiesKey.asked, run: () => window.toggleProperties(), everywhere: true, opens: "perhaps" },
    { id: "nextPane", shortcut: "F6", run: () => window.movePane(true), everywhere: true, opens: "perhaps" },
    { id: "previousPane", shortcut: "Shift+F6", run: () => window.movePane(false), everywhere: true, opens: "perhaps" },
    { id: "toggleReview", run: () => (window.review = !window.review), active: () => window.review },
    { id: "toggleNotations", run: () => window.panels.show("notations"), active: () => window.panels.isDocked("notations") },
    { id: "newNotation", run: () => window.panels.create("notations") },
    { id: "toggleVersions", run: () => (window.versions = !window.versions), active: () => window.versions },
    { id: "toggleProblems", run: () => (window.problems = !window.problems), active: () => window.problems },
    {
      id: "toggleSlideSource",
      shortcut: "Mod+Alt+S",
      run: () => (window.source = !window.source),
      active: () => window.source,
      everywhere: true,
    },
    { id: "showInSource", run: () => ((window.source = true), window.sought++), enabled: () => presentation.slide !== null },
    { id: "palette", shortcut: "Mod+Shift+P", run: () => (window.palette = true), everywhere: true, atOnce: true, opens: true },
    { id: "help", shortcut: "F1", run: () => (window.help = true), everywhere: true, opens: true },
    ...diagnosisCommands(),
    ...insertCommands(presentation, window),
    ...arrangeCommands(presentation, window),
    ...languageCommands(presentation, window),
    ...reuseCommands(presentation, window),
    ...tableCommands(presentation),
    ...pathCommands(presentation, window),
    ...macroCommands(window.macros),
  );
  repeatable(registry);
  return registry;
}

/**
 * Makes the commands that act on what is selected (and the inserts) remembered when
 * they run, and adds "Repeat" (Mod+Y), which runs the last of them again: duplicate,
 * then repeat, makes a row of copies. After an undo the same keys redo, as in PowerPoint and in the other apps.
 */
function repeatable(registry: Registry): void {
  let last: Command | null = null;
  const redo = registry.get("redo");
  const redoes = (): boolean => redo.enabled?.() === true;
  const ids = registry.all().map((command) => command.id).filter((id) => REPEATABLE.includes(id) || (id.startsWith("insert") && !HELD.includes(id)));
  for (const id of ids) {
    const command = registry.get(id);
    registry.add({ ...command, run: () => ((last = command), command.run()) });
  }
  registry.add({ id: "repeatLast", shortcut: "Mod+Y", enabled: () => redoes() || last !== null, opens: () => !redoes() && opensOf(last), run: () => (redoes() ? redo.run() : last?.run()) });
}
