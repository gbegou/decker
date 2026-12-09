// The commands of decker Talk while presenting.
//
// Each command is described once here; the buttons of the presenter's bar and the
// keys read the registry. Their names and help are in the words table
// (kit/apps/ui/src/words/en.ts) under the same id. The keys of a speaker (arrows,
// Space, B, digits) have no modifier, so they are not shortcuts of the registry: the
// window reads them with `Talk.read` and runs the command they name (`commandOfKey`).

import { Registry, type CommandId } from "$ui/commands/registry";
import type { TalkKey } from "$ui/slides/present";
import type { Talk } from "$ui/slides/talk.svelte";

/** What the commands need from the window besides the talk. */
export interface Window {
  /** The size of the letters of the notes, in pixels. */
  notesSize: number;
  /** Opens the audience's window. */
  openAudience: () => void;
  /** Ends the talk: back to the start screen. */
  end: () => void;
}

/** The sizes the notes can be shown at, in pixels. */
const NOTE_SIZES = [14, 16, 18, 21, 24, 28, 34];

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

/** The registry of decker Talk's commands, for a talk and its window. */
export function commandsOf(talk: Talk, window: Window): Registry {
  const registry = new Registry();
  const notFirst = () => talk.rank > 0;
  const notLast = () => talk.rank < talk.moments.length - 1;
  registry.add(
    { id: "talkPrevious", run: () => talk.go("previous"), enabled: notFirst },
    { id: "talkNext", run: () => talk.go("next"), enabled: notLast },
    { id: "talkFirst", run: () => talk.go("first"), enabled: notFirst },
    { id: "talkLast", run: () => talk.go("last"), enabled: notLast },
    { id: "talkBlack", run: () => talk.toggleBlack(), active: () => talk.black },
    { id: "talkPointer", run: () => talk.togglePointer(), active: () => talk.pointing },
    { id: "timerToggle", run: () => talk.toggleTimer(Date.now()), active: () => talk.timer.since !== null },
    { id: "timerReset", run: () => talk.resetTimer(Date.now()) },
    { id: "notesLarger", shortcut: "Mod+=", run: () => (window.notesSize = notesStep(window.notesSize, 1)) },
    { id: "notesSmaller", shortcut: "Mod+-", run: () => (window.notesSize = notesStep(window.notesSize, -1)) },
    { id: "openAudience", run: window.openAudience },
    { id: "talkEnd", run: window.end },
  );
  return registry;
}
