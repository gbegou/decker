// The ink of decker Talk: strokes of the pen and the highlighter drawn over a slide or a
// page while presenting, kept per slide for the time of the talk and never saved.
//
// The presenter's window draws; each change goes to the host as an `InkChange` (`TalkInk`),
// which keeps the strokes of the whole talk and pushes the change to every window
// (`Event::Ink`), so the audience sees the line as it is drawn. The functions here are the
// windows' side, with no window: changing the strokes as the host does (`Ink::apply` in
// `decker-session/src/slides/presenting.rs`), turning a stroke into the lines of an SVG
// picture, and finding the stroke the eraser touches.
//
// A point is across and down in ten-thousandths of the slide's width and height, with the
// pressure of a stylus from 0 to 100 (`InkPoint`): the same place on any screen.

import type { InkChange } from "../wire/InkChange";
import type { InkEdit } from "../wire/InkEdit";
import type { InkPoint } from "../wire/InkPoint";
import type { InkPlace } from "../wire/InkPlace";
import type { PlaceInk } from "../wire/PlaceInk";
import type { InkStroke } from "../wire/InkStroke";

/** The unit of the points: ten thousand of them across the slide, and down it. */
export const INK_UNIT = 10000;

/** The pressure given when the device gives none (a mouse, most fingers). */
export const USUAL_PRESSURE = 50;

/** The strokes of a talk, by place (`placeKey`). A new map after each change, for `$state.raw`. */
export type InkBook = ReadonlyMap<string, readonly InkStroke[]>;

/** The key of a place in an `InkBook`: "Slide:3", "Page:0". */
export function placeKey(place: InkPlace): string {
  return `${place.type}:${place.value}`;
}

/** The strokes of a place after an edit: the same rules as the host's. */
export function edited(strokes: readonly InkStroke[], edit: InkEdit): InkStroke[] {
  switch (edit.type) {
    case "Start":
      return [...strokes, edit.value];
    case "Extend": {
      const last = strokes.at(-1);
      if (!last) return [...strokes];
      return [...strokes.slice(0, -1), { ...last, points: [...last.points, ...edit.value] }];
    }
    case "Undo":
      return strokes.slice(0, -1);
    case "Erase":
      return strokes.filter((_, rank) => rank !== edit.value);
    case "Clear":
      return [];
  }
}

/** The book after a change. A place left with no stroke is taken out. */
export function applied(book: InkBook, change: InkChange): InkBook {
  const key = placeKey(change.place);
  const strokes = edited(book.get(key) ?? [], change.edit);
  const next = new Map(book);
  if (strokes.length === 0) next.delete(key);
  else next.set(key, strokes);
  return next;
}

/** A book of the strokes a window learns when it attaches to a talk (`Followed.ink`). */
export function bookOf(all: readonly PlaceInk[]): InkBook {
  return new Map(all.map((place) => [placeKey(place.place), place.strokes]));
}

/** A box on the screen, as `getBoundingClientRect` gives it. */
export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/**
 * A point of ink at a place of the screen on a slide drawn in `box`, with a pressure from 0
 * to 1 as pointer events give it (0 when the device gives none: then the usual pressure).
 * Places just off the slide are kept on its edge, so a line drawn to the edge reaches it.
 */
export function inkPoint(x: number, y: number, box: Box, pressure: number): InkPoint {
  const across = Math.min(Math.max((x - box.left) / box.width, 0), 1);
  const down = Math.min(Math.max((y - box.top) / box.height, 0), 1);
  const pressed = pressure > 0 ? Math.round(Math.min(pressure, 1) * 100) : USUAL_PRESSURE;
  return [Math.round(across * INK_UNIT), Math.round(down * INK_UNIT), pressed];
}

/** One line of a stroke as an SVG picture draws it: a path, its width, and how it looks. */
export interface InkLine {
  /** The path's `d`, in units where the slide is `INK_UNIT` wide and `INK_UNIT × height / width` high. */
  d: string;
  /** Its width, in the same units. */
  width: number;
  color: string;
  /** How opaque it is: a highlighter is seen through. */
  opacity: number;
  /** Whether its ends are square (a highlighter) or round (a pen). */
  square: boolean;
}

/** How much wider a pen's line is at a pressure than at the usual one. */
export function pressureFactor(pressure: number): number {
  return 0.4 + (1.2 * pressure) / 100;
}

/** A point in the units of the picture: down is scaled by the slide's height to width. */
function placed(point: InkPoint, tall: number): [number, number] {
  return [point[0], (point[1] * tall) / INK_UNIT];
}

/** A smooth path through points: straight to the first middle, then curves through the middles. */
export function smoothPath(points: readonly [number, number][]): string {
  const [first] = points;
  if (!first) return "";
  if (points.length === 1) return `M${first[0]} ${first[1]}l0.01 0`;
  let d = `M${first[0]} ${first[1]}`;
  for (let rank = 1; rank < points.length - 1; rank++) {
    const [x, y] = points[rank]!;
    const [nx, ny] = points[rank + 1]!;
    d += `Q${x} ${y} ${(x + nx) / 2} ${(y + ny) / 2}`;
  }
  const last = points.at(-1)!;
  return `${d}L${last[0]} ${last[1]}`;
}

/**
 * The lines that draw a stroke on a slide `ratio` times as high as wide. A highlighter, and
 * a pen drawn at one pressure, are one line; a pen whose pressure changes is cut where it
 * changes, each piece as wide as its pressure asks.
 */
export function inkLines(stroke: InkStroke, ratio: number): InkLine[] {
  const tall = INK_UNIT * ratio;
  const style = {
    color: stroke.color,
    opacity: stroke.tool === "Highlighter" ? 0.38 : 1,
    square: stroke.tool === "Highlighter",
  };
  const points = stroke.points;
  if (stroke.tool === "Highlighter" || points.every((point) => point[2] === points[0]?.[2])) {
    const factor = stroke.tool === "Highlighter" ? 1 : pressureFactor(points[0]?.[2] ?? USUAL_PRESSURE);
    return [{ ...style, d: smoothPath(points.map((point) => placed(point, tall))), width: stroke.width * factor }];
  }
  const lines: InkLine[] = [];
  let run: [number, number][] = [placed(points[0]!, tall)];
  let pressure = points[0]![2];
  for (const point of points.slice(1)) {
    run.push(placed(point, tall));
    if (point[2] !== pressure) {
      lines.push({ ...style, d: smoothPath(run), width: stroke.width * pressureFactor((pressure + point[2]) / 2) });
      run = [placed(point, tall)];
      pressure = point[2];
    }
  }
  if (run.length > 1) lines.push({ ...style, d: smoothPath(run), width: stroke.width * pressureFactor(pressure) });
  return lines;
}

/** How far a point is from a segment, in the units of the picture. */
function distanceToSegment(point: [number, number], a: [number, number], b: [number, number]): number {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const length = dx * dx + dy * dy;
  const along = length === 0 ? 0 : Math.max(0, Math.min(1, ((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / length));
  return Math.hypot(point[0] - (a[0] + along * dx), point[1] - (a[1] + along * dy));
}

/**
 * The rank of the stroke the eraser touches at a point, the last drawn first; `null` when
 * none is within `reach` (in ten-thousandths of the width) of the point, beyond its own width.
 */
export function strokeAt(strokes: readonly InkStroke[], point: InkPoint, reach: number, ratio: number): number | null {
  const tall = INK_UNIT * ratio;
  const at = placed(point, tall);
  for (let rank = strokes.length - 1; rank >= 0; rank--) {
    const stroke = strokes[rank]!;
    const near = reach + stroke.width / 2;
    const placedPoints = stroke.points.map((one) => placed(one, tall));
    if (placedPoints.length === 1 && Math.hypot(at[0] - placedPoints[0]![0], at[1] - placedPoints[0]![1]) <= near) return rank;
    for (let index = 1; index < placedPoints.length; index++) {
      if (distanceToSegment(at, placedPoints[index - 1]!, placedPoints[index]!) <= near) return rank;
    }
  }
  return null;
}

/** The colors offered for the pen, in order: what presenters usually reach for. */
export const PEN_COLORS = ["#d81b60", "#1e88e5", "#2e7d32", "#111111", "#f9a825", "#ffffff"] as const;

/** The colors offered for the highlighter. */
export const HIGHLIGHTER_COLORS = ["#ffeb3b", "#76ff03", "#40c4ff", "#ff4081"] as const;

/** The widths offered, in ten-thousandths of the slide's width: thin, medium, thick. */
export const PEN_WIDTHS = [18, 32, 60] as const;

/** The width of the highlighter, in ten-thousandths of the slide's width. */
export const HIGHLIGHTER_WIDTH = 220;
