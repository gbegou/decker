// How a desktop app sends the calls of its window: in order, but for those that stand aside.
//
// What the person types and does must reach the session in the order it was done, so calls wait
// for each other (`inOrder`). Whatever is slow would then keep the keys waiting: a key typed
// just after opening once waited half a second for the search of a Python. So a call that has
// no place in that order is not put in it.
//
// Two rules keep it so:
// - a call belongs in `ASIDE` when its answer does not depend on what was just typed, and the
//   document is the same after it. When in doubt, it stays in order.
// - nothing is asked at opening that only a panel or a menu shows: it is asked when that opens.

import { isReportCall, SLOW_CALL } from "../diagnosis/calls";
import type { Call } from "../wire/Call";
import type { ManagerCall } from "../wire/ManagerCall";
import type { Reply } from "../wire/Reply";
import { inOrder } from "./ordered";

/** The calls that wait for no other, and that no other waits for. */
const ASIDE: ReadonlySet<Call["type"]> = new Set<Call["type"]>([
  // They look at the person's macros and their Python, not at the text.
  "MacroList",
  "MacroInterpreter",
  "MacroPythons",
  "SetMacroInterpreter",
  // A file of some 25 MB is fetched.
  "GetPython",
  "StopPython",
  "RemovePython",
  "OpenMacroFolder",
  // Where dictionaries go; the page styles there are; an address given to the browser, an export to its program.
  "DictionaryFolder",
  "Bases",
  // Every font file of the computer is looked at.
  "ComputerFonts",
  "OpenAddress",
  "OpenExported",
  // Each layout is typeset, away from the thread of the presentation.
  "LayoutPictures",
  // Pictures of slides and pages: bringing a photo down to the size of a view takes a while, and
  // the next slide of a talk does not wait for it. The canvas asks again at each change, and
  // `OpenPresentation.present` first waits for what was done before it.
  "SlidesFitted",
  "SlidesPresent",
  "SlidesLayers",
  "PdfPage",
  // Another file is read, or fetched: long, and this document has no part in it.
  "SlidesOverview",
  // Versions are read and typeset: long. What was typed is sent before (`VersionCalls.compareSlides`,
  // `OpenDocument.compareWith`).
  "CompareSlides",
  "CompareVersion",
  "Import",
  "Join",
  "SharedName",
]);

/** The questions about a library that take long: doi.org answers when it likes, a photograph is drawn small. */
const SLOW_QUESTIONS: ReadonlySet<ManagerCall["type"]> = new Set<ManagerCall["type"]>(["LookUp", "Show", "Places", "UsedIn", "Formatted", "SmallPicture", "PicturesIn", "PictureThere"]);

/** Whether a call goes at once, whatever is still waiting for its answer. */
export function standsAside(call: Call): boolean {
  // What reports problems gets through even when a call before it does not answer.
  return isReportCall(call) || ASIDE.has(call.type) || (call.type === "Manager" && SLOW_QUESTIONS.has(call.value.type));
}

/** Makes the function that sends the calls of a window with `send`. */
export function inPlace(send: (call: Call) => Promise<Reply>): (call: Call) => Promise<Reply> {
  const ordered = inOrder(send, SLOW_CALL);
  return (call) => (standsAside(call) ? send(call) : ordered(call));
}
