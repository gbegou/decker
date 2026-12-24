<!--
  Drawing and editing a path, on a layer over the slide that takes the mouse and the keys
  while it is there (Canvas.svelte knows nothing of paths):

  - `freehand`: a line drawn by hand, made smooth when the button is released, closed when
    it comes back to its start;
  - `points`: a click puts a corner, a drag a curve; a click on the first point closes the
    path, Enter or a double click ends it, Backspace takes the last point back;
  - `edit`: the nodes and the handles of the path selected. A double click on the line adds
    a node, on a node makes it a curve or a corner; Tab goes from node to node, the arrows
    move one, Delete takes it away. Alt moves a handle without the one across.

  Every path drawn and every change is one command. Escape ends the tool.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { centerOf, rotated } from "../../slides/geometry";
  import { corner, drawnPath, freehand, held, nearest, onSlide, toggled, withNode, withoutNode, type Hold } from "../../slides/paths";
  import type { PathTool, SlideSource } from "../../slides/source";
  import { chosenElements } from "../../slides/selection";
  import type { PathNode } from "../../wire/PathNode";
  import type { Point } from "../../wire/Point";
  import { say } from "../../words/words";

  interface Props {
    source: SlideSource;
    tool: PathTool;
    /** How many pixels a point takes. */
    scale: number;
    /** Called when the tool is done with. */
    ondone: () => void;
  }
  let { source, tool, scale, ondone }: Props = $props();

  /** How near the mouse must be to take a node, how far a line must go to be one, and how much a line drawn by hand is simplified: in pixels. */
  const REACH = 8;
  const LEAST = 4;
  const TOLERANCE = 2.5;
  /** How far an arrow key moves a node, in points; with Shift, ten times that. */
  const STEP = 1;

  let layer: SVGSVGElement | undefined = $state();
  $effect(() => layer?.focus({ preventScroll: true }));

  /** The path being edited, as the presentation has it; `null` for none. */
  const edited = $derived.by(() => {
    if (tool !== "edit") return null;
    const [id] = chosenElements(source.selection);
    const kind = id === undefined ? undefined : source.element(id)?.kind;
    const frame = source.frames.find((one) => one.element === id && one.group === null);
    return kind?.type === "Shape" && kind.value.kind === "Path" && frame ? { shape: kind.value, frame } : null;
  });
  // The path went away (undone, or something else was selected): nothing is left to edit.
  $effect(() => {
    if (tool === "edit" && !edited) ondone();
  });

  /** The nodes as they are being changed, from a press until the presentation has the change. */
  let changed = $state.raw<PathNode[] | null>(null);
  // What comes from the presentation takes the place of what was drawn while waiting, but
  // not of a node being dragged: the answer to the change before may come during the drag.
  $effect(() => {
    void edited;
    if (!untrack(() => hold && moved)) changed = null;
  });

  /** The points under the mouse of a line drawn by hand. */
  let line = $state.raw<Point[]>([]);
  /** The nodes put one by one, and where the mouse is since. */
  let put = $state.raw<PathNode[]>([]);
  let hover = $state.raw<Point | null>(null);
  /** The node the keys act on, and what is dragged. */
  let current = $state(0);
  let hold = $state.raw<Hold | null>(null);
  /** Whether what is held has moved since the press. */
  let moved = false;

  const closed = $derived(edited?.shape.closed ?? false);
  const nodes = $derived(changed ?? (edited ? onSlide(edited.shape.path, edited.frame.rect) : put));
  const shown = $derived.by(() => {
    if (tool === "freehand") return drawnPath(line.map(corner), false);
    const next = tool === "points" && hover && !hold ? [corner(hover)] : [];
    return drawnPath([...nodes, ...next], closed);
  });
  /** How the layer rotates with the path edited. */
  const rotation = $derived.by(() => {
    if (!edited?.frame.rotation) return undefined;
    const center = centerOf(edited.frame.rect);
    return `rotate(${edited.frame.rotation} ${center.x} ${center.y})`;
  });

  /** Where the mouse is, in points of the slide, before the path edited is rotated. */
  function pointOf(event: MouseEvent): Point {
    const box = layer!.getBoundingClientRect();
    const point = { x: (event.clientX - box.left) / scale, y: (event.clientY - box.top) / scale };
    const straight = edited ? rotated(point, centerOf(edited.frame.rect), -edited.frame.rotation) : point;
    // To a hundredth of a point: the file keeps no digits that nobody can see.
    return { x: Math.round(straight.x * 100) / 100, y: Math.round(straight.y * 100) / 100 };
  }

  /** Whether two points are as good as one, on the screen. */
  const near = (one: Point, other: Point): boolean => Math.hypot(one.x - other.x, one.y - other.y) * scale <= REACH;

  /** What of the path edited is under a point: a handle shown first, then a node. */
  function holdAt(point: Point): Hold | null {
    const node = nodes[current];
    for (const part of ["after", "before"] as const) {
      const handle = node?.[part];
      if (node && handle && near(point, { x: node.point.x + handle.x, y: node.point.y + handle.y })) return { rank: current, part };
    }
    const rank = nodes.findIndex((one) => near(point, one.point));
    return rank < 0 ? null : { rank, part: "point" };
  }

  /** Sends the path edited with other nodes; `null` changes nothing. */
  function send(next: PathNode[] | null): void {
    if (!next) return;
    changed = next;
    source.run({ type: "SetPath", value: { nodes: next, closed } });
  }

  /** Puts the path drawn on the slide, when there is something of it, and ends the tool. */
  function finish(path: PathNode[], close: boolean): void {
    if (path.length > 1) source.run({ type: "DrawPath", value: { nodes: path, closed: close } });
    ondone();
  }

  function pressed(event: PointerEvent): void {
    event.stopPropagation();
    if (event.button !== 0) return;
    event.preventDefault();
    layer?.focus({ preventScroll: true });
    layer?.setPointerCapture(event.pointerId);
    const point = pointOf(event);
    moved = false;
    if (tool === "freehand") line = [point];
    else if (tool === "points") {
      if (put.length > 2 && near(point, put[0]!.point)) return finish(put, true);
      // The second press of a double click falls on the last node: it adds none.
      if (put.length > 0 && near(point, put.at(-1)!.point)) return;
      put = [...put, corner(point)];
      hold = { rank: put.length - 1, part: "after" };
    } else {
      hold = holdAt(point);
      if (hold) current = hold.rank;
    }
  }

  function movedOver(event: PointerEvent): void {
    event.stopPropagation();
    const point = pointOf(event);
    hover = point;
    if (tool === "freehand") {
      if (line.length > 0) line = [...line, point];
      return;
    }
    if (!hold) return;
    // A press is a drag once the mouse has gone some way: a click moves nothing.
    if (!moved && near(point, nodes[hold.rank]!.point) && hold.part !== "point" && tool === "points") return;
    moved = true;
    if (tool === "edit") changed = held(nodes, hold, point, event.altKey);
    else {
      const from = put[hold.rank]!.point;
      const after = { x: point.x - from.x, y: point.y - from.y };
      put = put.map((node, at) => (at === hold!.rank ? { ...node, after, before: { x: -after.x, y: -after.y } } : node));
    }
  }

  function released(event: PointerEvent): void {
    event.stopPropagation();
    const [drawn, was] = [line, hold];
    [line, hold] = [[], null];
    if (tool === "freehand" && drawn.length > 0) {
      const { nodes: path, closed: close } = freehand(drawn, TOLERANCE / scale, (2 * REACH) / scale);
      const across = Math.max(...path.map((node) => Math.hypot(node.point.x - path[0]!.point.x, node.point.y - path[0]!.point.y)));
      // A click with no line: the tool waits for one.
      if (across * scale >= LEAST) finish(path, close);
    } else if (tool === "edit" && was && moved && changed) send(changed);
  }

  function doubleClicked(event: MouseEvent): void {
    event.stopPropagation();
    if (tool === "points") return finish(put, false);
    if (tool !== "edit") return;
    const point = pointOf(event);
    const rank = nodes.findIndex((one) => near(point, one.point));
    if (rank >= 0) return send(toggled(nodes, rank, closed));
    const place = nearest(nodes, closed, point);
    if (!place || place.away * scale > REACH) return ondone();
    current = place.piece + 1;
    send(withNode(nodes, place.piece, place.at));
  }

  /** The keys on the node chosen; gives whether there was something to do. */
  function editKey(event: KeyboardEvent): boolean {
    const by = STEP * (event.shiftKey ? 10 : 1);
    const arrows: Record<string, Point> = { ArrowLeft: { x: -by, y: 0 }, ArrowRight: { x: by, y: 0 }, ArrowUp: { x: 0, y: -by }, ArrowDown: { x: 0, y: by } };
    const [arrow, node] = [arrows[event.key], nodes[current]];
    if (!node) return false;
    if (arrow) send(held(nodes, { rank: current, part: "point" }, { x: node.point.x + arrow.x, y: node.point.y + arrow.y }, false));
    else if (event.key === "Tab") current = (current + (event.shiftKey ? nodes.length - 1 : 1)) % nodes.length;
    else if (event.key === " ") send(toggled(nodes, current, closed));
    else if (event.key === "Delete" || event.key === "Backspace") {
      send(withoutNode(nodes, current));
      current = Math.max(0, current - 1);
    } else return false;
    return true;
  }

  function keyDown(event: KeyboardEvent): void {
    // The shortcuts of the app (undo, save) go on to it.
    if (event.ctrlKey || event.metaKey) return;
    if (event.key === "Escape") ondone();
    else if (event.key === "Enter") tool === "points" ? finish(put, false) : ondone();
    else if (tool === "points" && event.key === "Backspace") put = put.slice(0, -1);
    else if (tool !== "edit" || !editKey(event)) return;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<svg
  bind:this={layer}
  class="layer"
  class:edit={tool === "edit"}
  viewBox="0 0 {source.size.width} {source.size.height}"
  tabindex="0"
  role="application"
  aria-label={say(`path.${tool}`)}
  data-path-tool={tool}
  onpointerdown={pressed}
  onpointermove={movedOver}
  onpointerup={released}
  onpointercancel={() => ([line, hold, changed] = [[], null, null])}
  ondblclick={doubleClicked}
  oncontextmenu={(event) => (event.preventDefault(), event.stopPropagation())}
  onkeydown={keyDown}
>
  <g transform={rotation}>
    <path class="halo" d={shown} />
    <path class="line" d={shown} />
    {#if tool !== "freehand"}
      {#each nodes as node, rank (rank)}
        {#if rank === current || tool === "points"}
          {#each [node.before, node.after] as handle}
            {#if handle}
              {@const end = { x: node.point.x + handle.x, y: node.point.y + handle.y }}
              <line class="line" x1={node.point.x} y1={node.point.y} x2={end.x} y2={end.y} />
              <circle class="handle" data-path-handle cx={end.x} cy={end.y} r={4 / scale} />
            {/if}
          {/each}
        {/if}
        <rect
          class="node"
          class:current={tool === "edit" && rank === current}
          data-path-node={rank}
          x={node.point.x - 4 / scale}
          y={node.point.y - 4 / scale}
          width={8 / scale}
          height={8 / scale}
          rx={node.before || node.after ? 4 / scale : 0}
        />
      {/each}
    {/if}
  </g>
</svg>
<p class="hint" data-path-hint>{say(`path.${tool}Hint`)}</p>

<style>
  .layer {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    outline: none;
    cursor: crosshair;
    touch-action: none;
  }
  .layer.edit {
    cursor: default;
  }
  path,
  line {
    fill: none;
    vector-effect: non-scaling-stroke;
  }
  .line {
    stroke: var(--paper-accent);
    stroke-width: 1.5px;
  }
  /* A pale edge, so that the line is seen on any slide. */
  .halo {
    stroke: var(--paper);
    stroke-width: 4px;
    opacity: 0.6;
  }
  .node,
  .handle {
    fill: var(--paper);
    stroke: var(--paper-accent);
    stroke-width: 1.5px;
    vector-effect: non-scaling-stroke;
  }
  .edit .node,
  .edit .handle {
    cursor: move;
  }
  .node.current {
    fill: var(--paper-accent);
  }
  .hint {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 100%;
    margin: 0 0 6px;
    font-size: 12px;
    text-align: center;
    color: var(--ink-soft);
    pointer-events: none;
  }
</style>
