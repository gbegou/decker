/**
 * The export as PDF: what the box asks of an open document or presentation, and what its
 * choices become.
 *
 * What is chosen is kept in the document, all but the list of pages, the tags, the edition and the values, which
 * are for one file (docs/dev/architecture/pdf.md says why).
 */
import type { Diagnostic } from "../wire/Diagnostic";
import type { Edition } from "../wire/Edition";
import type { FileMetadata } from "../wire/FileMetadata";
import type { Metadata } from "../wire/Metadata";
import type { PdfChoices } from "../wire/PdfChoices";
import type { SlidesPages } from "../wire/SlidesPages";
import type { WrittenMetadata } from "../wire/WrittenMetadata";
import type { Name } from "../words/en";

/** Everything as the document says, on all its pages. */
export const AS_THE_DOCUMENT_SAYS: PdfChoices = { standard: null, tagged: true, pages: "", chapter: null, metadata: null, hide_authors: null, edition: null, values: null };

/** Metadata that follows the title block in everything. */
export const FOLLOWING: FileMetadata = { anonymous: false, title: null, authors: null, subject: "", keywords: null, date: "automatic" };

/** What a document says of its PDF, and keeps. */
export interface PdfKept {
  standard: string;
  /** The title block with the metadata; `null` for a Typst project, whose source has them. */
  meta: Metadata | null;
  /** What a page is, in a presentation; `null` for a document. */
  slides: SlidesPages | null;
  /** How many tracked changes wait for a decision: the PDF shows them marked, as the pages do. */
  changes?: number;
}

/** What is wrong with the PDF chosen, and the metadata it would have. */
export interface PdfChecked {
  problems: Diagnostic[];
  written: WrittenMetadata;
  /** The editions the file can be, the one used by itself first; empty when there is nothing to choose. */
  editions: Edition[];
  /** The files of values it can print, the document's own first. */
  value_files: string[];
  /** What the editions nobody named are called in the names of files, in the language of the document. */
  edition_names: Partial<Record<string, string>>;
}

/** What the box needs of what it exports. */
export interface PdfSubject {
  /** Whether it is a presentation, whose slides are chosen rather than its pages. */
  hasSlides: boolean;
  /** The file of the chapter that is open alone: the PDF is of that chapter, or of the whole. */
  chapter?: string | null;
  /** What the document says now. */
  kept(): Promise<PdfKept>;
  /** What the PDF would be; `null` for a Typst project, which is not looked at beforehand. */
  check(choices: PdfChoices): Promise<PdfChecked | null>;
  /**
   * Changes what the document said before to what it says from now on. The choices are in the file, so that they
   * travel with it, and a file that was saved stays so: see `OpenFile.quietly`.
   */
  keep(kept: PdfKept, before: PdfKept): Promise<void>;
  /** What to do to show the place of a problem, `null` when it has none. */
  reach(problem: Diagnostic): (() => void) | null;
}

/** A standard that can be chosen. */
export interface Standard {
  /** Its name in the file (`a-2b`), empty for a plain PDF. */
  value: string;
  /** Its words; `null` for one that is only its name. */
  words: Name | null;
  hint: Name;
}

/** The standards most people choose among. */
export const STANDARDS: readonly Standard[] = [
  { value: "", words: "pdf.plain", hint: "pdf.plainHint" },
  { value: "a-2b", words: "pdf.archive", hint: "pdf.archiveHint" },
  { value: "ua-1", words: "pdf.accessible", hint: "pdf.accessibleHint" },
];

/** The other levels of PDF/A, for an archive that asks for one. */
export const LEVELS: readonly string[] = ["a-1b", "a-1a", "a-2u", "a-2a", "a-3b", "a-3u", "a-3a", "a-4", "a-4f", "a-4e"];

/** A standard by its name in the file, whatever its case. */
export function standardOf(name: string): Standard {
  const value = name.trim().toLowerCase();
  const known = STANDARDS.find((one) => one.value === value);
  return known ?? { value, words: null, hint: needsTags(value) ? "pdf.otherTagsHint" : "pdf.otherHint" };
}

/** The name of a level as people write it: `PDF/A-1b`. */
export const levelName = (value: string): string => `PDF/${value.charAt(0).toUpperCase()}${value.slice(1)}`;

/** Whether a standard is about the tags: PDF/UA, and the levels of PDF/A that end in "a". */
export const needsTags = (standard: string): boolean => standard.startsWith("ua") || (standard.startsWith("a-") && standard.endsWith("a"));

/** Whether a list of pages can be read: pages and ranges (`1-3, 7, 9-`), or nothing for all. */
export function readsAsPages(list: string): boolean {
  const pieces = list.split(",").map((piece) => piece.trim());
  if (list.trim() === "") return true;
  return pieces.some((piece) => piece !== "") && pieces.every((piece) => piece === "" || /^(\d+|\d+\s*[-–]\s*\d*|[-–]\s*\d+)$/.test(piece));
}

/** A list written in a field, one item after each comma. */
export const listOf = (typed: string): string[] =>
  typed
    .split(",")
    .map((item) => item.trim())
    .filter((item) => item !== "");

/**
 * What a field asks once `typed` is in it: `null`, to follow the title block, when it is the
 * same words. So a title typed back to what it was follows the title block again.
 */
export function asked<T>(typed: T, followed: T): T | null {
  return JSON.stringify(typed) === JSON.stringify(followed) ? null : typed;
}

/** Whether two values say the same. */
export const same = (one: unknown, other: unknown): boolean => JSON.stringify(one) === JSON.stringify(other);
