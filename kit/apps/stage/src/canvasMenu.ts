// What the menu of the right button on decker Stage's canvas offers, by what is selected.

import type { CommandId } from "$ui/commands/registry";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import { chosenElements } from "$ui/slides/selection";

/** For the elements selected. */
const ELEMENTS: readonly (CommandId | "|")[] = [
  "cut", "copy", "paste", "duplicate", "deleteSelection", "|", "copyStyle", "pasteStyle", "|",
  "bringToFront", "bringForward", "sendBackward", "sendToBack", "|", "groupElements", "ungroupElements", "|",
  "editPoints", "rotateRight", "flipHorizontal", "|", "lockElements", "hideElements", "selectSameKind", "|", "showInSource",
];

/** For the slide, when no element is. */
const SLIDE: readonly (CommandId | "|")[] = [
  "paste", "selectAllElements", "|", "insertTextBox", "insertPicture", "insertSlideTable", "insertFormulaBox", "|",
  "newSlide", "duplicateSlide", "|", "toggleSnapping", "toggleGrid", "editLayouts", "|", "showInSource",
];

/** The commands of the menu for what is selected now. */
export function canvasMenu(presentation: OpenPresentation): readonly (CommandId | "|")[] {
  return chosenElements(presentation.selection).length > 0 ? ELEMENTS : SLIDE;
}
