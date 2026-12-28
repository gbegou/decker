// The commands of decker Stage's Arrange menu: order, groups, alignment and distributing
// (to the selection or to the slide), rotating and flipping, the format painter, locking
// and hiding, selecting every element of a kind; and the snapping and the clicks of the
// View menu.
//
// Kept apart from commands.ts so that each file stays short; `commandsOf` adds these to
// the registry with the others.

import type { Command, CommandId } from "$ui/commands/registry";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import { chosenElements } from "$ui/slides/selection";
import { GRID, type Snapping } from "$ui/slides/snap";
import type { Alignment } from "$ui/wire/Alignment";
import type { Axis } from "$ui/wire/Axis";
import type { Container } from "$ui/wire/Container";
import type { ElementId } from "$ui/wire/ElementId";
import type { Order } from "$ui/wire/Order";
import { sameKind, rotatedBy } from "$ui/slides/arrange";

/** What these commands need from the window. */
export interface ArrangeWindow {
  /** Whether aligning and distributing go by the slide rather than by the selection. */
  alignToSlide: boolean;
  /** What a drag snaps to, and the grid shown. */
  snapping: Snapping;
}

/** The commands of the Arrange menu, and the snapping of the View menu. */
export function arrangeCommands(presentation: OpenPresentation, window: ArrangeWindow): Command[] {
  /** The elements selected. */
  const chosen = (): ElementId[] => chosenElements(presentation.selection);
  /** Whether elements are chosen. */
  const elements = (): boolean => chosen().length > 0;
  /** The element whose style the format painter gives; `null` until "Copy style". */
  let style: ElementId | null = null;
  /** The first element chosen, as the presentation has it. */
  const first = () => {
    const id = chosen()[0];
    return id === undefined ? null : presentation.element(id);
  };

  /** A command that lines up the elements selected, with each other or with the slide. */
  const align = (id: CommandId, alignment: Alignment): Command => ({
    id,
    enabled: elements,
    run: () => presentation.run(window.alignToSlide ? { type: "AlignToSlide", value: alignment } : { type: "Align", value: alignment }),
  });
  /** A command that distributes the elements selected along an axis. */
  const distribute = (id: CommandId, axis: Axis): Command => ({
    id,
    // Between the first and the last, three are needed; across the slide, one does.
    enabled: () => chosen().length >= (window.alignToSlide ? 1 : 3),
    run: () => presentation.run(window.alignToSlide ? { type: "DistributeOnSlide", value: axis } : { type: "Distribute", value: axis }),
  });
  /** A command that puts the elements selected elsewhere in the order. */
  const reorder = (id: CommandId, order: Order, shortcut: string): Command => ({
    id,
    shortcut,
    enabled: elements,
    run: () => presentation.run({ type: "Reorder", value: order }),
  });
  /** A command that rotates the elements selected by a quarter. */
  const rotate = (id: CommandId, by: number): Command => ({
    id,
    enabled: elements,
    run: () => presentation.run({ type: "Rotate", value: rotatedBy(first()?.attrs.rotation ?? 0, by) }),
  });
  /** A command that flips the elements selected. */
  const flip = (id: CommandId, axis: Axis): Command => ({ id, enabled: elements, run: () => presentation.run({ type: "Flip", value: axis }) });

  return [
    reorder("bringToFront", "Front", "Mod+Shift+]"),
    reorder("bringForward", "Forward", "Mod+]"),
    reorder("sendBackward", "Backward", "Mod+["),
    reorder("sendToBack", "Back", "Mod+Shift+["),
    { id: "groupElements", shortcut: "Mod+G", enabled: elements, run: () => presentation.run({ type: "Group" }) },
    { id: "ungroupElements", shortcut: "Mod+Shift+G", enabled: elements, run: () => presentation.run({ type: "Ungroup" }) },
    align("alignLeft", "Left"),
    align("alignCenter", "Center"),
    align("alignRight", "Right"),
    align("alignTop", "Top"),
    align("alignMiddle", "Middle"),
    align("alignBottom", "Bottom"),
    distribute("distributeHorizontally", "Horizontal"),
    distribute("distributeVertically", "Vertical"),
    { id: "alignToSlide", active: () => window.alignToSlide, run: () => (window.alignToSlide = !window.alignToSlide) },
    rotate("rotateRight", 90),
    rotate("rotateLeft", -90),
    flip("flipHorizontal", "Horizontal"),
    flip("flipVertical", "Vertical"),
    { id: "copyStyle", shortcut: "Mod+Alt+C", enabled: () => chosen().length === 1, run: () => (style = chosen()[0] ?? null) },
    {
      id: "pasteStyle",
      shortcut: "Mod+Alt+V",
      enabled: () => style !== null && elements() && presentation.element(style) !== null,
      run: () => style !== null && presentation.run({ type: "PasteStyle", value: style }),
    },
    {
      id: "lockElements",
      enabled: elements,
      active: () => first()?.attrs.locked === true,
      run: () => presentation.run({ type: "SetLocked", value: first()?.attrs.locked !== true }),
    },
    { id: "hideElements", enabled: elements, run: () => presentation.run({ type: "SetHidden", value: true }) },
    {
      id: "selectSameKind",
      enabled: () => chosen().length > 0 && presentation.slide !== null,
      run: () => {
        const slide = presentation.slide;
        const kind = first()?.kind.type;
        if (slide === null || !kind) return;
        const container: Container = { type: "Slide", value: slide };
        const ids = sameKind(presentation.frames, (id) => presentation.element(id), kind);
        presentation.select({ type: "Elements", value: { container, elements: ids } });
      },
    },
    { id: "toggleSnapping", active: () => window.snapping.on, run: () => (window.snapping = { ...window.snapping, on: !window.snapping.on }) },
    {
      id: "toggleGrid",
      active: () => window.snapping.grid !== null,
      run: () => (window.snapping = { ...window.snapping, grid: window.snapping.grid === null ? GRID : null }),
    },
    { id: "appearNext", shortcut: "Mod+Shift+A", enabled: elements, run: () => presentation.run({ type: "AppearNext" }) },
    { id: "nextClick", shortcut: "Mod+Shift+PageDown", enabled: () => presentation.clicks > 0, run: () => presentation.stepClick(1), everywhere: true },
    { id: "previousClick", shortcut: "Mod+Shift+PageUp", enabled: () => presentation.viewedClick !== null, run: () => presentation.stepClick(-1), everywhere: true },
  ];
}

/** The commands a "Repeat" (Mod+Y) can do again: those that act on what is selected. */
export const REPEATABLE: readonly CommandId[] = [
  "duplicate", "bringForward", "sendBackward", "rotateRight", "rotateLeft", "flipHorizontal", "flipVertical",
  "pasteStyle", "alignLeft", "alignCenter", "alignRight", "alignTop", "alignMiddle", "alignBottom",
  "distributeHorizontally", "distributeVertically",
];
