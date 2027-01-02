// Pasting on a slide: what the clipboard holds, where it goes.
//
// What decker copied comes back as it was. The rest is decided by the same rules as in a document (`planPaste`): the
// HTML of another program (Word, a browser) keeps its paragraphs, its lists and its bold words, plain text has a
// paragraph a line, a picture goes on the slide. The host reads the HTML, and the editor places the lines
// (`decker-slides/src/edit/pasted.rs`).

import { planPaste, picturesIn, type PasteMode } from "../document/clipboard";
import type { OpenPresentation } from "./open.svelte";
import { placePicture } from "./pictures";
import type { Clipboard } from "../wire/Clipboard";
import { say } from "../words/words";

/** What decker copied last: the copy as the session gave it, and its text, which is what the system's clipboard has. */
export interface SlidesCopied {
  clipboard: Clipboard;
  plain: string;
}

/** Pastes the clipboard where the caret is, or on the slide. `copied` is what decker put there last. */
export async function pasteOn(presentation: OpenPresentation, copied: SlidesCopied | null, mode: PasteMode): Promise<void> {
  const clip = await presentation.clipboard();
  if (mode === "auto" && copied && clip.text === copied.plain && clip.text !== "") {
    presentation.run({ type: "Paste", value: copied.clipboard });
    return;
  }
  // In a text, a table of plain text is lines; on the slide, it is a table.
  const inText = presentation.selection?.type === "Text";
  const plan = planPaste(clip, null, mode, inText);
  if (plan.type === "html") {
    presentation.pasteHtml(plan.html);
    const left = picturesIn(plan.html);
    if (left > 0) presentation.told = say("paste.picturesLeft", { count: left });
  } else if (plan.type === "entries") await presentation.importBibEntries(plan.text);
  // A refusal is kept in `refused` by `addPictureData`.
  else if (plan.type === "picture") await placePicture(presentation, plan.picture, "", null).catch(() => {});
  else if (plan.type === "latex") await pasteLatex(presentation, plan.text, inText);
  else if (plan.type === "input") presentation.run({ type: "PastePlain", value: clip.text });
}

/** Puts a formula written in LaTeX in the line, or on the slide when no text is written. */
async function pasteLatex(presentation: OpenPresentation, latex: string, inText: boolean): Promise<void> {
  const source = await presentation.readLatex(latex);
  if (source === null) return;
  if (inText) presentation.run({ type: "Insert", value: [{ kind: { type: "Math", value: { source } }, revision: null, comments: [] }] });
  else presentation.run({ type: "InsertElement", value: { what: { type: "Formula", value: { source } }, rect: null } });
}
