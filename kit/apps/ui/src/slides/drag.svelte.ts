// A drag of the mouse on the canvas of a slide: what is selected moved, resized or rotated, or a
// rubber band drawn from beside every element.
//
// Nothing is changed while the mouse is held: the outlines of where things would go (`ghosts`),
// the lines they snap to (`guides`) and the rubber band (`band`) are drawn by the canvas
// (parts/slides/Canvas.svelte). When it is released, one command says what was meant, and the
// outlines stay until the session has answered with the new frames.

import type { Container } from "../wire/Container";
import type { ElementFrame } from "../wire/ElementFrame";
import type { Point } from "../wire/Point";
import type { Rect } from "../wire/Rect";
import {
  angleAt,
  boundsOf,
  centerOf,
  handleAt,
  hitAt,
  inGroup,
  moved,
  onKnob,
  rectBetween,
  resized,
  resizedRotated,
  scaledInto,
  touchedBy,
  type Handle,
  type Rotated,
} from "./geometry";
import { afterBand } from "./selection";
import { snapMove, snapResize, targetsOf, type Guides, type Snapping } from "./snap";
import type { SlideSource } from "./source";

/** The size of a handle, in pixels. */
export const HANDLE = 8;
/** How far the knob that rotates is above the frame, in pixels. */
export const STEM = 24;
/** How near the mouse must be to take a handle, in pixels. */
const REACH = 7;
/** How near a side snaps, in pixels. */
const SNAP = 6;
/** How far the mouse must go before a press becomes a drag, in pixels. */
const START = 3;
/** How long the outlines wait for an answer that does not come (the command was refused), in milliseconds. */
const PATIENCE = 3000;

/** What a drag needs to know of the canvas, as it is when asked. */
export interface DragView {
  /** What is shown and changed. */
  readonly source: SlideSource;
  /** Where the elements shown are; `null` when there is no slide. */
  readonly place: Container | null;
  /** The frames of the elements selected. */
  readonly chosen: ElementFrame[];
  /** How many pixels a point takes. */
  readonly scale: number;
  /** What a drag snaps to. */
  readonly snapping: Snapping;
}

/** A drag under way: what it does, where it started, what it moves as it was then. */
interface Drag {
  kind: "move" | "resize" | "rotate" | "band";
  /** Where the mouse was pressed, in pixels of the window. */
  start: Point;
  /** The handle dragged, for a resize. */
  handle: Handle | null;
  /** The frames moved, as they were. */
  frames: ElementFrame[];
  /** The box around them, as it was; for a rubber band, where it started (no size). */
  box: Rect;
  /** Whether the mouse has gone far enough to be a drag. */
  begun: boolean;
  /** The angle reached, for a rotation. */
  angle: number;
}

/** What a press takes of what is selected: a handle, or the knob. */
export interface Grab {
  kind: "resize" | "rotate";
  handle: Handle | null;
  frames: ElementFrame[];
}

/** The cursor over each handle. */
const CURSORS: Record<Handle, string> = {
  n: "ns-resize",
  s: "ns-resize",
  e: "ew-resize",
  w: "ew-resize",
  ne: "nesw-resize",
  sw: "nesw-resize",
  nw: "nwse-resize",
  se: "nwse-resize",
};

/** The drags of one canvas. */
export class CanvasDrag {
  /** Where what is dragged would go, drawn until the session has answered. */
  ghosts = $state<Rotated[]>([]);
  /** The lines what is dragged snaps to. */
  guides = $state<Guides>({ xs: [], ys: [] });
  /** The rubber band being drawn, in points; `null` when none is. */
  band = $state<Rect | null>(null);

  /** The drag under way, if one is. */
  private drag: Drag | null = null;
  /** The revision the ghosts wait to see pass. */
  private waitingFor = -1;

  constructor(private readonly view: DragView) {}

  /** Whether the mouse was pressed on something that a move would drag. */
  get underWay(): boolean {
    return this.drag !== null;
  }

  /** Whether one of some frames is locked: it stays where it is (the session would refuse to move it), and those chosen with it. */
  private isHeld(frames: ElementFrame[]): boolean {
    return frames.some((frame) => this.view.source.element(frame.element)?.attrs.locked === true);
  }

  /** Whether what is selected cannot be dragged: it has no handles. */
  get held(): boolean {
    return this.isHeld(this.view.chosen);
  }

  /** What a press at a point would take: a handle or the knob of what is selected. */
  grabbed(point: Point): Grab | null {
    const { chosen, scale } = this.view;
    if (this.held) return null;
    const [reach, stem] = [REACH / scale, STEM / scale];
    if (chosen.length === 1) {
      const frame = chosen[0]!;
      if (onKnob(frame, point, reach, stem)) return { kind: "rotate", handle: null, frames: [frame] };
      const handle = handleAt(frame, point, reach);
      if (handle) return { kind: "resize", handle, frames: [frame] };
    } else if (chosen.length > 1) {
      const box = { rect: boundsOf(chosen.map((frame) => frame.rect)), rotation: 0 };
      const handle = handleAt(box, point, reach);
      if (handle) return { kind: "resize", handle, frames: chosen };
    }
    return null;
  }

  /** The cursor over a point, when no drag is under way: what a press there would do. */
  cursorAt(point: Point): string {
    const grab = this.grabbed(point);
    if (grab?.kind === "rotate") return "grab";
    if (grab?.handle) return CURSORS[grab.handle];
    const hit = hitAt(this.view.source.frames, point);
    return hit && !this.isHeld([hit]) ? "move" : "default";
  }

  /** Starts a drag of some frames. Gives whether it did: a locked element stays where it is. */
  begin(kind: Drag["kind"], event: PointerEvent, frames: ElementFrame[], handle: Handle | null): boolean {
    if (this.isHeld(frames)) return false;
    const box = boundsOf(frames.map((frame) => frame.rect));
    const start = { x: event.clientX, y: event.clientY };
    this.drag = { kind, start, handle, frames, box, begun: false, angle: frames[0]?.rotation ?? 0 };
    return true;
  }

  /** Starts a rubber band at a point of the slide. */
  beginBand(event: PointerEvent, point: Point): void {
    const box = { x: point.x, y: point.y, width: 0, height: 0 };
    const start = { x: event.clientX, y: event.clientY };
    this.drag = { kind: "band", start, handle: null, frames: [], box, begun: false, angle: 0 };
  }

  /** The mouse moved, to `point` of the slide: draws where what is dragged would go. */
  follow(event: PointerEvent, point: Point): void {
    const drag = this.drag;
    if (!drag) return;
    const { source, scale, snapping } = this.view;
    const [dx, dy] = [(event.clientX - drag.start.x) / scale, (event.clientY - drag.start.y) / scale];
    if (!drag.begun && Math.hypot(dx * scale, dy * scale) < START) return;
    drag.begun = true;
    if (drag.kind === "band") {
      this.band = rectBetween(drag.box, point);
      return;
    }
    const ids = drag.frames.map((frame) => frame.element);
    const targets = targetsOf(source.frames, ids, source.size, snapping.grid);
    const reach = event.altKey || !snapping.on ? 0 : SNAP / scale;
    if (drag.kind === "rotate") {
      drag.angle = angleAt(centerOf(drag.box), point, event.shiftKey);
      this.ghosts = [{ rect: drag.box, rotation: drag.angle }];
    } else if (drag.kind === "move") {
      const snapped = snapMove(drag.box, dx, dy, targets, reach);
      this.ghosts = drag.frames.map((frame) => ({ rect: moved(frame.rect, snapped.dx, snapped.dy), rotation: frame.rotation }));
      this.guides = snapped.guides;
    } else {
      this.ghosts = this.resizing(drag, dx, dy, event.shiftKey, targets, reach);
    }
  }

  /** Where the frames of a resize go: one rotated element in its own directions, else snapped. */
  private resizing(drag: Drag, dx: number, dy: number, keepRatio: boolean, targets: ReturnType<typeof targetsOf>, reach: number): Rotated[] {
    const handle = drag.handle!;
    const how = { keepRatio, minimum: 4 };
    const one = drag.frames.length === 1 ? drag.frames[0]! : null;
    if (one && one.rotation !== 0) {
      this.guides = { xs: [], ys: [] };
      return [{ rect: resizedRotated(one, handle, dx, dy, how), rotation: one.rotation }];
    }
    const snapped = snapResize(resized(drag.box, handle, dx, dy, how), handle, targets, reach);
    this.guides = snapped.guides;
    const rects = scaledInto(drag.frames.map((frame) => frame.rect), drag.box, snapped.rect);
    return rects.map((rect, rank) => ({ rect, rotation: drag.frames[rank]!.rotation }));
  }

  /**
   * The mouse was released: what the drag means is sent. Gives the one element that was pressed
   * and not dragged, which is a click; `null` otherwise.
   */
  release(shift: boolean): ElementFrame | null {
    const done = this.drag;
    this.drag = null;
    this.guides = { xs: [], ys: [] };
    if (done?.kind === "band") {
      this.selectBand(shift);
      return null;
    }
    if (!done?.begun || this.ghosts.length === 0) {
      this.ghosts = [];
      return done?.kind === "move" && done.frames.length === 1 ? done.frames[0]! : null;
    }
    const { source } = this.view;
    if (done.kind === "rotate") source.run({ type: "Rotate", value: done.angle });
    else source.run({ type: "Place", value: done.frames.map((frame, rank) => [frame.element, this.own(frame, this.ghosts[rank]!.rect)]) });
    // The ghosts stay until the session answers (or, if it refuses, for a moment).
    const asked = source.revision;
    this.waitingFor = asked;
    setTimeout(() => {
      if (this.waitingFor === asked) this.ghosts = [];
    }, PATIENCE);
    return null;
  }

  /** A rectangle of the page as the element has it: in fractions of its group when it is in one. */
  private own(frame: ElementFrame, rect: Rect): Rect {
    const { source } = this.view;
    const group = source.frames.find((one) => one.element === frame.group);
    const element = source.element(frame.element);
    return group && element ? inGroup(element.attrs.rect, rect, group.rect) : rect;
  }

  /** A rubber band let go: what it touched is selected (with Shift, added). */
  private selectBand(add: boolean): void {
    const [drawn, { source, place }] = [this.band, this.view];
    this.band = null;
    if (drawn === null || place === null) return;
    const touched = touchedBy(source.frames, drawn).map((frame) => frame.element);
    source.select(afterBand(source.selection, place, touched, add));
  }

  /** The session is at this revision: once it is past the drag, the frames are where the ghosts were, and they go. */
  answered(revision: number): void {
    if (revision === this.waitingFor) return;
    this.ghosts = [];
    this.waitingFor = -1;
  }
}
