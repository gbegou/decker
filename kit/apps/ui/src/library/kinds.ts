// What the windows of decker Library differ in from one kind of library to another: each has one entry here, and
// what they share (the start screen, the frame, the dialogs) reads it. A new kind is an entry here, a window for its
// content in `App.svelte`, and its words.

import type { IconName } from "../icons/icons";
import type { LibraryKind } from "../wire/LibraryKind";
import type { ManagerOptions } from "../wire/ManagerOptions";

/** What the shared parts need to know of a kind of library. */
export interface KindOfLibrary {
  /** Its picture on the start screen. */
  icon: IconName;
  /** The name proposed for a new file. */
  newFile: string;
  /** The ending of its file. */
  ending: string;
  /** The person's own library of this kind, among their choices. */
  own: (options: ManagerOptions) => string | null;
}

/** The name of the file of every library of pictures (`PICTURES_FILE` on the Rust side): it tells one from notations. */
const PICTURES_FILE = "pictures.toml";

export const KINDS: Record<LibraryKind, KindOfLibrary> = {
  Bibliography: { icon: "library", newFile: "library.bib", ending: "bib", own: (options) => options.bibliography },
  Notations: { icon: "formula", newFile: "notations.toml", ending: "toml", own: (options) => options.notations },
  // A library of pictures is a folder: the person names the folder, and the file in it has always the same name.
  Pictures: { icon: "picture", newFile: "Pictures", ending: "toml", own: (options) => options.pictures },
};

/** The kinds, in the order the windows offer them. */
export const ALL_KINDS = Object.keys(KINDS) as LibraryKind[];

/** The last name of a path, on any system. */
const lastOf = (path: string): string => path.split(/[\\/]/).pop() ?? path;

/** What a library file holds, by its name. */
export function kindOf(path: string): LibraryKind {
  const name = lastOf(path).toLowerCase();
  if (name === PICTURES_FILE) return "Pictures";
  return name.endsWith(".toml") ? "Notations" : "Bibliography";
}

/** The file to make for a new library, from the path the person chose: its ending, or for pictures the file in the folder. */
export function newPath(kind: LibraryKind, path: string): string {
  if (kind === "Pictures") return kindOf(path) === "Pictures" ? path : `${path.replace(/\.toml$/i, "")}${path.includes("\\") ? "\\" : "/"}${PICTURES_FILE}`;
  const { ending } = KINDS[kind];
  return path.toLowerCase().endsWith(`.${ending}`) ? path : `${path}.${ending}`;
}

/** The name of a library to show: that of its file, or of its folder for pictures. */
export function nameOf(kind: LibraryKind, path: string): string {
  const folder = path.replace(/[\\/][^\\/]*$/, "");
  return lastOf(kind === "Pictures" && folder !== "" ? folder : path);
}
