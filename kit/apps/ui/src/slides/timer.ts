// The presenter's timer: how long the talk has gone on, started, paused and reset by
// the speaker, and the clock on the wall.
//
// A timer is a plain value, changed by functions that give a new one: the window keeps
// it in a `$state` and asks the time each second. Times are in milliseconds, as
// `Date.now()` gives them, passed in so that the tests choose them.

/** A timer: the time counted before the last start, and when it was started, if it runs. */
export interface Timer {
  /** The time counted while it ran before, in milliseconds. */
  kept: number;
  /** When it was last started, if it runs now; `null` while it is stopped. */
  since: number | null;
}

/** A timer at zero, stopped. */
export const RESET: Timer = { kept: 0, since: null };

/** Whether a timer runs. */
export function running(timer: Timer): boolean {
  return timer.since !== null;
}

/** The timer started at a time; a timer that runs already is left as it is. */
export function started(timer: Timer, now: number): Timer {
  return timer.since === null ? { kept: timer.kept, since: now } : timer;
}

/** The timer paused at a time: what it counted is kept. */
export function paused(timer: Timer, now: number): Timer {
  return timer.since === null ? timer : { kept: elapsed(timer, now), since: null };
}

/** How long a timer has counted at a time, in milliseconds. */
export function elapsed(timer: Timer, now: number): number {
  return timer.kept + (timer.since === null ? 0 : Math.max(0, now - timer.since));
}

/** A length of time as a speaker reads it: "4:05", or "1:02:09" past an hour. */
export function lengthText(milliseconds: number): string {
  const seconds = Math.floor(milliseconds / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const rest = String(seconds % 60).padStart(2, "0");
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}:${rest}` : `${minutes}:${rest}`;
}

/** The time of day, as hours and minutes: "14:05". */
export function clockText(date: Date): string {
  return `${String(date.getHours()).padStart(2, "0")}:${String(date.getMinutes()).padStart(2, "0")}`;
}
