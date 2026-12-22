// What a window says of itself in the diagnostics: its web view, who has the keyboard, what
// came of the keys and the calls, the document as it shows it. No text of the document.

import { shapeOf } from "./shape";
import { calls } from "./calls";
import { elementText, seen } from "./input";
import { lastLines, lostLines, mode } from "./lines";

/** What the diagnostics need of an open document or presentation. */
export interface DocumentState {
  pages: { length: number } | { size: number };
  revision: number;
  modified: boolean;
  refused: string | null;
  diagnostics: readonly { severity: string }[];
  /** What is selected and where the caret is, as the program last said it. */
  shown: { selection: unknown; caret?: unknown } | null;
}

/** What a window shows of its document, one line each. */
export function documentLines(open: DocumentState): string[] {
  const pages = "length" in open.pages ? open.pages.length : open.pages.size;
  const errors = open.diagnostics.filter((remark) => remark.severity === "Error").length;
  return [
    `document: ${pages} pages here, revision ${open.revision}, ${open.modified ? "not saved" : "saved"}, ${open.diagnostics.length} remarks, ${errors} errors`,
    `selection: ${open.shown ? shapeOf(open.shown.selection) : "none"}`,
    `caret: ${open.shown?.caret ? shapeOf(open.shown.caret) : "none"}`,
    `refused last: ${open.refused ?? "nothing"}`,
  ];
}

/** What the window says of itself. `name` is the window, `document` the lines of what is open. */
export function pageLines(name: string, document_: string[]): string[] {
  const has = document.hasFocus() ? "has" : "does NOT have";
  const lines = [
    `window: ${name}, ${window.innerWidth}x${window.innerHeight}, scale ${window.devicePixelRatio}, ${document.visibilityState}`,
    `web view: ${navigator.userAgent}`,
    `language of the page: ${navigator.language}`,
    `keyboard: the page ${has} it; it is in ${elementText(document.activeElement)}`,
    `keys: ${seen.keys} seen, ${seen.unhandled} nobody handled, ${seen.typed} texts typed, ${seen.composed} composed`,
    `last keys: ${seen.last.join("; ") || "none"}`,
    `calls: ${calls.answered}; ${calls.refused} refused, ${calls.lost} not answered; ${calls.pushes} pushes`,
    `from an edit to its page: ${calls.edits}`,
    ...document_,
  ];
  if (lostLines() > 0) lines.push(`${lostLines()} lines did not reach the log; the last ones:`, ...lastLines().slice(-20));
  return lines;
}

/** The diagnostics when the program does not answer: what the window knows by itself. */
export function aloneText(why: string, lines: string[]): string {
  const text = [
    `decker diagnostics: the program did not answer (${why}); this is what the window knows.`,
    "It holds no text of a document.",
    "",
    "== Window",
    ...lines,
    "",
    "== Last lines of the window",
    ...lastLines(),
  ].join("\n");
  // The program would hide what is between quotes, which may quote the document.
  return mode.text ? text : text.replace(/`[^`\n]*`|"[^"\n]*"|“[^”\n]*”|«[^»\n]*»/g, (quoted) => `"…(${quoted.length - 2})"`);
}
