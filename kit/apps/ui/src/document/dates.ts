// Dates as a person reads them, in the way of their system, and the same everywhere.

import { dateLocale } from "../words/language.svelte";

/**
 * The day of a date as it is kept (`2026-12-07`, or `2026-12-07T14:30:00Z`): "Dec 7, 2026". What
 * is not a date is given as it is.
 */
export function dayText(kept: string): string {
  const [year, month, day] = kept.slice(0, 10).split("-").map(Number);
  // Made from its three numbers: read from its text, it would be a moment at Greenwich, the day before in America.
  const date = new Date(year ?? NaN, (month ?? NaN) - 1, day ?? NaN);
  return Number.isNaN(date.getTime()) ? kept : date.toLocaleDateString(dateLocale(), { dateStyle: "medium" });
}

/** Who said or changed something and on which day, as one line: "Ana, Dec 7, 2026". */
export function signedOn(by: { author: string; date: string }): string {
  return [by.author, dayText(by.date)].filter((part) => part !== "").join(", ");
}
