// Cropping, as the panel of a picture shows it: what is cut off each edge in percent of the
// whole picture. The presentation keeps it in points of the picture's natural size, which
// nobody knows by heart; the session gives that size (`SlidesPictureSize`).

import type { Backend } from "../backend/backend";
import type { Crop } from "../wire/Crop";
import type { Size } from "../wire/Size";

/** The edges of a picture, in the order of their fields. */
export const EDGES = ["left", "right", "top", "bottom"] as const;
export type Edge = (typeof EDGES)[number];

/** The most that is cut off one edge and the one across, together, in percent. */
const MOST = 95;

/** The side of a picture an edge is measured along. */
const along = (edge: Edge, natural: Size): number => (edge === "left" || edge === "right" ? natural.width : natural.height);

/** The edge across from another. */
const ACROSS: Record<Edge, Edge> = { left: "right", right: "left", top: "bottom", bottom: "top" };

/** What is cut off an edge, in percent, to a tenth. */
export function percentOf(crop: Crop | null, edge: Edge, natural: Size): number {
  return Math.round(((crop?.[edge] ?? 0) / along(edge, natural)) * 1000) / 10;
}

/** The crop with another cut off an edge, in percent; something of the picture is always left. */
export function cutTo(crop: Crop | null, edge: Edge, percent: number, natural: Size): Crop {
  const whole = crop ?? { left: 0, bottom: 0, right: 0, top: 0 };
  const most = MOST - percentOf(whole, ACROSS[edge], natural);
  return { ...whole, [edge]: (Math.max(0, Math.min(percent, most)) / 100) * along(edge, natural) };
}

/** Asks the session for the natural size of a picture; `null` when it cannot be read. */
export async function naturalSize(backend: Backend, session: number, source: string): Promise<Size | null> {
  const reply = await backend.call({ type: "SlidesPictureSize", value: { session, source } });
  return reply.type === "PictureSize" ? reply.value : null;
}
