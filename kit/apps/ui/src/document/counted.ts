// The same thing said many times, said once.

/** A line, and how many times it was said. */
export interface Counted {
  text: string;
  times: number;
}

/** The lines without those already said, in the order they first come, each with how often it comes. */
export function counted(lines: string[]): Counted[] {
  const times = new Map<string, number>();
  for (const line of lines) times.set(line, (times.get(line) ?? 0) + 1);
  return [...times].map(([text, count]) => ({ text, times: count }));
}
