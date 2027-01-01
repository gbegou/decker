// Rehearsing a talk with decker Talk: the time spent on each slide is counted, kept, and shown
// at the next rehearsal or talk ("Rehearsed: 1:20" for the slide shown, and how far ahead or
// behind the talk is).
//
// A rehearsal is a plain value changed by functions that give a new one; times are passed in
// (milliseconds, as `Date.now()` gives them) so that the tests choose them. Slides are known
// by their numbers in the talk (from 1), which is what stays the same from one opening of a
// presentation, or a PDF, to the next.

/** A rehearsal going on. */
export interface Rehearsal {
  /** The time spent on each slide so far, by number less one, in milliseconds. */
  times: number[];
  /** The number of the slide shown; `null` before the first. */
  slide: number | null;
  /** When that slide was shown. */
  since: number;
}

/** A rehearsal starting at a time, on a slide. */
export function rehearsing(now: number, slide: number | null): Rehearsal {
  return { times: [], slide, since: now };
}

/** The time spent on the slide shown is counted, up to now. */
function counted(rehearsal: Rehearsal, now: number): number[] {
  const times = [...rehearsal.times];
  if (rehearsal.slide !== null) {
    while (times.length < rehearsal.slide) times.push(0);
    times[rehearsal.slide - 1] = (times[rehearsal.slide - 1] ?? 0) + Math.max(0, now - rehearsal.since);
  }
  return times;
}

/** Another slide is shown: the time on the one before is counted. The same slide changes nothing. */
export function movedTo(rehearsal: Rehearsal, now: number, slide: number | null): Rehearsal {
  if (slide === rehearsal.slide) return rehearsal;
  return { times: counted(rehearsal, now), slide, since: now };
}

/** The rehearsal is over: the time of each slide. */
export function finished(rehearsal: Rehearsal, now: number): number[] {
  return counted(rehearsal, now);
}

/** The time the rehearsal spent before a slide (number from 1) was shown. */
export function plannedBefore(times: readonly number[], slide: number): number {
  return times.slice(0, Math.max(0, slide - 1)).reduce((sum, time) => sum + time, 0);
}

/**
 * How far behind the rehearsal the talk is, on a slide (number from 1): positive when the slide is left later than it
 * was, negative when it came earlier, 0 in the time between. `elapsed` is the time of the talk now.
 */
export function lateBy(times: readonly number[], slide: number, elapsed: number): number {
  const came = plannedBefore(times, slide);
  const left = came + (times[slide - 1] ?? 0);
  if (elapsed < came) return elapsed - came;
  return Math.max(0, elapsed - left);
}

/** The storage key of the rehearsal of a talk (its file or folder). */
export function rehearsalKey(path: string): string {
  return `decker.rehearsal:${path}`;
}

/** The times kept for a talk; empty when it was never rehearsed, or the storage cannot be read. */
export function keptTimes(storage: Storage, path: string): number[] {
  try {
    const kept: unknown = JSON.parse(storage.getItem(rehearsalKey(path)) ?? "[]");
    return Array.isArray(kept) && kept.every((time) => typeof time === "number") ? kept : [];
  } catch {
    return [];
  }
}

/** Keeps the times of a rehearsal of a talk. */
export function keepTimes(storage: Storage, path: string, times: readonly number[]): void {
  try {
    storage.setItem(rehearsalKey(path), JSON.stringify(times));
  } catch {
    // The storage is full or refused: the rehearsal is shown, not kept.
  }
}
