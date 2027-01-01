// What a paste does, decided from what the clipboard holds. No window, no session: a
// function of the clipboard, so that it is tested on its own.
//
// Decker's own copy wins: what decker put there comes back as the source it was. Else the
// HTML of another program (Word, a browser), then plain text, then a picture. A picture
// alone beats HTML that is only the picture's tag (a browser's "copy image").

import type { ClipboardContents } from "../backend/backend";
import type { Input } from "../wire/Input";
import { isLatexFormula } from "./latex";
import { looksLikeBibliography } from "./plain";

/** How a paste reads the clipboard: as it comes, as plain text, or as Markdown source. */
export type PasteMode = "auto" | "plain" | "source";

/** What a paste comes to. */
export type Paste =
  | { type: "nothing" }
  /** An input for the session: text pasted as source or as plain characters. */
  | { type: "input"; input: Input }
  /** HTML of another program, for the host to read as blocks. */
  | { type: "html"; html: string }
  /** A picture, to be made part of the document and put in a figure. */
  | { type: "picture"; picture: Blob }
  /** Entries in BibTeX, for the bibliography. */
  | { type: "entries"; text: string }
  /** A formula of LaTeX. */
  | { type: "latex"; text: string };

/**
 * Cells separated by tabs, as a spreadsheet or a program that prints columns gives them, as an
 * HTML table; `null` when the text is not several lines with the same number of cells.
 */
export function tableOf(text: string): string | null {
  const rows = text.replace(/\r?\n$/, "").split(/\r?\n/).map((line) => line.split("\t"));
  const columns = rows[0]!.length;
  if (rows.length < 2 || columns < 2 || rows.some((row) => row.length !== columns)) return null;
  const escaped = (cell: string) => cell.trim().replaceAll("&", "&amp;").replaceAll("<", "&lt;");
  return `<table>${rows.map((row) => `<tr>${row.map((cell) => `<td>${escaped(cell)}</td>`).join("")}</tr>`).join("")}</table>`;
}

/** Whether an HTML holds words or a table, once its scripts, styles, comments and tags are gone. */
export function hasContent(html: string): boolean {
  if (/<table[\s>]/i.test(html)) return true;
  const text = html
    .replace(/<(script|style)[\s\S]*?<\/\1\s*>/gi, "")
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<[^>]*>/g, "");
  return text.replace(/&nbsp;|\s/g, "") !== "";
}

/**
 * How many pictures an HTML shows that its paste leaves out: the clipboard has their address and not the
 * pictures. The dots that count the readers of a page or a message, one pixel wide, are not pictures.
 */
export function picturesIn(html: string): number {
  const all = html.replace(/<!--[\s\S]*?-->/g, "").match(/<img\b[^>]*>/gi) ?? [];
  return all.filter((tag) => !/\b(?:width|height)=["']?[01]["'\s/>]/i.test(tag)).length;
}

/**
 * What pasting does with the clipboard. `copied` is the text decker last put there, which
 * tells its own copies from text of other programs; `inCell` says that the caret is in a table,
 * where no other table goes.
 */
export function planPaste(clip: ClipboardContents, copied: string | null, mode: PasteMode, inCell = false): Paste {
  const { text, html, picture } = clip;
  const input = (source: boolean): Paste => ({ type: "input", input: { type: "Paste", value: { text, source } } });
  if (mode === "source") return text === "" ? { type: "nothing" } : input(true);
  if (mode === "plain") return text === "" ? { type: "nothing" } : input(false);
  if (text !== "" && text === copied) return input(true);
  if (picture && text === "") return { type: "picture", picture };
  // Before the HTML: a journal's page or an article gives these with their colors around them.
  if (looksLikeBibliography(text)) return { type: "entries", text };
  if (isLatexFormula(text)) return { type: "latex", text };
  if (hasContent(html)) return { type: "html", html };
  const table = inCell ? null : tableOf(text);
  if (table) return { type: "html", html: table };
  if (text !== "") return input(false);
  return picture ? { type: "picture", picture } : { type: "nothing" };
}
