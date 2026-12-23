// The summary of an entry, read from its Markdown into what a window draws: paragraphs, lists,
// emphasis, formulas, citations of other entries.
//
// It is the part of decker's Markdown a note of a few paragraphs needs. What is not of it stays
// as it is typed: a summary is a person's text and nothing of it may disappear.

/** A piece of a line. */
export type Piece =
  | { type: "text" | "strong" | "emphasis" | "code"; text: string }
  /** A formula, in Typst. */
  | { type: "math"; source: string }
  /** A citation of entries of the library. */
  | { type: "cite"; keys: string[]; text: string }
  /** A web address. */
  | { type: "link"; text: string; address: string };

/** A paragraph, a heading, or a list. */
export type Block =
  | { type: "paragraph" | "heading"; pieces: Piece[] }
  | { type: "list"; ordered: boolean; items: Piece[][] };

/** What starts an item: "- ", "* ", "1. ". */
const ITEM = /^\s*(?:[-*+]|(\d+)[.)])\s+(.*)$/;

/**
 * The pieces of a line, in the order they are tried at each place: code first, since nothing in
 * it is read, then formulas, then the rest.
 */
const PIECE =
  /`([^`]+)`|\$([^$]+)\$|\[([^\]]*@[^\]]+)\]|\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)|\*\*(.+?)\*\*|(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?!\w)|(?<!\w)_(?!\s)(.+?)(?<!\s)_(?!\w)|(?<![\w@.])@([\p{L}\d][\p{L}\d_:./+-]*[\p{L}\d]|[\p{L}\d])/gu;

/** The keys in the brackets of a citation: `@roe2001, p. 3; @poe`. */
function keysIn(text: string): string[] {
  return [...text.matchAll(/@([\p{L}\d][\p{L}\d_:./+-]*)/gu)].map((found) => (found[1] ?? "").replace(/[.:/-]+$/, ""));
}

/** Reads the pieces of a line. */
export function piecesOf(line: string): Piece[] {
  const pieces: Piece[] = [];
  let at = 0;
  for (const found of line.matchAll(PIECE)) {
    if (found.index > at) pieces.push({ type: "text", text: line.slice(at, found.index) });
    const [whole, code, math, cited, link, address, strong, star, low, key] = found;
    if (code !== undefined) pieces.push({ type: "code", text: code });
    else if (math !== undefined) pieces.push({ type: "math", source: math.trim() });
    else if (cited !== undefined) pieces.push({ type: "cite", keys: keysIn(cited), text: cited });
    else if (link !== undefined && address !== undefined) pieces.push({ type: "link", text: link, address });
    else if (strong !== undefined) pieces.push({ type: "strong", text: strong });
    else if (key !== undefined) pieces.push({ type: "cite", keys: [key], text: whole });
    else pieces.push({ type: "emphasis", text: star ?? low ?? "" });
    at = found.index + whole.length;
  }
  if (at < line.length) pieces.push({ type: "text", text: line.slice(at) });
  return pieces;
}

/** Reads a summary. */
export function blocksOf(markdown: string): Block[] {
  const blocks: Block[] = [];
  /** The lines of the paragraph or the item being read. */
  let lines: string[] = [];
  let list: { type: "list"; ordered: boolean; items: Piece[][] } | null = null;
  const close = (): void => {
    const pieces = piecesOf(lines.join(" "));
    if (lines.length > 0 && list) list.items.push(pieces);
    else if (lines.length > 0) blocks.push({ type: "paragraph", pieces });
    lines = [];
  };
  for (const line of markdown.replace(/\r\n?/g, "\n").split("\n")) {
    const item = ITEM.exec(line);
    const heading = /^#{1,6}\s+(.*)$/.exec(line);
    if (item) {
      close();
      const ordered = item[1] !== undefined;
      if (!list || list.ordered !== ordered) {
        list = { type: "list", ordered, items: [] };
        blocks.push(list);
      }
      lines = [item[2] ?? ""];
    } else if (heading) {
      close();
      list = null;
      blocks.push({ type: "heading", pieces: piecesOf(heading[1] ?? "") });
    } else if (line.trim() === "") {
      close();
      // A blank line between two items keeps the list; what follows and is no item ends it.
    } else {
      if (lines.length === 0) list = null;
      lines.push(line.trim());
    }
  }
  close();
  return blocks;
}

/** The formulas of a summary, each once: they are drawn by the Rust side, all together. */
export function formulasOf(blocks: Block[]): string[] {
  const lines = blocks.flatMap((block) => (block.type === "list" ? block.items : [block.pieces]));
  return [...new Set(lines.flat().flatMap((piece) => (piece.type === "math" ? [piece.source] : [])))];
}

/** The first words of a summary without its marks, for a line of a list. */
export function firstWords(markdown: string, most = 160): string {
  const block = blocksOf(markdown).find((one) => one.type !== "heading");
  if (!block) return "";
  const pieces = block.type === "list" ? (block.items[0] ?? []) : block.pieces;
  const text = pieces.map((piece) => (piece.type === "math" ? piece.source : piece.text)).join("");
  return text.length > most ? `${text.slice(0, most).trimEnd()}…` : text;
}
