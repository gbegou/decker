// Whether the person wants misspelled words underlined, kept from one run to the next.
//
// It is a choice of the person, not of a document, so it is kept in the storage of the web
// view with the other settings. The storage may be missing or refuse (a private window):
// then the answer is the default, "on", and the choice is not kept.

/** The name the choice is kept under. */
const NAME = "decker.spelling";

/** The part of a storage used here. */
export interface Keeper {
  getItem(name: string): string | null;
  setItem(name: string, value: string): void;
}

/** The storage of the web view, `null` where there is none. */
function browserStorage(): Keeper | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

/** Whether spell checking is wanted: on unless the person turned it off. */
export function spellingWanted(storage: Keeper | null = browserStorage()): boolean {
  try {
    return storage?.getItem(NAME) !== "off";
  } catch {
    return true;
  }
}

/** Keeps the choice for the next run. A storage that refuses is ignored. */
export function keepSpelling(on: boolean, storage: Keeper | null = browserStorage()): void {
  try {
    storage?.setItem(NAME, on ? "on" : "off");
  } catch {
    // Nothing can be kept: the choice holds for this run only.
  }
}
