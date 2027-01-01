// The groups of a long panel that fold: which are open, remembered from one run to the next, and
// which say something else than the template.

import type { Storage } from "../settings/settings";
import type { Words } from "../words/en";
import { CAPTION_GROUPS, captionsDiffer } from "./captionFields";
import { type Group, isOffered, valueAt } from "./fields";

/** The groups that are open until the person folds or unfolds one. */
const AT_FIRST: readonly (keyof Words)[] = ["layout.page", "layout.text"];

/** Where the open ones are remembered. */
const KEPT = "decker.layoutGroups";

/** The groups that are open, by the words of their titles. */
export function openGroups(storage: Storage): string[] {
  try {
    const kept: unknown = JSON.parse(storage.getItem(KEPT) ?? "null");
    if (Array.isArray(kept)) return kept.filter((title) => typeof title === "string");
  } catch {
    // Written by hand, or by another version: as at first.
  }
  return [...AT_FIRST];
}

/** Opens or folds a group, and remembers it. Gives the groups that are open then. */
export function setGroup(storage: Storage, title: string, open: boolean): string[] {
  const others = openGroups(storage).filter((known) => known !== title);
  const now = open ? [...others, title] : others;
  storage.setItem(KEPT, JSON.stringify(now));
  return now;
}

/** Whether a field that shows in a group says something else than in `usual`, an object with the same fields. */
export function differs(group: Group, object: unknown, usual: unknown): boolean {
  // The fields of captions are those of one kind: what another has is said too.
  if (CAPTION_GROUPS.includes(group.title)) return captionsDiffer(group.title, object as object, usual as object);
  const written = (of: unknown, path: string): string => JSON.stringify(valueAt(of, path) ?? null);
  return group.fields.some((field) => isOffered(field, object) && written(object, field.path) !== written(usual, field.path));
}
