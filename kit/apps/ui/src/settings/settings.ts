// What the app remembers from one run to the next: the name of the person, and the
// documents they opened lately.
//
// It is kept in the storage of the web view (`localStorage`), which every app of
// decker has for itself. The functions take the storage as an argument so that tests
// can give them one of their own.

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
