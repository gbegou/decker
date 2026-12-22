// The commands of decker Stage's Insert menu: every kind of element, the ready-made
// shapes, the Typst elements with their starters, the slides made for a purpose (plan,
// section, references) and the fields of the footer.
//
// Kept apart from commands.ts so that each file stays short; `commandsOf` adds these to
// the registry with the others. What each puts on the slide, and where, is decided by the
// session (`decker-slides/src/edit/insert.rs`), so a script inserts the same.

import type { Command, CommandId } from "$ui/commands/registry";
import { findSlide } from "$ui/slides/model";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import { starter, type Starter } from "$ui/slides/starters";
import type { Field } from "$ui/wire/Field";
import type { NewElement } from "$ui/wire/NewElement";
import type { NewSlide } from "$ui/wire/NewSlide";
import type { Polygon } from "$ui/wire/Polygon";

/** What these commands need from the window. */
export interface InsertWindow {
  /** Asks for a picture and puts it on the slide. */
  insertPicture: () => void;
  /** Asks for a video (or an animated picture) and puts it on the slide. */
  insertVideo: () => void;
}

/** The ready-made shapes, each with its command. */
export const POLYGONS: [CommandId, Polygon][] = [
  ["insertTriangle", "Triangle"],
  ["insertDiamond", "Diamond"],
  ["insertPentagon", "Pentagon"],
  ["insertHexagon", "Hexagon"],
  ["insertStar", "Star"],
  ["insertCallout", "Callout"],
  ["insertBlockArrow", "BlockArrow"],
];

/** The Typst elements, each with its command and its starter. */
const TYPST: [CommandId, Starter][] = [
  ["insertTypstFigure", "figure"],
  ["insertPlot", "plot"],
  ["insertCodeListing", "code"],
];

/** The commands of the Insert menu. */
export function insertCommands(presentation: OpenPresentation, window: InsertWindow): Command[] {
  /** Whether a slide is shown. */
  const shown = (): boolean => presentation.slide !== null;
  /** Whether the canvas shows something to put elements on: a slide, a layout or a theme. */
  const onCanvas = (): boolean => shown() || presentation.design !== null;
  /** Puts something new on the slide shown, where its kind suits. */
  const insert = (what: NewElement) => () => presentation.run({ type: "InsertElement", value: { what, rect: null } });
  /** Adds a slide made for a purpose after the slide shown, with the slide's layout. */
  const addSlide = (what: NewSlide) => () => {
    const layout = findSlide(presentation.model, presentation.slide)?.attrs.layout ?? null;
    presentation.run({ type: "AddPresetSlide", value: { layout, what } });
  };
  /** Whether the slide shown uses a layout (or a layout or theme is shown): fields go there. */
  const hasLayout = (): boolean =>
    presentation.design !== null || (findSlide(presentation.model, presentation.slide)?.attrs.layout ?? null) !== null;
  /** Adds a field to the footer of the layout. */
  const field = (value: Field) => () => presentation.run({ type: "AddField", value });

  return [
    { id: "insertTextBox", shortcut: "Mod+Shift+T", enabled: onCanvas, run: insert({ type: "Text" }) },
    { id: "insertRectangle", enabled: onCanvas, run: insert({ type: "Shape", value: "Rectangle" }) },
    { id: "insertEllipse", enabled: onCanvas, run: insert({ type: "Shape", value: "Ellipse" }) },
    { id: "insertLine", enabled: onCanvas, run: insert({ type: "Shape", value: "Line" }) },
    { id: "insertArrow", enabled: onCanvas, run: insert({ type: "Shape", value: "Arrow" }) },
    ...POLYGONS.map(([id, polygon]): Command => ({ id, enabled: onCanvas, run: insert({ type: "Polygon", value: polygon }) })),
    { id: "insertPicture", enabled: onCanvas, run: window.insertPicture },
    { id: "insertVideo", enabled: onCanvas, run: window.insertVideo },
    { id: "insertSlideTable", enabled: onCanvas, run: insert({ type: "Table", value: { rows: 3, columns: 3 } }) },
    { id: "insertFormulaBox", enabled: onCanvas, run: insert({ type: "Formula", value: { source: "E = m c^2" } }) },
    ...TYPST.map(([id, what]): Command => ({ id, enabled: onCanvas, run: insert({ type: "Typst", value: { source: starter(what) } }) })),
    { id: "insertPlan", enabled: onCanvas, run: insert({ type: "Outline" }) },
    { id: "insertReferences", enabled: onCanvas, run: insert({ type: "References" }) },
    { id: "newPlanSlide", enabled: shown, run: addSlide({ type: "Plan" }) },
    { id: "newSectionSlide", enabled: shown, run: addSlide({ type: "Section", value: "New section" }) },
    { id: "newReferencesSlide", enabled: shown, run: addSlide({ type: "References" }) },
    { id: "insertSlideNumber", enabled: hasLayout, run: field({ type: "SlideNumber" }) },
    { id: "insertDateField", enabled: hasLayout, run: field({ type: "Date" }) },
    { id: "insertFooterField", enabled: hasLayout, run: field({ type: "Footer", value: "" }) },
  ];
}
