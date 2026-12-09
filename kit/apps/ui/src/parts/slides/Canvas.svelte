<!--
  The canvas: the page of one slide, with what is selected drawn over it, and the
  mouse and the keyboard turned into selections and commands.

  - A click selects the element under it (Shift adds it or takes it out); a click
    beside every element chooses nothing.
  - A drag moves what is selected; the handles resize it, the knob above turns it.
    Sides and middles snap to those of the slide and of the other elements (Alt: no
    snapping); Shift keeps proportions, or turns by steps of 15°.
  - The arrows nudge (Shift: by ten), Delete deletes, Tab goes to the next element,
    Escape chooses nothing.
  - A double click on a text box or a shape (or Enter) types in it (see SlideText).

  Nothing is changed here: what a drag means is sent as one command (`Place`,
  `Rotate`) when the mouse is released, and the session answers with the new page and
  frames. Meanwhile the outlines of where things go are drawn.

  It takes a `SlideSource` (slides/source.ts) and knows nothing of the app: Stage
  gives it its open presentation; a drawing in a document can give it its own.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import type { ElementFrame } from "../../wire/ElementFrame";
  import type { ElementId } from "../../wire/ElementId";
  import type { Point } from "../../wire/Point";
  import type { Rect } from "../../wire/Rect";
  import {
    angleAt,
    boundsOf,
    centerOf,
    handleAt,
    hitAt,
    moved,
    onKnob,
    resized,
    resizedTurned,
    scaledInto,
    type Handle,
    type Turned,
  } from "../../slides/geometry";
  import { canvasAction } from "../../slides/keys";
  import { SlideImages } from "../../slides/pages";
  import { afterClick, chosenElements, editedElement, nextElement, onSlide } from "../../slides/selection";
  import { snapMove, snapResize, targetsOf, type Guides } from "../../slides/snap";
  import type { SlideSource } from "../../slides/source";
  import { plainLine } from "../../slides/text";
  import { say } from "../../words/words";
  import Overlay from "./Overlay.svelte";
  import SlideText from "./SlideText.svelte";

  interface Props {
    source: SlideSource;
    /** 1 fits the slide in the space there is; 2 shows it twice as large. */
    zoom: number;
  }
  let { source, zoom }: Props = $props();

  /** The room around the slide, in pixels. */
  const MARGIN = 32;
  /** The size of a handle, how near the mouse must be to take one, how far the knob is above the frame, how near a side snaps: in pixels. */
  const HANDLE = 8;
  const REACH = 7;
  const STEM = 24;
  const SNAP = 6;
  /** How far the mouse must go before a press becomes a drag, in pixels. */
  const START = 3;

  const images = new SlideImages();
  onDestroy(() => images.clear());

  /** The size of the area the slide is shown in. */
  let areaWidth = $state(0);
  let areaHeight = $state(0);
  let area: HTMLDivElement | undefined = $state();
  let sheet: HTMLDivElement | undefined = $state();

  const size = $derived(source.size);
  /** How many pixels a point takes: the slide fits the area at zoom 1. */
  const scale = $derived(
    Math.max(0.05, Math.min((areaWidth - 2 * MARGIN) / size.width, (areaHeight - 2 * MARGIN) / size.height)) * zoom,
  );
  const chosen = $derived(chosenElements(source.selection));
  /** The frames of the elements chosen, of the slide itself (not inside groups). */
  const chosenFrames = $derived(source.frames.filter((frame) => frame.group === null && chosen.includes(frame.element)));
  /** The element whose text is typed, if any, and its frame. */
  const editing = $derived(editedElement(source.selection));
  const editedFrame = $derived(source.frames.find((frame) => frame.element === editing) ?? null);
  const editedModel = $derived(editing === null ? null : source.element(editing));

  /** A drag under way: what it does, where it started, what it moves as it was then. */
  interface Drag {
    kind: "move" | "resize" | "rotate";
    /** Where the mouse was pressed, in pixels of the window. */
    start: Point;
    /** The handle dragged, for a resize. */
    handle: Handle | null;
    /** The frames moved, as they were. */
    frames: ElementFrame[];
    /** The box around them, as it was. */
    box: Rect;
    /** Whether the mouse has gone far enough to be a drag. */
    begun: boolean;
    /** The angle reached, for a turn. */
    angle: number;
  }
  let drag: Drag | null = null;
  /** Where what is dragged would go, drawn until the session has answered. */
  let ghosts: Turned[] = $state([]);
  let guides: Guides = $state({ xs: [], ys: [] });
  /** The revision the ghosts wait to see pass. */
  let waitingFor = -1;
  /** The cursor over the slide: what a press there would do. */
  let cursor = $state("default");

  // Once the session has answered a drag (a new revision), the ghosts go: the frames
  // are where the ghosts were.
  $effect(() => {
    if (source.revision !== waitingFor) {
      ghosts = [];
      waitingFor = -1;
    }
  });

  /** Gives the keyboard to the canvas. */
  export function focus(): void {
    area?.focus({ preventScroll: true });
  }

  /** The place of a mouse event on the slide, in points. */
  function pointOf(event: MouseEvent): Point {
    const box = sheet!.getBoundingClientRect();
    return { x: (event.clientX - box.left) / scale, y: (event.clientY - box.top) / scale };
  }

  /** Whether an element holds a text the canvas can type in. */
  function typable(id: ElementId): boolean {
    const kind = source.element(id)?.kind.type;
    return kind === "Text" || kind === "Shape";
  }

  /** Puts a caret at the end of the text of an element: its field opens. */
  function startTyping(id: ElementId): void {
    const element = source.element(id);
    if (!element || (element.kind.type !== "Text" && element.kind.type !== "Shape")) return;
    const paragraphs = element.kind.value.body.paragraphs;
    const last = Math.max(paragraphs.length - 1, 0);
    const offset = Array.from(plainLine(paragraphs[last]?.text ?? [])).length;
    const at = { element: id, part: { type: "Paragraph" as const, value: last }, offset };
    source.select({ type: "Text", value: { from: at, to: at } });
  }

  /** What a press at a point would take: a handle or the knob of what is selected. */
  function grabbed(point: Point): { kind: "resize" | "rotate"; handle: Handle | null; frames: ElementFrame[] } | null {
    const [reach, stem] = [REACH / scale, STEM / scale];
    if (chosenFrames.length === 1) {
      const frame = chosenFrames[0]!;
      if (onKnob(frame, point, reach, stem)) return { kind: "rotate", handle: null, frames: [frame] };
      const handle = handleAt(frame, point, reach);
      if (handle) return { kind: "resize", handle, frames: [frame] };
    } else if (chosenFrames.length > 1) {
      const box = { rect: boundsOf(chosenFrames.map((frame) => frame.rect)), rotation: 0 };
      const handle = handleAt(box, point, reach);
      if (handle) return { kind: "resize", handle, frames: chosenFrames };
    }
    return null;
  }

  /** Starts a drag of some frames. */
  function begin(kind: Drag["kind"], event: PointerEvent, frames: ElementFrame[], handle: Handle | null): void {
    const box = boundsOf(frames.map((frame) => frame.rect));
    drag = { kind, start: { x: event.clientX, y: event.clientY }, handle, frames, box, begun: false, angle: frames[0]?.rotation ?? 0 };
    sheet?.setPointerCapture(event.pointerId);
  }

  /** A double click on a text box or a shape types in it. */
  function doubleClicked(event: MouseEvent): void {
    const hit = hitAt(source.frames, pointOf(event));
    if (hit && typable(hit.element)) startTyping(hit.element);
  }

  function pressed(event: PointerEvent): void {
    const slide = source.slide;
    if (event.button !== 0 || slide === null) return;
    event.preventDefault();
    focus();
    const point = pointOf(event);
    const grab = grabbed(point);
    if (grab) return begin(grab.kind, event, grab.frames, grab.handle);
    const hit = hitAt(source.frames, point);
    if (event.shiftKey || !hit) {
      source.select(afterClick(source.selection, slide, hit?.element ?? null, event.shiftKey));
      return;
    }
    if (!chosen.includes(hit.element)) source.select(afterClick(source.selection, slide, hit.element, false));
    begin("move", event, chosen.includes(hit.element) ? chosenFrames : [hit], null);
  }

  /** The cursor over a point, when no drag is under way. */
  function cursorAt(point: Point): string {
    const grab = grabbed(point);
    if (grab?.kind === "rotate") return "grab";
    if (grab?.handle) return ["n", "s"].includes(grab.handle) ? "ns-resize" : ["e", "w"].includes(grab.handle) ? "ew-resize" : ["ne", "sw"].includes(grab.handle) ? "nesw-resize" : "nwse-resize";
    return hitAt(source.frames, point) ? "move" : "default";
  }

  function movedOver(event: PointerEvent): void {
    if (!drag) {
      cursor = cursorAt(pointOf(event));
      return;
    }
    const [dx, dy] = [(event.clientX - drag.start.x) / scale, (event.clientY - drag.start.y) / scale];
    if (!drag.begun && Math.hypot(dx * scale, dy * scale) < START) return;
    drag.begun = true;
    const ids = drag.frames.map((frame) => frame.element);
    const targets = targetsOf(source.frames, ids, size);
    const reach = event.altKey ? 0 : SNAP / scale;
    if (drag.kind === "rotate") {
      drag.angle = angleAt(centerOf(drag.box), pointOf(event), event.shiftKey);
      ghosts = [{ rect: drag.box, rotation: drag.angle }];
    } else if (drag.kind === "move") {
      const snapped = snapMove(drag.box, dx, dy, targets, reach);
      ghosts = drag.frames.map((frame) => ({ rect: moved(frame.rect, snapped.dx, snapped.dy), rotation: frame.rotation }));
      guides = snapped.guides;
    } else {
      ghosts = resizing(drag, dx, dy, event.shiftKey, targets, reach);
    }
  }

  /** Where the frames of a resize go: one turned element in its own directions, else snapped. */
  function resizing(drag: Drag, dx: number, dy: number, keepRatio: boolean, targets: ReturnType<typeof targetsOf>, reach: number): Turned[] {
    const handle = drag.handle!;
    const how = { keepRatio, minimum: 4 };
    const one = drag.frames.length === 1 ? drag.frames[0]! : null;
    if (one && one.rotation !== 0) {
      guides = { xs: [], ys: [] };
      return [{ rect: resizedTurned(one, handle, dx, dy, how), rotation: one.rotation }];
    }
    const snapped = snapResize(resized(drag.box, handle, dx, dy, how), handle, targets, reach);
    guides = snapped.guides;
    const rects = scaledInto(drag.frames.map((frame) => frame.rect), drag.box, snapped.rect);
    return rects.map((rect, rank) => ({ rect, rotation: drag.frames[rank]!.rotation }));
  }

  function released(): void {
    const done = drag;
    drag = null;
    guides = { xs: [], ys: [] };
    if (!done?.begun || ghosts.length === 0) {
      ghosts = [];
      return;
    }
    if (done.kind === "rotate") source.run({ type: "Rotate", value: done.angle });
    else source.run({ type: "Place", value: done.frames.map((frame, rank) => [frame.element, ghosts[rank]!.rect]) });
    // The ghosts stay until the session answers (or, if it refuses, for a moment).
    const asked = source.revision;
    waitingFor = asked;
    setTimeout(() => {
      if (waitingFor === asked) ghosts = [];
    }, 3000);
  }

  function keyDown(event: KeyboardEvent): void {
    const slide = source.slide;
    if (slide === null || editing !== null) return;
    const action = canvasAction(event);
    if (!action) return;
    event.preventDefault();
    const top = source.frames.filter((frame) => frame.group === null).map((frame) => frame.element);
    switch (action.type) {
      case "nudge":
        if (chosen.length > 0) source.run({ type: "Nudge", value: action.by });
        break;
      case "delete":
        if (chosen.length > 0) source.run({ type: "Delete" });
        break;
      case "deselect":
        source.select(onSlide(slide));
        break;
      case "next": {
        const next = nextElement(top, chosen[0] ?? null, action.back);
        if (next !== null) source.select(afterClick(source.selection, slide, next, false));
        break;
      }
      case "edit":
        if (chosen.length === 1 && typable(chosen[0]!)) startTyping(chosen[0]!);
        break;
    }
  }

  /** The person left the text of a box: the box itself is selected again. */
  function leaveText(): void {
    const slide = source.slide;
    if (editing !== null && slide !== null) source.select(afterClick(null, slide, editing, false));
  }
</script>

<!-- The area takes the keyboard (tabindex) so that arrows and Delete reach it. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="area"
  bind:this={area}
  bind:clientWidth={areaWidth}
  bind:clientHeight={areaHeight}
  tabindex="0"
  role="application"
  aria-label={say("canvas.title")}
  data-canvas
  onkeydown={keyDown}
>
  {#if source.slide !== null}
    <!-- The pointer is the way to work on the sheet; the keyboard goes through the area. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="sheet"
      bind:this={sheet}
      data-slide={source.slide}
      style:width="{size.width * scale}px"
      style:height="{size.height * scale}px"
      style:cursor={cursor}
      onpointerdown={pressed}
      onpointermove={movedOver}
      onpointerup={released}
      ondblclick={doubleClicked}
      onpointercancel={released}
    >
      {#if source.page}
        <img src={images.of(source.slide, source.page)} alt="" draggable="false" decoding="sync" />
      {/if}
      <Overlay
        {size}
        {scale}
        frames={source.frames}
        chosen={editing === null ? chosenFrames : []}
        {ghosts}
        {guides}
        handle={HANDLE}
        stem={STEM}
      />
      {#if editing !== null && editedFrame && editedModel}
        <!-- The key makes a new field for another box. -->
        {#key editing}
          <SlideText {source} element={editedModel} frame={editedFrame} {scale} onleave={leaveText} />
        {/key}
      {/if}
    </div>
  {:else}
    <p class="empty">{say("canvas.empty")}</p>
  {/if}
</div>

<style>
  /* The slide is centred by its automatic margins: unlike centring by the area, they
     leave it reachable by scrolling when it is larger than the area. */
  .area {
    box-sizing: border-box;
    height: 100%;
    overflow: auto;
    display: flex;
    padding: 32px;
    background: var(--desk);
    outline: none;
  }
  .sheet {
    position: relative;
    flex: none;
    margin: auto;
    background: var(--paper);
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.08),
      0 2px 8px rgba(0, 0, 0, 0.12);
    touch-action: none;
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
    user-select: none;
    pointer-events: none;
  }
  .empty {
    margin: auto;
    color: var(--ink-soft);
    max-width: 40ch;
    text-align: center;
  }
</style>
