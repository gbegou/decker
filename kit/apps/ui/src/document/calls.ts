// What a window asks about an open document, and what it has done to its files, its entries, its
// notations and its versions: one call to the session each, with its answer.
//
// What it has in common with a presentation is in `OpenFile` (`session/openFile.svelte.ts`), which
// this extends. `OpenDocument` (`open.svelte.ts`) adds what the window keeps of the document.

import { CallFailed } from "../backend/backend";
import type { LabelHints } from "../wire/LabelHints";
import type { LatexFormula } from "../wire/LatexFormula";
import type { Layout } from "../wire/Layout";
import type { Metadata } from "../wire/Metadata";
import type { Query } from "../wire/Query";
import type { BibChange } from "../wire/BibChange";
import type { LibraryChange } from "../wire/LibraryChange";
import type { LibraryChanged } from "../wire/LibraryChanged";
import type { LibraryView } from "../wire/LibraryView";
import type { LibraryKind } from "../wire/LibraryKind";
import type { NotationLibraryChange } from "../wire/NotationLibraryChange";
import type { NotationLibraryView } from "../wire/NotationLibraryView";
import type { FoundAgain } from "../wire/FoundAgain";
import type { FoundChange } from "../wire/FoundChange";
import type { Review } from "../wire/Review";
import type { MacroReview } from "../wire/MacroReview";
import type { NotationChange } from "../wire/NotationChange";
import type { Notations } from "../wire/Notations";
import type { NotationsChanged } from "../wire/NotationsChanged";
import type { BibEntriesChanged } from "../wire/BibEntriesChanged";
import type { BibEntries } from "../wire/BibEntries";
import type { BibEntryEdit } from "../wire/BibEntryEdit";
import type { Access } from "../wire/Access";
import type { Keep } from "../wire/Keep";
import type { Received } from "../wire/Received";
import type { Reply } from "../wire/Reply";
import type { VersionList } from "../wire/VersionList";
import type { Span } from "../wire/Span";
import type { Block } from "../wire/Block";
import type { BlockId } from "../wire/BlockId";
import type { Diagnostic } from "../wire/Diagnostic";
import type { OutlineEntry } from "../wire/OutlineEntry";
import { readLatex } from "./latex";
import { AS_THE_DOCUMENT_SAYS } from "./pdf";
import { OpenFile } from "../session/openFile.svelte";

/** The calls about one open document. */
export abstract class DocumentCalls extends OpenFile {
  /** Where the document was left the last time on this computer; `null` when there is nothing to offer. */
  async leftAt(): Promise<FoundAgain | null> {
    const reply = await this.backend.call({ type: "LeftAt", value: { session: this.session } });
    return reply.type === "LeftAt" ? reply.value : null;
  }

  /** The headings of the document, in order. */
  async outline(): Promise<OutlineEntry[]> {
    const reply = await this.backend.call({ type: "Outline", value: { session: this.session } });
    return reply.type === "Outline" ? reply.value : [];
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

  /** The labels decker would give to a block and to its panels, to show in gray in their fields. */
  async labelHints(id: BlockId): Promise<LabelHints | null> {
    const reply = await this.backend.call({ type: "LabelHints", value: { session: this.session, block: id } });
    return reply.type === "LabelHints" ? reply.value : null;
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

  /** The tracked change after the selection (`forward`) or before it; `null` when there is none. */
  async nextChange(forward: boolean): Promise<FoundChange | null> {
    const reply = await this.backend.call({ type: "NextChange", value: { session: this.session, forward } });
    return reply.type === "NextChange" ? reply.value : null;
  }

  /** The entries of the bibliography, with where each is cited. */
  async entries(): Promise<BibEntries | null> {
    const reply = await this.backend.call({ type: "BibEntries", value: { session: this.session } });
    return reply.type === "BibEntries" ? reply.value : null;
  }

  /**
   * Adds, changes, deletes, duplicates, renames or imports entries (one step of undo). `file`
   * is the bibliography file; leave it out for the file the work is in, or the first.
   * Throws `CallFailed` with the reason when it cannot be done.
   */
  async changeBibEntries(change: BibChange, file: string | null = null): Promise<BibEntriesChanged> {
    this.flush();
    const reply = await this.backend.call({
      type: "ChangeBibEntries",
      value: { session: this.session, file, change },
    });
    if (reply.type === "BibEntriesChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The key an entry being written would get in this document; `old` is the one it has. */
  async makeKey(entry: BibEntryEdit, old: string | null): Promise<string> {
    const reply = await this.backend.call({ type: "MakeKey", value: { session: this.session, entry, old } });
    return reply.type === "KeyMade" ? reply.value : entry.key;
  }

  /** The person's library, as summaries; `reload` reads its file again. */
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

  /** Asks the person for a library file; `null` when they change their mind or this backend cannot ask. */
  async chooseLibrary(kind: LibraryKind): Promise<string | null> {
    return (await this.backend.chooseLibrary?.(kind)) ?? null;
  }

  /**
   * Sets a library file (the `.bib` library or the notations file), or clears the setting
   * with `null`; the session reads it. Throws `CallFailed` with the reason.
   */
  async setLibrary(kind: LibraryKind, path: string | null): Promise<void> {
    const reply = await this.backend.call({ type: "ChooseLibrary", value: { session: this.session, kind, path } });
    if (reply.type !== "LibraryChanged") throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The person's notation library, as summaries; `reload` reads its file again. */
  async notationLibrary(reload = false): Promise<NotationLibraryView | null> {
    const reply = await this.backend.call({ type: "NotationLibrary", value: { session: this.session, reload } });
    return reply.type === "NotationLibrary" ? reply.value : null;
  }

  /**
   * Sends entries of the document to the notation library (not a step of undo). Throws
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

  /** Reads the macros and acronyms of a LaTeX preamble: what accepting each would do. */
  async readPreamble(text: string): Promise<MacroReview[]> {
    const reply = await this.backend.call({ type: "ReadPreamble", value: { session: this.session, text } });
    if (reply.type === "PreambleRead") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** Says where the document is shared, or agrees to the address it came with: one on a git host, or a folder. */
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
   * changes under their name. Gives their name, what the merge has to tell, and what
   * was not understood in the file.
   */
  async mergeWord(path: string): Promise<Extract<Reply, { type: "Merged" }>["value"]> {
    this.flush();
    const signer = { name: this.author, email: "" };
    const reply = await this.backend.call({ type: "MergeWord", value: { session: this.session, path, signer } });
    if (reply.type === "Merged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "not merged");
  }

  /** Chooses between ours and a co-author's, for something both changed outside the text. */
  async choose(difference: number, keep: Keep): Promise<void> {
    this.flush();
    const reply = await this.backend.call({ type: "Choose", value: { session: this.session, difference, keep } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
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

  /** Writes the pages as a PDF file. Resolves when the file is written. */
  async exportPdf(path: string, choices = AS_THE_DOCUMENT_SAYS): Promise<void> {
    this.flush();
    const reply = await this.backend.call({ type: "ExportPdf", value: { session: this.session, path, choices } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }
}
