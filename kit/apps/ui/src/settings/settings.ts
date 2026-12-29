// What the app remembers from one run to the next: the name of the person, and the
// documents they opened lately.
//
// It is kept in the storage of the web view (`localStorage`), which every app of
// decker has for itself. The name is in the person's settings file too, which the four apps share:
// a name given in decker Write is known in decker Stage (`knownAuthor`). The functions take the storage as an argument so that tests
// can give them one of their own.

import type { Backend } from "../backend/backend";
import { libraryOptions } from "../library/open.svelte";

/** The part of `localStorage` used here: texts kept under names. */
export interface Storage {
  getItem(name: string): string | null;
  setItem(name: string, value: string): void;
}

/** How many documents are remembered. */
const REMEMBERED = 8;

/** The name that signs tracked changes and comments; empty when not set. */
export function author(storage: Storage): string {
  return storage.getItem("decker.author") ?? "";
}

export function setAuthor(storage: Storage, name: string): void {
  storage.setItem("decker.author", name.trim());
}

/**
 * The name that signs, as the person gave it last in any of the apps. A name that only this app knows is given to the
 * others. When the settings cannot be read, it is the one this app knows.
 */
export async function knownAuthor(backend: Backend, storage: Storage): Promise<string> {
  const own = author(storage);
  try {
    const shared = (await libraryOptions(backend)).signer;
    // A name given while the answer was on its way is the newest one, and is shared already.
    if (author(storage) !== own) return author(storage);
    if (shared === null && own !== "") await shareAuthor(backend, own);
    if (shared === null) return own;
    setAuthor(storage, shared);
    return shared;
  } catch {
    return own;
  }
}

/** Keeps the name for every app. This one keeps it in any case: settings that cannot be written stop nothing. */
export async function shareAuthor(backend: Backend, name: string): Promise<void> {
  await libraryOptions(backend, { type: "SetSigner", value: { name } }).catch(() => undefined);
}

/** The paths of the documents opened lately, the last one first. */
export function recent(storage: Storage): string[] {
  try {
    const kept: unknown = JSON.parse(storage.getItem("decker.recent") ?? "[]");
    return Array.isArray(kept) ? kept.filter((path) => typeof path === "string") : [];
  } catch {
    // What is kept is not a list (it was written by hand, or by another version):
    // nothing is remembered.
    return [];
  }
}

/** Puts a document first among those opened lately. */
export function remember(storage: Storage, path: string): void {
  const others = recent(storage).filter((known) => known !== path);
  storage.setItem("decker.recent", JSON.stringify([path, ...others].slice(0, REMEMBERED)));
}

/**
 * Takes a document out of those opened lately: it could not be opened any more. One that another window has is still
 * there, and stays; `why` is what was said of it.
 */
export function forget(storage: Storage, path: string, why = ""): void {
  if (why.includes("is already open in another decker window")) return;
  storage.setItem("decker.recent", JSON.stringify(recent(storage).filter((known) => known !== path)));
}

/** The name to show for a document: that of its folder. */
export function nameOf(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  const last = parts.pop() ?? "";
  // A path may name the file inside the folder (`document.md`, `presentation.toml`);
  // the folder is the document or the presentation.
  if (last.endsWith(".md") || last.endsWith(".toml")) {
    const folder = parts.pop() ?? last;
    // A chapter open alone (`thesis/chapters/tank.md`) is not its document.
    return folder === "chapters" && last !== "document.md" ? last : folder;
  }
  // A document or a presentation kept as one file is named without its ending.
  return last.replace(/\.(dkw|dks)$/i, "");
}
