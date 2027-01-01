// The kinds of files decker keeps a document or a presentation in, and the names the
// boxes that ask for a path give them.
//
// A document is one `.dkw` file (decker Write), a presentation one `.dks` file (decker
// Stage). Both can also be a folder, which a person who wants git or to read the text by
// hand asks for apart ("Open folder…", "Save as folder…"). The native boxes of the
// system cannot offer both a file and a folder in one box on every platform, so the
// boxes ask for a file, and the folder has its own.

import type { LibraryKind } from "../wire/LibraryKind";
import type { Name } from "../words/en";
import { say } from "../words/words";

/** A filter of a box that asks for a file, as the system's boxes take it. */
export interface FileFilter {
  name: string;
  extensions: string[];
}

/** The filter of a kind of file: "PDF (*.pdf)", its words and its endings. */
export function fileFilter(words: Name, ...extensions: string[]): FileFilter {
  return { name: `${say(words)} (${extensions.map((one) => `*.${one}`).join(", ")})`, extensions };
}

/** The filter of the file that stands for a folder: "Document folder (document.md)". */
export function folderFilter(words: Name, file: string): FileFilter {
  return { name: `${say(words)} (${file})`, extensions: [file.slice(file.lastIndexOf(".") + 1)] };
}

/** A name as a file can have it on every system: without the characters Windows refuses. */
export const fileNameOf = (name: string): string => name.replace(/[\\/:*?"<>|]+/g, "-").trim();

/** The name of a file without its folder: "tides.docx" for "/home/ana/tides.docx". */
export const fileAt = (path: string): string => path.split(/[\\/]/).pop() ?? "";

/** The folder of a file, on any system: "/home/ana" for "/home/ana/tides.docx". */
export const folderOf = (path: string): string => path.replace(/[\\/][^\\/]*[\\/]?$/, "") || path.slice(0, 1);

/** The same without its ending, proposed for what is made from it: "tides" for "/home/ana/tides.docx". */
export const importedName = (path: string): string => fileAt(path).replace(/\.[^.]+$/, "");

/** Asks for a path in a browser, which cannot show the boxes of the system: while developing, typing it is enough. */
export function askPath(kind: string, proposed?: string): string | null {
  return window.prompt(say("file.path", { kind }), proposed);
}

/** A kind of file a document or a presentation is kept in. */
export interface FileKind {
  /** The ending, without the dot. */
  extension: string;
  /** What the box calls them: the name of "decker document" in the words table. */
  words: Name;
  /** The name a new one is proposed under, with its ending. */
  readonly proposed: string;
}

/** A document of decker Write. */
export const DOCUMENT_FILE: FileKind = { extension: "dkw", words: "file.document", get proposed() { return `${say("file.untitled")}.dkw`; } };

/** A presentation of decker Stage. */
export const PRESENTATION_FILE: FileKind = { extension: "dks", words: "file.presentation", get proposed() { return `${say("file.untitled")}.dks`; } };

/**
 * The path with the ending a file of that kind has: added when the person typed none
 * (or another one), left alone when it is there already, whatever the letters' case.
 * Boxes of some systems add it, others do not: this makes it the same everywhere.
 */
export function withExtension(path: string, extension: string): string {
  const wanted = `.${extension}`;
  return path.toLowerCase().endsWith(wanted.toLowerCase()) ? path : `${path}${wanted}`;
}

/**
 * The ending of a proposed file name when it is one of `known`, else `undefined`: a name
 * such as "Thèse v1.2-latex" has no ending, though a dot is in it.
 */
export function endingOf(name: string, known: readonly string[]): string | undefined {
  const last = name.split(/[\\/]/).pop() ?? "";
  const ending = last.includes(".") ? last.slice(last.lastIndexOf(".") + 1).toLowerCase() : "";
  return known.includes(ending) ? ending : undefined;
}

/** The filter of a box that asks for a library of a kind. */
export function libraryFilter(kind: LibraryKind): FileFilter {
  const filters = {
    Bibliography: fileFilter("file.bibtex", "bib"),
    Notations: fileFilter("file.notations", "toml"),
    Pictures: fileFilter("file.pictureLibrary", "toml"),
  } satisfies Record<LibraryKind, FileFilter>;
  return filters[kind];
}

/** The files decker writes as exports, by their endings, each asked for with its own box. */
const EXPORTS = {
  pdf: "file.pdf",
  docx: "file.word",
  pptx: "file.powerPoint",
  png: "file.png",
  svg: "file.svg",
  zip: "file.zip",
  dkl: "file.layouts",
  bib: "file.bibtex",
  tex: "file.latex",
  typ: "file.typst",
  toml: "file.notations",
} as const satisfies Record<string, Name>;

/** The endings of those files. */
export const EXPORT_ENDINGS = Object.keys(EXPORTS) as (keyof typeof EXPORTS)[];

/** What a box for exports offers: the filter and the ending to add, from the proposed name. */
export function exportFilter(proposed: string): { filters: FileFilter[]; extension?: string } {
  const extension = endingOf(proposed, EXPORT_ENDINGS);
  if (!extension) return { filters: [] };
  return { filters: [fileFilter(EXPORTS[extension as keyof typeof EXPORTS], extension)], extension };
}

/** The title of a box for exports, from the proposed name: "Export as Word", "Export to folder". */
export function exportTitle(proposed: string): string {
  const extension = endingOf(proposed, EXPORT_ENDINGS) as keyof typeof EXPORTS | undefined;
  if (!extension) return say("file.exportFolder");
  const format = extension === "png" || extension === "svg" ? extension.toUpperCase() : say(EXPORTS[extension]);
  return say("file.exportAs", { format });
}
