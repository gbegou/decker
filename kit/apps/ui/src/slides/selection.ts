// Small questions and answers about what is selected in a presentation
// (`SlideSelection`): which elements, which slides, what a click makes of it.

import type { Container } from "../wire/Container";
import type { ElementFrame } from "../wire/ElementFrame";
import type { ElementId } from "../wire/ElementId";
import type { SlideId } from "../wire/SlideId";
import type { SlideSelection } from "../wire/SlideSelection";

/** The elements chosen on the canvas; the element whose text is edited; else none. */
export function chosenElements(selection: SlideSelection | null | undefined): ElementId[] {
  if (selection?.type === "Elements") return selection.value.elements;
  if (selection?.type === "Text") return [selection.value.from.element];
  return [];
}

/** The slides chosen in the sorter; none when the selection is on the canvas. */
export function chosenSlides(selection: SlideSelection | null | undefined): SlideId[] {
  return selection?.type === "Slides" ? selection.value : [];
}

/** The element whose text is being edited, `null` when no text is. */
export function editedElement(selection: SlideSelection | null | undefined): ElementId | null {
  return selection?.type === "Text" ? selection.value.from.element : null;
}

/** Whether the selection is a bare caret in a text, no character of it selected. */
export function isCaret(selection: SlideSelection | null | undefined): boolean {
  return selection?.type === "Text" && JSON.stringify(selection.value.from) === JSON.stringify(selection.value.to);
}

/** A slide shown with nothing on it chosen. */
export function onSlide(slide: SlideId): SlideSelection {
  return nothingIn({ type: "Slide", value: slide });
}

/** A slide, a layout or a theme shown on the canvas with nothing on it chosen. */
export function nothingIn(container: Container): SlideSelection {
  return { type: "Elements", value: { container, elements: [] } };
}

/**
 * The layout or the theme being edited on the canvas: the one the selection is in;
 * `null` when the selection is on a slide, or on nothing.
 */
export function designOf(selection: SlideSelection | null | undefined): Container | null {
  if (selection?.type !== "Elements") return null;
  const container = selection.value.container;
  return container.type === "Layout" || container.type === "Theme" ? container : null;
}

/** Whether two containers are the same slide, group, layout or theme. */
export function sameContainer(one: Container | null, other: Container | null): boolean {
  return one !== null && other !== null && one.type === other.type && one.value === other.value;
}

/**
 * What is selected after a click on the canvas of a slide (or of a layout or a theme
 * edited: its `container`): the element clicked alone, or, with Shift (`add`), added to
 * those chosen or taken out of them. A click beside every element chooses nothing
 * (unless Shift is held: then nothing changes).
 */
export function afterClick(
  selection: SlideSelection | null | undefined,
  container: Container,
  element: ElementId | null,
  add: boolean,
): SlideSelection {
  const before = selection?.type === "Elements" ? selection.value.elements : [];
  if (element === null) return { type: "Elements", value: { container, elements: add ? before : [] } };
  if (!add) return { type: "Elements", value: { container, elements: [element] } };
  const elements = before.includes(element) ? before.filter((id) => id !== element) : [...before, element];
  return { type: "Elements", value: { container, elements } };
}

/**
 * One element selected, inside its group when it is in one: its text was left, or it was clicked
 * twice. In a layout or a theme it is the group that is, as the selection says which one is edited.
 */
export function oneChosen(frames: readonly ElementFrame[], place: Container, element: ElementId): SlideSelection {
  const group = frames.find((frame) => frame.element === element)?.group ?? null;
  if (group === null) return { type: "Elements", value: { container: place, elements: [element] } };
  if (place.type !== "Slide") return oneChosen(frames, place, group);
  return { type: "Elements", value: { container: { type: "Group", value: group }, elements: [element] } };
}

/**
 * What is selected after a rubber band on the canvas of a slide: the elements it
 * touched, or, with Shift (`add`), those added to the ones chosen before.
 */
export function afterBand(
  selection: SlideSelection | null | undefined,
  container: Container,
  touched: readonly ElementId[],
  add: boolean,
): SlideSelection {
  const before = add && selection?.type === "Elements" ? selection.value.elements : [];
  const elements = [...before, ...touched.filter((id) => !before.includes(id))];
  return { type: "Elements", value: { container, elements } };
}

/**
 * What is selected after a click on a slide in the sorter: that slide alone, or, with
 * Shift or Control (`add`), added to the slides chosen or taken out of them (the last
 * one stays).
 */
export function afterSorterClick(selection: SlideSelection | null | undefined, slide: SlideId, add: boolean): SlideSelection {
  const before = chosenSlides(selection);
  if (!add) return { type: "Slides", value: [slide] };
  if (!before.includes(slide)) return { type: "Slides", value: [...before, slide] };
  const left = before.filter((id) => id !== slide);
  return { type: "Slides", value: left.length > 0 ? left : [slide] };
}

/**
 * The element after (or before, `back`) the one chosen among those of a slide, going
 * round; the first (or the last) when none is chosen. `null` for an empty slide.
 */
export function nextElement(elements: readonly ElementId[], chosen: ElementId | null, back: boolean): ElementId | null {
  if (elements.length === 0) return null;
  const at = chosen === null ? -1 : elements.indexOf(chosen);
  if (at < 0) return back ? elements[elements.length - 1]! : elements[0]!;
  const step = back ? elements.length - 1 : 1;
  return elements[(at + step) % elements.length]!;
}
