// The letters a speaker presses in decker Talk, besides those of moving on (`talkKey` in
// slides/present.ts reads the arrows, Space, digits and Enter, B and the full stop).
//
// They have no modifier, so they are not shortcuts of the command registry: the window reads
// them and runs the command each names. Presenters know them from other programs (PowerPoint,
// pdfpc, the old decker): W white, P pen, E eraser, and the like. The F1 help lists them.

/** The commands a letter runs; the window's registry has a command of each name. */
export type LetterCommand =
  | "talkWhite"
  | "talkFreeze"
  | "talkReturn"
  | "talkOverview"
  | "toolPen"
  | "toolHighlighter"
  | "toolEraser"
  | "inkClear"
  | "swapScreens"
  | "presenterView"
  | "timerToggle";

/** The letter keys and what they run. A capital letter (Caps Lock, Shift) runs the same. */
const LETTERS: Record<string, LetterCommand> = {
  w: "talkWhite",
  ",": "talkWhite",
  f: "talkFreeze",
  r: "talkReturn",
  o: "talkOverview",
  Tab: "talkOverview",
  p: "toolPen",
  d: "toolPen",
  h: "toolHighlighter",
  e: "toolEraser",
  c: "inkClear",
  s: "swapScreens",
  v: "presenterView",
  t: "timerToggle",
};

/** The command a key runs while presenting; `null` for a key that is not one of these letters. */
export function letterCommand(key: string): LetterCommand | null {
  return LETTERS[key.length === 1 ? key.toLowerCase() : key] ?? null;
}

/** The keys of a speaker, for the help (F1): the key as written, and the words of what it does. */
export const SPEAKER_KEYS: readonly { keys: string; does: string }[] = [
  { keys: "→ ↓ Space Page Down Enter", does: "talkNext" },
  { keys: "← ↑ Page Up Backspace", does: "talkPrevious" },
  { keys: "Home / End", does: "talk.help.ends" },
  { keys: "12 Enter", does: "talk.help.jump" },
  { keys: "R", does: "talkReturn" },
  { keys: "Tab, O", does: "talkOverview" },
  { keys: "B, .", does: "talkBlack" },
  { keys: "W, ,", does: "talkWhite" },
  { keys: "F", does: "talkFreeze" },
  { keys: "L", does: "toolLaser" },
  { keys: "P, D", does: "toolPen" },
  { keys: "H", does: "toolHighlighter" },
  { keys: "E", does: "toolEraser" },
  { keys: "C", does: "inkClear" },
  { keys: "T", does: "timerToggle" },
  { keys: "S", does: "swapScreens" },
  { keys: "V", does: "presenterView" },
  { keys: "Escape", does: "talk.help.escape" },
];

/** The key shown in the tooltip of a command of the talk, when one runs it. */
const SHOWN: Partial<Record<string, string>> = {
  talkNext: "→",
  talkPrevious: "←",
  talkFirst: "Home",
  talkLast: "End",
  talkPointer: "L",
  talkEnd: "Escape",
};

/** The key a tooltip names for a command: the one most speakers know, or those of the help. */
export function shownKey(command: string): string | undefined {
  return SHOWN[command] ?? SPEAKER_KEYS.find(({ does }) => does === command)?.keys;
}
