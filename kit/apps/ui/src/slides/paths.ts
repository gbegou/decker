// Paths, as they are drawn and edited on the canvas (PathLayer.svelte): a line drawn by hand
// made smooth, nodes added, taken away, made corners or curves.
//
// Here nodes are in points of the slide, handles as offsets from their node. The
// presentation keeps them in fractions of the shape's box; the session turns one into the
// other (`DrawPath`, `SetPath`).

import type { PathNode } from "../wire/PathNode";
import type { Point } from "../wire/Point";
import type { Rect } from "../wire/Rect";

const ORIGIN: Point = { x: 0, y: 0 };
const plus = (a: Point, b: Point | null): Point => (b ? { x: a.x + b.x, y: a.y + b.y } : a);
const minus = (a: Point, b: Point): Point => ({ x: a.x - b.x, y: a.y - b.y });
const times = (a: Point, by: number): Point => ({ x: a.x * by, y: a.y * by });
const distance = (a: Point, b: Point): number => Math.hypot(a.x - b.x, a.y - b.y);

/** A corner at a point. */
export const corner = (point: Point): PathNode => ({ point, before: null, after: null });

/** The nodes of a shape in points of the slide, from its box there (before it is rotated). */
export function onSlide(nodes: readonly PathNode[], rect: Rect): PathNode[] {
  const by = ({ x, y }: Point): Point => ({ x: x * rect.width, y: y * rect.height });
  return nodes.map(({ point, before, after }) => ({
    point: plus(by(point), rect),
    before: before && by(before),
    after: after && by(after),
  }));
}

/** The pieces of a path: the node each starts and ends at. */
function pieces(nodes: readonly PathNode[], closed: boolean): [PathNode, PathNode][] {
  const joined = closed && nodes.length > 1 ? [...nodes, nodes[0]!] : nodes;
  return joined.slice(1).map((to, rank) => [joined[rank]!, to]);
}

/** The path as SVG draws it. */
export function drawnPath(nodes: readonly PathNode[], closed: boolean): string {
  const first = nodes[0];
  if (!first) return "";
  const pair = ({ x, y }: Point) => `${x} ${y}`;
  const curves = pieces(nodes, closed).map(
    ([from, to]) => `C ${pair(plus(from.point, from.after))} ${pair(plus(to.point, to.before))} ${pair(to.point)}`,
  );
  return [`M ${pair(first.point)}`, ...curves, ...(closed ? ["Z"] : [])].join(" ");
}

/** How far a point is from the stretch between two others. */
function fromStretch(point: Point, start: Point, end: Point): number {
  const along = minus(end, start);
  const length = along.x * along.x + along.y * along.y;
  const from = minus(point, start);
  const share = length === 0 ? 0 : Math.max(0, Math.min(1, (from.x * along.x + from.y * along.y) / length));
  return distance(point, plus(start, times(along, share)));
}

/**
 * The points that matter of a line drawn by hand: without those the others already say to
 * within `tolerance` (the Ramer-Douglas-Peucker algorithm: the point farthest from the
 * straight line is kept, and each half is looked at in the same way).
 */
export function simplified(points: readonly Point[], tolerance: number): Point[] {
  if (points.length < 3) return [...points];
  const [start, end] = [points[0]!, points.at(-1)!];
  const away = points.map((point) => fromStretch(point, start, end));
  const most = Math.max(...away);
  if (most <= tolerance) return [start, end];
  const at = away.indexOf(most);
  return [...simplified(points.slice(0, at + 1), tolerance).slice(0, -1), ...simplified(points.slice(at), tolerance)];
}

/** Handles that make the curve go smoothly through a node: along its two neighbours, a sixth of the way. */
function smooth(node: PathNode, previous: PathNode | undefined, next: PathNode | undefined): PathNode {
  const along = times(minus((next ?? node).point, (previous ?? node).point), 1 / 6);
  return { point: node.point, before: previous ? times(along, -1) : null, after: next ? along : null };
}

/**
 * The path of a line drawn by hand: smooth, with few nodes, closed when it comes back to
 * within `reach` of where it started.
 */
export function freehand(points: readonly Point[], tolerance: number, reach: number): { nodes: PathNode[]; closed: boolean } {
  const kept = simplified(points, tolerance);
  const closed = kept.length > 3 && distance(kept[0]!, kept.at(-1)!) <= reach;
  const corners = (closed ? kept.slice(0, -1) : kept).map(corner);
  const nodes = corners.map((node, rank) =>
    smooth(node, corners[rank - 1] ?? (closed ? corners.at(-1) : undefined), corners[rank + 1] ?? (closed ? corners[0] : undefined)),
  );
  return { nodes, closed };
}

/** The place of a path nearest to a point: in which piece, how far along it (0 to 1), and how far away. */
export function nearest(nodes: readonly PathNode[], closed: boolean, point: Point): { piece: number; at: number; away: number } | null {
  let best: { piece: number; at: number; away: number } | null = null;
  const STEPS = 40;
  pieces(nodes, closed).forEach((ends, piece) => {
    for (let step = 1; step < STEPS; step += 1) {
      const at = step / STEPS;
      const away = distance(cut(ends, at).middle.point, point);
      if (!best || away < best.away) best = { piece, at, away };
    }
  });
  return best;
}

/** A piece of curve cut in two without changing its shape (de Casteljau's construction). */
function cut([from, to]: [PathNode, PathNode], at: number): { from: PathNode; middle: PathNode; to: PathNode } {
  const between = (a: Point, b: Point): Point => plus(a, times(minus(b, a), at));
  const [p0, p1, p2, p3] = [from.point, plus(from.point, from.after), plus(to.point, to.before), to.point];
  const [a, b, c] = [between(p0, p1), between(p1, p2), between(p2, p3)];
  const [d, e] = [between(a, b), between(b, c)];
  const point = between(d, e);
  const straight = !from.after && !to.before;
  if (straight) return { from, middle: corner(between(p0, p3)), to };
  return {
    from: { ...from, after: minus(a, p0) },
    middle: { point, before: minus(d, point), after: minus(e, point) },
    to: { ...to, before: minus(c, p3) },
  };
}

/** The path with a node more, on a piece, the curve unchanged. */
export function withNode(nodes: readonly PathNode[], piece: number, at: number): PathNode[] {
  const next = (piece + 1) % nodes.length;
  const parts = cut([nodes[piece]!, nodes[next]!], at);
  const after = nodes.map((node, rank) => {
    if (rank === piece && rank === next) return node;
    return rank === piece ? { ...node, after: parts.from.after } : rank === next ? { ...node, before: parts.to.before } : node;
  });
  after.splice(piece + 1, 0, parts.middle);
  return after;
}

/** The path without a node; `null` when fewer than two would be left. */
export function withoutNode(nodes: readonly PathNode[], rank: number): PathNode[] | null {
  return nodes.length > 2 ? nodes.filter((_, at) => at !== rank) : null;
}

/** The path with a node made a corner when it is a curve, and a curve when it is a corner. */
export function toggled(nodes: readonly PathNode[], rank: number, closed: boolean): PathNode[] {
  return nodes.map((node, at) => {
    if (at !== rank) return node;
    if (node.before || node.after) return corner(node.point);
    const last = nodes.length - 1;
    return smooth(node, nodes[at - 1] ?? (closed ? nodes[last] : undefined), nodes[at + 1] ?? (closed ? nodes[0] : undefined));
  });
}

/** What of a path is dragged: a node, or one of its handles. */
export interface Hold {
  rank: number;
  part: "point" | "before" | "after";
}

/** The path with a node or a handle put at a point. The other handle rotates along, unless `alone`. */
export function held(nodes: readonly PathNode[], { rank, part }: Hold, to: Point, alone: boolean): PathNode[] {
  return nodes.map((node, at) => {
    if (at !== rank) return node;
    if (part === "point") return { ...node, point: to };
    const handle = minus(to, node.point);
    const other = part === "before" ? "after" : "before";
    const across = node[other];
    if (alone || !across) return { ...node, [part]: handle };
    // The curve stays smooth: the other handle keeps its length, on the same line.
    const [long, own] = [distance(across, ORIGIN), distance(handle, ORIGIN)];
    return { ...node, [part]: handle, [other]: own === 0 ? across : times(handle, -long / own) };
  });
}
