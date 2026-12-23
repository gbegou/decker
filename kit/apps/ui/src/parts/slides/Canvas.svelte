<!--
  The canvas: the page of one slide, with what is selected drawn over it, and the
  mouse and the keyboard turned into selections and commands.

  - A click selects the element under it (Shift adds it or takes it out); a click
    beside every element chooses nothing, and a drag from there is a rubber band that
    selects what it touches (Shift: adds it).
  - A drag moves what is selected; the handles resize it, the knob above turns it.
    Sides and middles snap to those of the slide and of the other elements (Alt: no
    snapping); Shift keeps proportions, or turns by steps of 15°.
  - The arrows nudge (Shift: by ten), Delete deletes, Tab goes to the next element,
    Escape chooses nothing.
  - A double click on a text box, a shape or a table types in it, the word under the
    mouse selected; Enter types at the end of its text. While a text is typed, the
    keys (TypingField.svelte) and the mouse go to the session, which moves the caret; the
    caret and the selected letters are drawn by the Overlay, turned with the box.
    Escape, or a click outside the box, leaves the text. Enter on a group types in the
    first element inside it with a text; on a picture, in its caption.
  - A picture dropped from the file manager is put where it was dropped (when the
    source takes pictures as bytes: `addPictureData`).

  Nothing is changed here: what a drag means is sent as one command (`Place`,
  `Rotate`) when the mouse is released, and the session answers with the new page and
  frames. Meanwhile the outlines of where things go are drawn.

  A slide viewed at a click of its builds (AtClick.svelte) is drawn in its layers
  (`source.drawn`), and a drag then says where things go as of that click.

  It takes a `SlideSource` (slides/source.ts) and knows nothing of the app: Stage
  gives it its open presentation; a drawing in a document can give it its own.
-->
<script lang="ts">
  import { onDestroy, type Snippet } from "svelte";
  import type { Container } from "../../wire/Container";
  import type { ElementFrame } from "../../wire/ElementFrame";
  import type { ElementId } from "../../wire/ElementId";
  import type { Point } from "../../wire/Point";
  import type { Rect } from "../../wire/Rect";
  import {
    angleAt,
    boundsOf,
    centerOf,
    contains,
    turned,
    handleAt,
    hitAt,
    moved,
    onKnob,
    rectBetween,
    touchedBy,
    resized,
    resizedTurned,
    scaledInto,
    type Handle,
    type Turned,
  } from "../../slides/geometry";
  import { canvasAction } from "../../slides/keys";
  import { SlideImages } from "../../slides/pages";
  import { isPicture, placePicture } from "../../slides/pictures";
  import { afterBand, afterClick, chosenElements, editedElement, nextElement, nothingIn } from "../../slides/selection";
  import { SNAPPING, snapMove, snapResize, targetsOf, type Guides, type Snapping } from "../../slides/snap";
  import { caretOf, frameOf, underlines } from "../../slides/spelling";
  import type { SlideSource } from "../../slides/source";
  import { emptyPlace, enteredBy, nextPress, startOfTyping, typable as typableElement, type Press } from "../../slides/typing";
  import { say } from "../../words/words";
  import LayeredSlide from "./LayeredSlide.svelte";
  import Overlay from "./Overlay.svelte";
  import EmptyPlaces from "./EmptyPlaces.svelte";
  import TypingField from "./TypingField.svelte";

  interface Props {
    source: SlideSource;
    /** 1 fits the slide in the space there is; 2 shows it twice as large. */
    zoom: number;
    /** Called to open the menu of a word being typed in (right click, menu key): where, in pixels of the window. */
    oncontext?: (x: number, y: number) => void;
    /** Called to open the menu of the elements selected, or of the empty slide: where. */
    onmenu?: (x: number, y: number) => void;
    /** Drawn over the slide, given how many pixels a point takes: a tool that takes the mouse (PathLayer). */
    over?: Snippet<[number]>;
    /** What a drag snaps to, and the grid drawn (the View menu). */
    snapping?: Snapping;
    /** The places of the layout being edited, outlined with their names. */
    places?: { name: string; rect: Rect }[];
  }
  let { source, zoom, oncontext, onmenu, over, snapping = SNAPPING, places = [] }: Props = $props();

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
  /** Where the elements shown are: the slide, or the layout or the theme being edited. */
  const place = $derived.by((): Container | null => {
    if (source.design) return source.design;
    return source.slide === null ? null : { type: "Slide", value: source.slide };
  });
  /** The key the picture of the page is kept under. */
  const pageKey = $derived(place === null ? "" : place.type === "Slide" ? place.value : `${place.type}:${place.value}`);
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
  /** The caret and the selected letters, when they are of the element typed in. */
  const text = $derived(source.text !== null && source.text.element === editing ? source.text : null);

  /**
   * The wavy lines under the misspelt words of the slide shown, each with the frame of its
   * element. None while spelling is off, or for a layout being edited.
   */
  const squiggles = $derived.by(() => {
    const spell = source.spell;
    if (!spell?.on || source.design) return [];
    const mine = spell.squiggles.filter((squiggle) => squiggle.slide === source.slide);
    const lines = underlines(mine, caretOf(source.selection));
    return lines.flatMap((line) => {
      const frame = frameOf(source.frames, line.element);
      return frame ? [{ line, frame }] : [];
    });
  });

  // Where the misspelt words of the slide shown are on its page is asked a moment after the
  // page changed, never for each key; nothing is asked when the slide has no such word.
  $effect(() => {
    const spell = source.spell;
    const rank = source.rank;
    void source.revision;
    if (!spell?.on || source.design || rank == null || source.slide === null) return;
    if (!spell.words.has(source.slide)) return;
    const timer = setTimeout(() => void spell.refresh(rank), 120);
    return () => clearTimeout(timer);
  });

  /** The hidden field that receives the keys and the letters while a text is typed. */
  let field: TypingField | undefined = $state();
  /** Whether the field has the keyboard: the caret blinks only then. */
  let focused = $state(false);
  /** Whether the mouse was pressed in the text typed and is held: moves select. */
  let selectingText = false;
  /** The last press of the mouse, to count double and triple clicks. */
  let lastPress: Press | null = null;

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
    /** The angle reached, for a turn. */
    angle: number;
  }
  let drag: Drag | null = null;
  /** Where what is dragged would go, drawn until the session has answered. */
  let ghosts: Turned[] = $state([]);
  let guides: Guides = $state({ xs: [], ys: [] });
  /** The rubber band being drawn, in points; `null` when none is. */
  let band: Rect | null = $state(null);
  /** The revision the ghosts wait to see pass. */
  let waitingFor = -1;
  /** Whether the person asked their system for less motion: a click viewed then shows at once. */
  const stillness = matchMedia("(prefers-reduced-motion: reduce)").matches;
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

  /** Gives the keyboard to the canvas: to the text, when one is typed. */
  export function focus(): void {
    if (editing !== null) field?.focus();
    else area?.focus({ preventScroll: true });
  }

  /** Gives the keyboard to the text about to be made: the field keeps what is typed until it is there. */
  export function typeNext(): void {
    field?.focus();
  }

  /** Starts naming a work or an acronym in the text being typed, as `@` does. */
  export function name(): void {
    field?.name();
  }

  /** The place of a mouse event on the slide, in points. */
  function pointOf(event: MouseEvent): Point {
    const box = sheet!.getBoundingClientRect();
    return { x: (event.clientX - box.left) / scale, y: (event.clientY - box.top) / scale };
  }

  /** Whether an element holds a text the canvas can type in. */
  function typable(id: ElementId): boolean {
    return typableElement(source.element(id));
  }

  /** Puts a caret at the end of the text of an element: typing starts there. */
  function startTyping(id: ElementId): void {
    const element = source.element(id);
    const at = element ? startOfTyping(element) : null;
    if (at) source.select({ type: "Text", value: { from: at, to: at } });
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
    // A locked element stays where it is (the session would refuse to move it).
    if (frames.some((frame) => source.element(frame.element)?.attrs.locked === true)) return;
    const box = boundsOf(frames.map((frame) => frame.rect));
    drag = { kind, start: { x: event.clientX, y: event.clientY }, handle, frames, box, begun: false, angle: frames[0]?.rotation ?? 0 };
    sheet?.setPointerCapture(event.pointerId);
  }

  /** Starts a rubber band at a point of the slide. */
  function beginBand(event: PointerEvent, point: Point): void {
    const box = { x: point.x, y: point.y, width: 0, height: 0 };
    drag = { kind: "band", start: { x: event.clientX, y: event.clientY }, handle: null, frames: [], box, begun: false, angle: 0 };
    sheet?.setPointerCapture(event.pointerId);
  }

  /**
   * A double click on a text box, a shape or a table types in it: the session puts the
   * caret where the letters are, the word there selected. (In a text already typed,
   * the press itself said so: see `pressedInText`.)
   */
  function doubleClicked(event: MouseEvent): void {
    if (editing !== null) return;
    const point = pointOf(event);
    const hit = hitAt(source.frames, point);
    if (!hit) return;
    // Inside a group, the session finds the element whose text is under the mouse. The
    // model of the presentation comes after its frames: an element not known yet is
    // left to the session, which puts no caret in an element without a text.
    const element = source.element(hit.element);
    if (element && !(typable(hit.element) || element.kind.type === "Group")) return;
    source.input({ type: "Click", value: { x: point.x, y: point.y, extend: false, count: 2 } });
    // The field takes the keyboard at once: what is typed before the session has answered
    // goes to the text too.
    if (element && typable(hit.element)) field?.focus();
  }

  /**
   * A press in the text being typed: the caret goes there (with Shift, the selection
   * grows to there; twice, a word; three times, the whole text). Gives whether the
   * press was in it.
   */
  function pressedInText(event: PointerEvent, point: Point): boolean {
    if (editing === null || !editedFrame || !contains(editedFrame, point)) return false;
    field?.focus();
    selectingText = true;
    sheet?.setPointerCapture(event.pointerId);
    const count = lastPress?.count ?? 1;
    source.input({ type: "Click", value: { x: point.x, y: point.y, extend: event.shiftKey, count } });
    return true;
  }

  function pressed(event: PointerEvent): void {
    const slide = place;
    if (event.button !== 0 || slide === null) return;
    event.preventDefault();
    lastPress = nextPress(lastPress, event.timeStamp, event.clientX, event.clientY);
    const point = pointOf(event);
    if (pressedInText(event, point)) return;
    area?.focus({ preventScroll: true });
    const grab = grabbed(point);
    if (grab) return begin(grab.kind, event, grab.frames, grab.handle);
    const hit = hitAt(source.frames, point);
    if (event.shiftKey || !hit) {
      source.select(afterClick(source.selection, slide, hit?.element ?? null, event.shiftKey));
      if (!hit) beginBand(event, point);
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
    if (selectingText) {
      // `buttons` says which buttons are held now: the drag ends if the button was
      // released outside the window.
      if ((event.buttons & 1) === 0) selectingText = false;
      else source.input({ type: "Drag", value: pointOf(event) });
      return;
    }
    if (!drag) {
      cursor = cursorAt(pointOf(event));
      return;
    }
    const [dx, dy] = [(event.clientX - drag.start.x) / scale, (event.clientY - drag.start.y) / scale];
    if (!drag.begun && Math.hypot(dx * scale, dy * scale) < START) return;
    drag.begun = true;
    if (drag.kind === "band") {
      band = rectBetween(drag.box, pointOf(event));
      return;
    }
    const ids = drag.frames.map((frame) => frame.element);
    const targets = targetsOf(source.frames, ids, size, snapping.grid);
    const reach = event.altKey || !snapping.on ? 0 : SNAP / scale;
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

  function released(event: PointerEvent): void {
    selectingText = false;
    const done = drag;
    drag = null;
    guides = { xs: [], ys: [] };
    if (done?.kind === "band") return bandReleased(band, event.shiftKey);
    if (!done?.begun || ghosts.length === 0) {
      ghosts = [];
      // A click, not a drag: an empty place of the layout is typed in at once.
      const clicked = done?.kind === "move" && done.frames.length === 1 ? done.frames[0] : null;
      if (clicked && !event.shiftKey && emptyPlace(source.element(clicked.element)) !== null) {
        source.input({ type: "Click", value: { ...pointOf(event), extend: false, count: 1 } });
        field?.focus();
      }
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

  /** A rubber band let go: what it touched is selected (with Shift, added). */
  function bandReleased(drawn: Rect | null, add: boolean): void {
    band = null;
    const slide = place;
    if (drawn === null || slide === null) return;
    const touched = touchedBy(source.frames, drawn).map((frame) => frame.element);
    source.select(afterBand(source.selection, slide, touched, add));
  }

  /** Whether a drag over the canvas carries files: the canvas takes pictures then. */
  function draggedOver(event: DragEvent): void {
    if (!source.addPictureData || !event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  }

  /** Pictures dropped on the canvas: each copied into the presentation and put where it was dropped. */
  async function dropped(event: DragEvent): Promise<void> {
    const works = Array.from(event.dataTransfer?.files ?? []).find((file) => /\.bib$/i.test(file.name));
    if (works && source.importWorks) {
      event.preventDefault();
      await source.importWorks(await works.text());
      return;
    }
    const files = Array.from(event.dataTransfer?.files ?? []).filter((file) => isPicture(file.name, file.type));
    if (files.length === 0 || !sheet) return;
    event.preventDefault();
    const point = pointOf(event);
    for (const [rank, file] of files.entries()) {
      // Several pictures go a little apart. A refusal is shown by the window (`refused`).
      const at = { x: point.x + rank * 20, y: point.y + rank * 20 };
      await placePicture(source, file, file.name, at).catch(() => {});
    }
  }

  /**
   * A letter pressed while no text is typed: typing starts at the end of the text of the box
   * selected, or of the first one of the slide (its title). The field takes the keyboard before
   * the browser gives it the letter, and keeps it until the caret is there.
   */
  function typeHere(): void {
    const top = source.frames.filter((frame) => frame.group === null).map((frame) => frame.element);
    const wanted = chosen.length === 0 ? top.find(typable) : chosen.length === 1 ? enteredBy(source.element(chosen[0]!))?.id : undefined;
    if (wanted === undefined) return;
    startTyping(wanted);
    field?.focus();
  }

  /** Selects the whole text of the first box, the title of a presentation just made: typing replaces it. */
  export function typeTitle(): void {
    const first = source.frames.map((frame) => source.element(frame.element)).find((element) => element?.kind.type === "Text");
    const to = first ? startOfTyping(first) : null;
    if (!first || !to) return;
    source.select({ type: "Text", value: { from: { ...to, part: { type: "Paragraph", value: 0 }, offset: 0 }, to } });
    field?.focus();
  }

  /** A key pressed while nothing in the window has the keyboard is for the slide. */
  export function strayKey(event: KeyboardEvent): void {
    focus();
    keyDown(event);
  }

  function keyDown(event: KeyboardEvent): void {
    const slide = place;
    if (slide === null || editing !== null || over) return;
    const action = canvasAction(event);
    if (!action) return;
    if (action.type === "type") return typeHere();
    event.preventDefault();
    const top = source.frames.filter((frame) => frame.group === null).map((frame) => frame.element);
    switch (action.type) {
      case "nudge":
        // With nothing to move, the arrows go through the slides.
        if (chosen.length > 0) source.run({ type: "Nudge", value: action.by });
        else source.turn?.(action.by.x + action.by.y > 0 ? 1 : -1);
        break;
      case "turn":
        source.turn?.(action.by);
        break;
      case "delete":
        if (chosen.length > 0) source.run({ type: "Delete" });
        break;
      case "deselect":
        source.select(nothingIn(slide));
        break;
      case "next": {
        const next = nextElement(top, chosen[0] ?? null, action.back);
        if (next !== null) source.select(afterClick(source.selection, slide, next, false));
        break;
      }
      case "menu": {
        const frame = chosenFrames[0]?.rect;
        const box = (sheet ?? area)?.getBoundingClientRect();
        if (box) onmenu?.(box.left + (frame ? frame.x + frame.width / 2 : 0) * scale, box.top + (frame ? frame.y + frame.height / 2 : 0) * scale);
        break;
      }
      case "edit": {
        // A group is entered: typing goes to the first element inside with a text.
        const entered = chosen.length === 1 ? enteredBy(source.element(chosen[0]!)) : null;
        if (entered) startTyping(entered.id);
        break;
      }
    }
  }

  /** The person left the text of a box: the box itself is selected again. */
  function leaveText(): void {
    const slide = place;
    if (editing !== null && slide !== null) source.select(afterClick(null, slide, editing, false));
    area?.focus({ preventScroll: true });
  }

  /**
   * Right click: in the text being typed, the caret goes where the button was pressed (unless
   * the click is in what is selected) and the menu of the word opens there. Elsewhere, what
   * is under the mouse is selected, unless it is already, and its menu opens.
   */
  async function contextMenu(event: MouseEvent): Promise<void> {
    event.preventDefault();
    const point = pointOf(event);
    if (editing === null || !editedFrame || !contains(editedFrame, point)) return elementMenu(event, point);
    if (!oncontext) return;
    field?.focus();
    const inside = text?.boxes.some(
      (box) => box.left <= point.x && point.x <= box.right && box.top <= point.y && point.y <= box.bottom,
    );
    if (!inside) {
      const shown = source.nextShown?.();
      source.input({ type: "Click", value: { x: point.x, y: point.y, extend: false, count: 1 } });
      await shown;
    }
    oncontext(event.clientX, event.clientY);
  }

  /** Selects the element under the mouse, or nothing, and opens the menu of what is selected. */
  function elementMenu(event: MouseEvent, point: Point): void {
    if (!onmenu || place === null) return;
    const hit = hitAt(source.frames, point)?.element ?? null;
    if (hit === null || !chosen.includes(hit)) source.select(afterClick(source.selection, place, hit, false));
    area?.focus({ preventScroll: true });
    onmenu(event.clientX, event.clientY);
  }

  /** Opens the menu at the caret: what the menu key and Shift+F10 do. */
  function menuAtCaret(): void {
    const caret = text?.caret;
    if (!oncontext || !sheet || !caret || !editedFrame) return;
    const at = turned({ x: caret.x, y: caret.bottom }, centerOf(editedFrame.rect), editedFrame.rotation);
    const box = sheet.getBoundingClientRect();
    oncontext(box.left + at.x * scale, box.top + at.y * scale + 2);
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
  ondragover={draggedOver}
  ondrop={dropped}
>
  {#if place !== null}
    <!-- The pointer is the way to work on the sheet; the keyboard goes through the area. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="sheet"
      bind:this={sheet}
      data-slide={source.slide}
      data-design={source.design?.value}
      style:width="{size.width * scale}px"
      style:height="{size.height * scale}px"
      style:cursor={cursor}
      onpointerdown={pressed}
      onpointermove={movedOver}
      onpointerup={released}
      ondblclick={doubleClicked}
      oncontextmenu={contextMenu}
      onpointercancel={released}
    >
      {#if source.drawn}
        <LayeredSlide slide={source.drawn.slide} held={source.drawn.held} click={source.drawn.click} {scale} plays={!stillness} />
      {:else if source.page}
        <img src={images.of(pageKey, source.page)} alt="" draggable="false" decoding="sync" />
      {/if}
      <Overlay
        {size}
        {scale}
        frames={source.frames}
        chosen={editing === null && !over ? chosenFrames : []}
        {ghosts}
        {guides}
        {band}
        handle={HANDLE}
        stem={STEM}
        edited={editedFrame}
        {text}
        blinking={focused}
        {squiggles}
        grid={snapping.grid}
        {places}
      />
      <EmptyPlaces {source} {editing} {scale} />
      <TypingField
        bind:this={field}
        bind:focused
        {source}
        {editing}
        frame={editedFrame}
        {scale}
        onleave={leaveText}
        onmenu={menuAtCaret}
      />
      {@render over?.(scale)}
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
    box-shadow: var(--shadow-page);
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
