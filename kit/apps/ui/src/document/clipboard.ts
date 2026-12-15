// What a paste does, decided from what the clipboard holds. No window, no session: a
// function of the clipboard, so that it is tested on its own.
//
// Decker's own copy wins: what decker put there comes back as the source it was. Else the
// HTML of another program (Word, a browser), then plain text, then a picture. A picture
// alone beats HTML that is only the picture's tag (a browser's "copy image").

import type { ClipboardContents } from "../backend/backend";
import type { Input } from "../wire/Input";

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
  | { type: "picture"; picture: Blob };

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
 * What pasting does with the clipboard. `copied` is the text decker last put there, which
 * tells its own copies from text of other programs.
 */
export function planPaste(clip: ClipboardContents, copied: string | null, mode: PasteMode): Paste {
  const { text, html, picture } = clip;
  const input = (source: boolean): Paste => ({ type: "input", input: { type: "Paste", value: { text, source } } });
  if (mode === "source") return text === "" ? { type: "nothing" } : input(true);
  if (mode === "plain") return text === "" ? { type: "nothing" } : input(false);
  if (text !== "" && text === copied) return input(true);
  if (picture && text === "") return { type: "picture", picture };
  if (hasContent(html)) return { type: "html", html };
  if (text !== "") return input(false);
  return picture ? { type: "picture", picture } : { type: "nothing" };
}
