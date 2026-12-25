// The fields that differ between two states of an object: what a panel sends, in place of the
// whole object. Two changes made one after the other, before the first is answered, then do not
// undo each other. The session lays them over the object (`decker-slides/src/edit/patch.rs`).

import type { FieldChange } from "../wire/FieldChange";
import type { Fielded } from "../wire/Fielded";
import type { SlideCommand } from "../wire/SlideCommand";

/** An object of fields, not a list nor `null`. */
type Fields = Record<string, unknown>;

/** Whether a value has fields of its own. */
const hasFields = (value: unknown): value is Fields => typeof value === "object" && value !== null && !Array.isArray(value);

/** The things of a list by their names; `null` for a list of things without one, or with one twice. */
function byName(list: unknown): Map<string, unknown> | null {
  if (!Array.isArray(list)) return null;
  const names = list.map((one) => (hasFields(one) ? one["name"] : undefined));
  if (!names.every((name) => typeof name === "string") || new Set(names).size < names.length) return null;
  return new Map(names.map((name, rank) => [name as string, list[rank]]));
}

/** Whether two values say the same. */
const same = (one: unknown, other: unknown) => JSON.stringify(one) === JSON.stringify(other);

/** The fields that differ, each with its new value. A change of kind (`type`) sends the whole. */
export function changesBetween(before: unknown, after: unknown, path: string[] = []): FieldChange[] {
  if (same(before, after)) return [];
  if (hasFields(before) && hasFields(after) && before["type"] === after["type"]) {
    return Object.keys(after).flatMap((name) => changesBetween(before[name], after[name], [...path, name]));
  }
  const [old, now] = [byName(before), byName(after)];
  // A placeholder is found by its name: another may have been added or taken out meanwhile.
  if (path.at(-1) === "placeholders" && old && now) {
    const gone = [...old.keys()].filter((name) => !now.has(name)).map((name) => ({ path: [...path, name], value: null }));
    const others = [...now].flatMap(([name, value]) => changesBetween(old.get(name), value, [...path, name]));
    return [...gone, ...others];
  }
  return [{ path, value: after }];
}

/** The command that makes the changes between two states; `null` when they are the same. */
export function changeFields(of: Fielded, before: unknown, after: unknown): SlideCommand | null {
  const changes = changesBetween(before, after);
  return changes.length > 0 ? { type: "ChangeFields", value: { of, changes } } : null;
}
