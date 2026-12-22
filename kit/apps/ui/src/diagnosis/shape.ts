// A call, a reply or a push described without what it holds of the document.
//
// The log says what passed between a window and the program, and must be fit to be sent to
// someone else: every string is replaced by its length, but for the names decker gives (the
// `type` of a message, the name of a key such as `Left`). Numbers and yes/no stay.

import { mode } from "./lines";

/** The most characters a description takes. */
const LONGEST = 400;

/** The most entries of a list or an object described. */
const ENTRIES = 6;

/** How long a text must be for its mark to be given: of a shorter one, the mark would tell the letters. */
const MARKED = 8;

/** Changes the marks from one window to the next, so that they cannot be looked up. */
const salt = Math.floor(Math.random() * 0xffffffff);

/**
 * A text by its length and a mark: two equal texts of one window have the same mark, which is
 * how a text sent twice, or come back changed, is seen in a log.
 */
export function hidden(text: string): string {
  if (text.length < MARKED) return `text(${text.length})`;
  let mark = salt;
  for (let at = 0; at < text.length; at += 1) mark = Math.imul(mark ^ text.charCodeAt(at), 0x01000193) >>> 0;
  return `text(${text.length})#${(mark & 0xffff).toString(16).padStart(4, "0")}`;
}

/** Whether a string under `name` in an object of a `type` is a name decker gives, not a text. */
function given(name: string, type: unknown, value: string): boolean {
  return (name === "type" || (name === "key" && type === "Key")) && /^[A-Z]\w{0,40}$/.test(value);
}

/** Describes a value; `name` is the field it is in, `type` that of the object around. */
function described(value: unknown, name: string, type: unknown): string {
  if (typeof value === "string") return given(name, type, value) ? value : hidden(value);
  // A place on a page is known well enough to a tenth of a point.
  if (typeof value === "number") return String(Math.round(value * 10) / 10);
  if (value === null || typeof value !== "object") return String(value);
  if (Array.isArray(value)) {
    if (value.length > ENTRIES) return `[${value.length} items]`;
    return `[${value.map((item) => described(item, "", null)).join(", ")}]`;
  }
  const object = value as Record<string, unknown>;
  // A message is written as decker's code does: `Click {page: 1, x: 20}`.
  if (typeof object.type === "string") {
    const inside = "value" in object ? ` ${described(object.value, "", object.type)}` : "";
    return `${described(object.type, "type", null)}${inside}`;
  }
  const fields = Object.entries(object);
  const shown = fields.slice(0, ENTRIES).map(([field, held]) => `${field}: ${described(held, field, type)}`);
  if (fields.length > ENTRIES) shown.push(`${fields.length - ENTRIES} more`);
  return `{${shown.join(", ")}}`;
}

/** What a message is, in one line; with its text when the person asked for it (`DECKER_DEBUG=text`). */
export function shapeOf(message: unknown): string {
  const line = mode.text ? (JSON.stringify(message) ?? "") : described(message, "", null);
  const longest = mode.text ? LONGEST * 10 : LONGEST;
  return line.length > longest ? `${line.slice(0, longest)}…` : line;
}
