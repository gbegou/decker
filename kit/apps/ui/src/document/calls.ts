// What a window asks about an open document, and what it has done to its files, its works, its
// notations and its versions: one call to the session each, with its answer.
//
// `OpenDocument` (`open.svelte.ts`) adds what the window keeps of the document.

import { CallFailed } from "../backend/backend";
import type { LatexFormula } from "../wire/LatexFormula";
import type { Layout } from "../wire/Layout";
import type { Metadata } from "../wire/Metadata";
import type { Query } from "../wire/Query";
import type { BibChange } from "../wire/BibChange";
import type { LibraryChange } from "../wire/LibraryChange";
import type { LibraryChanged } from "../wire/LibraryChanged";
import type { LibraryView } from "../wire/LibraryView";
import type { MasterKind } from "../wire/MasterKind";
import type { NotationLibraryChange } from "../wire/NotationLibraryChange";
import type { NotationLibraryView } from "../wire/NotationLibraryView";
import type { Review } from "../wire/Review";
import type { MacroReview } from "../wire/MacroReview";
import type { NotationChange } from "../wire/NotationChange";
import type { Notations } from "../wire/Notations";
import type { NotationsChanged } from "../wire/NotationsChanged";
import type { WorkChanged } from "../wire/WorkChanged";
import type { Works } from "../wire/Works";
import type { Access } from "../wire/Access";
import type { ExportFormat } from "../wire/ExportFormat";
import type { Received } from "../wire/Received";
import type { VersionId } from "../wire/VersionId";
import type { VersionList } from "../wire/VersionList";
import type { Spelled } from "../wire/Spelled";
import type { Span } from "../wire/Span";
import type { Block } from "../wire/Block";
import type { BlockId } from "../wire/BlockId";
import type { Diagnostic } from "../wire/Diagnostic";
import type { Offer } from "../wire/Offer";
import type { OutlineEntry } from "../wire/OutlineEntry";
import { readLatex } from "./latex";
import type { Backend } from "../backend/backend";
import type { SessionId } from "../wire/SessionId";

/** The calls about one open document. */
export abstract class DocumentCalls {
  /** The name of the person: it signs tracked changes, comments and versions. */
  author = "";

  constructor(
    protected readonly backend: Backend,
    /** The number of the session. */
    readonly session: SessionId,
  ) {}

  /** Has what was typed and not sent yet sent now. */
  abstract flush(): void;

  /** The headings of the document, in order. */
  async outline(): Promise<OutlineEntry[]> {
    const reply = await this.backend.call({ type: "Outline", value: { session: this.session } });
    return reply.type === "Outline" ? reply.value : [];
  }

  /**
   * What can complete a name being typed after `@` (labels, works, acronyms), or in
   * a formula (notations).
   */
  async complete(typed: string, formula = false): Promise<Offer[]> {
    const reply = await this.backend.call({ type: "Complete", value: { session: this.session, typed, formula } });
    return reply.type === "Offers" ? reply.value : [];
  }

  /** Reads a formula written in LaTeX as Typst math. */
  readLatex(latex: string): Promise<LatexFormula | null> {
    return readLatex(this.backend, latex);
  }

  /** A block as it is now; `null` when the document has no such block any more. */
  async block(id: BlockId): Promise<Block | null> {
    const reply = await this.backend.call({ type: "Block", value: { session: this.session, block: id } });
    return reply.type === "Block" ? reply.value : null;
  }

  /** Every place where some words are, in the order of the document. */
  async find(query: Query): Promise<Span[]> {
    const reply = await this.backend.call({ type: "Find", value: { session: this.session, query } });
    return reply.type === "Found" ? reply.value : [];
  }

  /** The title block and the layout of the document. */
  async whole(): Promise<{ meta: Metadata; layout: Layout } | null> {
    const reply = await this.backend.call({ type: "Whole", value: { session: this.session } });
    return reply.type === "Whole" ? reply.value : null;
  }

  /** The layouts a document can start from, the usual one first. */
  async bases(): Promise<Layout[]> {
    const reply = await this.backend.call({ type: "Bases" });
    return reply.type === "Bases" ? reply.value : [];
  }

  /** The tracked changes and the comments of the document. */
  async review(): Promise<Review | null> {
    const reply = await this.backend.call({ type: "Review", value: { session: this.session } });
    return reply.type === "Review" ? reply.value : null;
  }

  /** The works of the bibliography, with where each is cited. */
  async works(): Promise<Works | null> {
    const reply = await this.backend.call({ type: "Works", value: { session: this.session } });
    return reply.type === "Works" ? reply.value : null;
  }

  /**
   * Adds, changes, deletes, duplicates, renames or imports works (one step of undo). `file`
   * is the bibliography file; leave it out for the file the work is in, or the first.
   * Throws `CallFailed` with the reason when it cannot be done.
   */
  async changeWorks(change: BibChange, file: string | null = null): Promise<WorkChanged> {
    this.flush();
    const reply = await this.backend.call({
      type: "ChangeWorks",
      value: { session: this.session, file, change },
    });
    if (reply.type === "WorksChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The person's master library, as summaries; `reload` reads its file again. */
  async library(reload = false): Promise<LibraryView | null> {
    const reply = await this.backend.call({ type: "Library", value: { session: this.session, reload } });
    return reply.type === "Library" ? reply.value : null;
  }

  /**
   * Changes the library file or the setting that names it (not a step of undo). Throws
   * `CallFailed` with the reason when it cannot be done.
   */
  async changeLibrary(change: LibraryChange): Promise<LibraryChanged> {
    this.flush();
    const reply = await this.backend.call({ type: "ChangeLibrary", value: { session: this.session, change } });
    if (reply.type === "LibraryChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** Asks the person for a master file; `null` when they change their mind or this backend cannot ask. */
  async chooseLibrary(kind: MasterKind): Promise<string | null> {
    return (await this.backend.chooseLibrary?.(kind)) ?? null;
  }

  /**
   * Sets a master file (the `.bib` library or the notations file), or clears the setting
   * with `null`; the session reads it. Throws `CallFailed` with the reason.
   */
  async setLibrary(kind: MasterKind, path: string | null): Promise<void> {
    const reply = await this.backend.call({ type: "ChooseLibrary", value: { session: this.session, kind, path } });
    if (reply.type !== "LibraryChanged") throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The person's master notations file, as summaries; `reload` reads its file again. */
  async notationLibrary(reload = false): Promise<NotationLibraryView | null> {
    const reply = await this.backend.call({ type: "NotationLibrary", value: { session: this.session, reload } });
    return reply.type === "NotationLibrary" ? reply.value : null;
  }

  /**
   * Sends entries of the document to the master notations file (not a step of undo). Throws
   * `CallFailed` with the reason when it cannot be done.
   */
  async changeNotationLibrary(change: NotationLibraryChange): Promise<LibraryChanged> {
    this.flush();
    const reply = await this.backend.call({ type: "ChangeNotationLibrary", value: { session: this.session, change } });
    if (reply.type === "LibraryChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The notations and acronyms, with where each is used; `null` when they cannot be read. */
  async notations(): Promise<Notations | null> {
    const reply = await this.backend.call({ type: "Notations", value: { session: this.session } });
    return reply.type === "Notations" ? reply.value : null;
  }

  /**
   * Adds, changes, renames, deletes, duplicates, moves or imports notations (one step of
   * undo). A new name changes the formulas and the text that use the old one. Throws
   * `CallFailed` with the reason when it cannot be done.
   */
  async changeNotations(change: NotationChange): Promise<NotationsChanged> {
    this.flush();
    const reply = await this.backend.call({ type: "ChangeNotations", value: { session: this.session, change } });
    if (reply.type === "NotationsChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** Draws symbols as they print, each an SVG; `null` for one that cannot be drawn. */
  async drawSymbols(symbols: Spelled[]): Promise<(string | null)[]> {
    const reply = await this.backend.call({ type: "DrawSymbols", value: { symbols } });
    return reply.type === "Drawn" ? reply.value : symbols.map(() => null);
  }

  /** Reads the macros and acronyms of a LaTeX preamble: what accepting each would do. */
  async readPreamble(text: string): Promise<MacroReview[]> {
    const reply = await this.backend.call({ type: "ReadPreamble", value: { session: this.session, text } });
    if (reply.type === "PreambleRead") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The versions of the document; `null` when they cannot be read. */
  async versions(): Promise<VersionList | null> {
    const reply = await this.backend.call({ type: "Versions", value: { session: this.session } });
    return reply.type === "Versions" ? reply.value : null;
  }

  /**
   * Saves the document, then keeps it as it is as a version, with a note. Gives the
   * list with the new version first. Throws `CallFailed` with the reason when no
   * version was made (nothing changed since the last one).
   */
  async saveVersion(note: string): Promise<VersionList> {
    this.flush();
    const signer = { name: this.author, email: "" };
    const reply = await this.backend.call({ type: "SaveVersion", value: { session: this.session, note, signer } });
    if (reply.type === "Versions") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no versions");
  }

  /**
   * Brings a version back as the document. The document as it is now is kept as a
   * version first, so nothing is lost. Gives the new list.
   */
  async restoreVersion(version: VersionId): Promise<VersionList> {
    this.flush();
    const signer = { name: this.author, email: "" };
    const value = { session: this.session, version, signer };
    const reply = await this.backend.call({ type: "RestoreVersion", value });
    if (reply.type === "Versions") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no versions");
  }

  /** Says where the document is shared: an address on a git host, or a folder. */
  async shareWith(place: string): Promise<VersionList> {
    const reply = await this.backend.call({ type: "ShareWith", value: { session: this.session, place } });
    if (reply.type === "Versions") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no versions");
  }

  /**
   * Sends the versions of the document to the place it is shared with; what is not
   * in a version yet is saved as one first. Gives "NeedsKey" when the shared place
   * asks who is there.
   */
  async sendVersions(key: Access): Promise<VersionList | "NeedsKey"> {
    this.flush();
    const signer = { name: this.author, email: "" };
    const reply = await this.backend.call({ type: "Send", value: { session: this.session, key, signer } });
    if (reply.type === "Versions") return reply.value;
    if (reply.type === "NeedsKey") return "NeedsKey";
    throw new CallFailed(reply.type === "Failed" ? reply.value : "not sent");
  }

  /**
   * Receives what the co-authors sent: their changes show as tracked changes under
   * their name. Gives "NeedsKey" when the shared place asks who is there.
   */
  async receiveChanges(key: Access): Promise<Received | "NeedsKey"> {
    this.flush();
    const signer = { name: this.author, email: "" };
    const reply = await this.backend.call({ type: "Receive", value: { session: this.session, key, signer } });
    if (reply.type === "Received") return reply.value;
    if (reply.type === "NeedsKey") return "NeedsKey";
    throw new CallFailed(reply.type === "Failed" ? reply.value : "not received");
  }

  /**
   * Merges a Word file a co-author sent back: what they changed shows as tracked
   * changes under their name. Gives their name, how many places both changed, and what
   * was not understood in the file.
   */
  async mergeWord(path: string): Promise<{ from: string; conflicts: number; remarks: Diagnostic[] }> {
    this.flush();
    const reply = await this.backend.call({ type: "MergeWord", value: { session: this.session, path } });
    if (reply.type === "Merged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "not merged");
  }

  /**
   * Makes a picture part of the document (it is copied into the document's folder
   * unless it is there already) and gives the path a figure names it by.
   */
  async addPicture(path: string): Promise<string> {
    const reply = await this.backend.call({ type: "AddPicture", value: { session: this.session, path } });
    if (reply.type === "Path") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no path");
  }

  /**
   * Makes a new, empty drawing in the document's folder and gives the path a figure
   * names it by (`figures/drawing-1.drawing`).
   */
  async addDrawing(): Promise<string> {
    const reply = await this.backend.call({ type: "AddDrawing", value: { session: this.session } });
    if (reply.type === "Path") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no path");
  }

  /** The document as source: its Markdown, as it would be saved now. */
  async source(): Promise<string> {
    const reply = await this.backend.call({ type: "Source", value: { session: this.session } });
    return reply.type === "Source" ? reply.value : "";
  }

  /** Writes the pages as a PDF file. Resolves when the file is written. */
  async exportPdf(path: string): Promise<void> {
    this.flush();
    const reply = await this.backend.call({ type: "ExportPdf", value: { session: this.session, path } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }

  /**
   * Writes the document in another format: at a folder for a format made of several
   * files (a Typst project), at a file otherwise. Gives what could not be written as
   * the document has it (nothing, most often). Throws `CallFailed` with the reason.
   */
  async exportAs(format: ExportFormat, path: string): Promise<Diagnostic[]> {
    this.flush();
    const reply = await this.backend.call({ type: "Export", value: { session: this.session, format, path } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "Exported" ? reply.value : [];
  }
}
