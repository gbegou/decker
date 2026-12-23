// The calls of a window, watched: counted and timed always, written to the log one by one in
// debug mode. A call the program could not answer at all is always reported; one it refused is
// in the log already, written by the program.

import type { Backend } from "../backend/backend";
import type { Call } from "../wire/Call";
import type { Push } from "../wire/Push";
import type { Reply } from "../wire/Reply";
import { messageOf, mode, note, report } from "./lines";
import { shapeOf } from "./shape";

/** Durations of one kind of thing: how many, together, and the longest, in milliseconds. */
class Durations {
  count = 0;
  total = 0;
  longest = 0;

  add(took: number): void {
    this.count += 1;
    this.total += took;
    this.longest = Math.max(this.longest, took);
  }

  toString(): string {
    const mean = this.count > 0 ? this.total / this.count : 0;
    return `${this.count}, mean ${mean.toFixed(1)} ms, longest ${this.longest.toFixed(1)} ms`;
  }
}

/** One of the last calls, for the panel of the debug mode. */
export interface Made {
  name: string;
  /** How long it took, in milliseconds; `null` while it is not answered. */
  took: number | null;
  /** Whether it was refused or could not be made. */
  failed: boolean;
}

/** What the calls of this window did since it opened. */
export const calls = {
  /** The answered ones. */
  answered: new Durations(),
  /** From an edit sent to the new page received: what the person feels when typing. */
  edits: new Durations(),
  refused: 0,
  /** Those the program could not answer at all. */
  lost: 0,
  /** What the program told on its own: new pages, where the caret is. */
  pushes: 0,
  /** The last ones, the oldest first. */
  last: [] as Made[],
};

/** How many of the last calls are kept. */
const KEPT = 8;

/** Whether a call is about the diagnosis itself: it waits for no other, and is not watched. */
export function isReportCall(call: Call): boolean {
  return call.type === "Diagnosis";
}

/** How long a call may take before it is reported (see `inOrder`): ten seconds. */
export const SLOW_CALL = {
  after: 10_000,
  tell: (call: Call) => report("calls", `${call.type} has not answered after 10 s: the calls after it wait for it`),
};

/** The calls that change the document, whose answer is a new page. */
const EDITS = new Set(["Input", "Run", "SlidesInput", "SlidesRun"]);

/** Makes a backend watch its calls and pushes. The same backend is given back. */
export function watchBackend<B extends Backend>(backend: B): B {
  const call = backend.call.bind(backend);
  let number = 0;
  /** When the edit whose page is awaited was sent. */
  let edited: number | null = null;

  /** Whether the next `Shown` comes with a page: one follows each page of a document. */
  let withPage = false;

  /** Notes how a call ended. */
  function ended(made: Made, rank: number, started: number, how: string): void {
    made.took = performance.now() - started;
    calls.answered.add(made.took);
    if (mode.debug) note("Debug", "calls", `#${rank} ${made.name}: ${how} in ${made.took.toFixed(1)} ms`);
  }

  backend.call = async (asked: Call): Promise<Reply> => {
    if (isReportCall(asked)) return call(asked);
    const rank = ++number;
    const started = performance.now();
    if (EDITS.has(asked.type)) edited ??= started;
    const made: Made = { name: asked.type, took: null, failed: false };
    calls.last.push(made);
    if (calls.last.length > KEPT) calls.last.shift();
    if (mode.debug) note("Debug", "calls", `#${rank} ${shapeOf(asked)}`);
    try {
      const reply = await call(asked);
      made.failed = reply.type === "Failed";
      if (made.failed) calls.refused += 1;
      ended(made, rank, started, mode.debug ? sized(reply) : reply.type);
      return reply;
    } catch (error) {
      made.failed = true;
      made.took = performance.now() - started;
      calls.lost += 1;
      report("calls", `${asked.type} was not answered: ${messageOf(error)}`);
      throw error;
    }
  };

  backend.listen((push) => {
    calls.pushes += 1;
    const paged = push.event.type === "Delta" || push.event.type === "Echo" || push.event.type === "SlideDelta";
    if (paged && edited !== null) {
      calls.edits.add(performance.now() - edited);
      edited = null;
    }
    // Of a presentation, what is selected comes inside its delta.
    if (paged) withPage = push.event.type !== "SlideDelta";
    else if (push.event.type === "Shown" || push.event.type === "SlideShown") {
      // A click or an arrow moves the selection and changes no page: nothing is awaited. Without
      // this the time ran on to the next letter, however late the person typed it.
      if (!withPage) edited = null;
      withPage = false;
    }
    if (mode.debug) note("Trace", "pushes", `s${push.session} ${sized(push.event)}`);
  });
  return backend;
}

/** A reply or an event by its shape, with its size when it is a large one. */
function sized(message: Reply | Push["event"]): string {
  const size = JSON.stringify(message)?.length ?? 0;
  return size > 2000 ? `${message.type} (${Math.round(size / 1000)} kB)` : shapeOf(message);
}
