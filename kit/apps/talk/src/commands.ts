// The commands of decker Talk while presenting.
//
// Each command is described once here; the buttons of the presenter's bar and the
// keys read the registry. Their names and help are in the words table
// (kit/apps/ui/src/words/talk.ts) under the same id. The keys of a speaker (arrows,
// Space, B, digits, and the letters of `talk/keys.ts`) have no modifier, so they are not
// shortcuts of the registry: the window reads them and runs the command they name
// (`commandOfKey`, `letterCommand`).

import { Registry, type CommandId } from "$ui/commands/registry";
import type { TalkKey } from "$ui/slides/present";
import type { Talk } from "$ui/slides/talk.svelte";
import { shownKey } from "$ui/talk/keys";

/** What the commands need from the window besides the talk. */
export interface Window {
  /** The size of the letters of the notes, in pixels. */
  notesSize: number;
  /** Whether every slide is shown in a grid. */
  overview: boolean;
  /** Whether the presenter's view is shown (with one screen, the window shows what the audience sees until asked). */
  presenterShown: boolean;
  /** Opens the audience's window. */
  openAudience: () => void;
  /** Puts the audience's window on the presenter's screen and the presenter's on the audience's. */
  swapScreens: () => void;
  /** Opens the list of the editions to present. */
  chooseEdition: () => void;
  /** Whether there is a presentation, whose edition can be chosen: a PDF has none. */
  hasEditions: () => boolean;
  /** Ends the talk: back to the start screen (or to decker Stage). */
  end: () => void;
  /** The F1 help: the keys of a speaker. */
  help: () => void;
}

/** The sizes the notes can be shown at, in pixels. */
const NOTE_SIZES = [14, 16, 18, 21, 24, 28, 34, 40];

/** The size of the notes after a step larger (+1) or smaller (-1). */
export function notesStep(size: number, direction: 1 | -1): number {
  const next = direction > 0 ? NOTE_SIZES.find((step) => step > size) : NOTE_SIZES.findLast((step) => step < size);
  return next ?? size;
}

/** The command a key of the speaker names; `null` for a key that is only typed (a digit) or means nothing. */
export function commandOfKey(key: TalkKey | null): CommandId | null {
  switch (key) {
    case "next":
      return "talkNext";
    case "previous":
      return "talkPrevious";
    case "first":
      return "talkFirst";
    case "last":
      return "talkLast";
    case "black":
      return "talkBlack";
    case "leave":
      return "talkEnd";
    default:
      return null;
  }
}

/** The commands of moving through the talk and of what the audience sees. */
function moving(registry: Registry, talk: Talk): void {
  const notFirst = () => talk.rank > 0;
  const notLast = () => talk.rank < talk.moments.length - 1;
  registry.add(
    { id: "talkPrevious", run: () => talk.go("previous"), enabled: notFirst },
    { id: "talkNext", run: () => talk.go("next"), enabled: notLast },
    { id: "talkFirst", run: () => talk.go("first"), enabled: notFirst },
    { id: "talkLast", run: () => talk.go("last"), enabled: notLast },
    { id: "talkReturn", run: () => talk.goBack(), enabled: () => talk.before !== null },
    { id: "talkBlack", run: () => talk.toggleCover("Black"), active: () => talk.cover === "Black" },
    { id: "talkWhite", run: () => talk.toggleCover("White"), active: () => talk.cover === "White" },
    { id: "talkFreeze", run: () => talk.toggleFreeze(), active: () => talk.frozen !== null },
  );
}

/** The commands of the pointer and the ink. */
function inking(registry: Registry, talk: Talk): void {
  registry.add(
    { id: "talkPointer", run: () => talk.togglePointer(), active: () => talk.tool === "laser" },
    { id: "toolLaser", run: () => talk.toggleTool("laser"), active: () => talk.tool === "laser" },
    { id: "toolPen", run: () => talk.toggleTool("pen"), active: () => talk.tool === "pen" },
    { id: "toolHighlighter", run: () => talk.toggleTool("highlighter"), active: () => talk.tool === "highlighter" },
    { id: "toolEraser", run: () => talk.toggleTool("eraser"), active: () => talk.tool === "eraser" },
    { id: "inkUndo", shortcut: "Mod+Z", run: () => talk.undoStroke(), enabled: () => talk.strokes.length > 0 },
    { id: "inkClear", run: () => talk.clearStrokes(), enabled: () => talk.strokes.length > 0 },
  );
}

/** The registry of decker Talk's commands, for a talk and its window. */
export function commandsOf(talk: Talk, window: Window): Registry {
  const registry = new Registry();
  moving(registry, talk);
  inking(registry, talk);
  registry.add(
    { id: "timerToggle", run: () => talk.toggleTimer(Date.now()), active: () => talk.timer.since !== null },
    { id: "timerReset", run: () => talk.resetTimer(Date.now()) },
    { id: "notesLarger", shortcut: "Mod+=", run: () => (window.notesSize = notesStep(window.notesSize, 1)) },
    { id: "notesSmaller", shortcut: "Mod+-", run: () => (window.notesSize = notesStep(window.notesSize, -1)) },
    { id: "talkOverview", run: () => (window.overview = !window.overview), active: () => window.overview },
    { id: "openAudience", run: window.openAudience },
    { id: "swapScreens", run: window.swapScreens },
    { id: "presenterView", run: () => (window.presenterShown = !window.presenterShown), active: () => window.presenterShown },
    { id: "talkEdition", run: window.chooseEdition, enabled: window.hasEditions },
    { id: "talkHelp", shortcut: "F1", run: window.help },
    { id: "talkEnd", run: window.end },
  );
  for (const command of registry.all()) command.key = shownKey(command.id);
  return registry;
}
