// What a window asks about an open document, and what it has done to its files, its entries and its
// versions: one call to the session each, with its answer.
//
// What it has in common with a presentation is in `SharedFile` (`session/shared.svelte.ts`), which
// this extends. `OpenDocument` (`open.svelte.ts`) adds what the window keeps of the document.

import { CallFailed } from "../backend/backend";
import type { LabelHints } from "../wire/LabelHints";
import type { LatexFormula } from "../wire/LatexFormula";
import type { FormSample } from "../wire/FormSample";
import type { KindSample } from "../wire/KindSample";
import type { Reference } from "../wire/Reference";
import type { Layout } from "../wire/Layout";
import type { Metadata } from "../wire/Metadata";
import type { Query } from "../wire/Query";
import type { Bank } from "../wire/Bank";
import type { BroughtQuestions } from "../wire/BroughtQuestions";
import type { BibChange } from "../wire/BibChange";
import type { LibraryChange } from "../wire/LibraryChange";
import type { LibraryChanged } from "../wire/LibraryChanged";
import type { LibraryView } from "../wire/LibraryView";
import type { FoundAgain } from "../wire/FoundAgain";
import type { FoundChange } from "../wire/FoundChange";
import type { Review } from "../wire/Review";
import type { BibEntriesChanged } from "../wire/BibEntriesChanged";
import type { BibEntries } from "../wire/BibEntries";
import type { BibEntryEdit } from "../wire/BibEntryEdit";
import type { Access } from "../wire/Access";
import type { Keep } from "../wire/Keep";
import type { Received } from "../wire/Received";
import type { Reply } from "../wire/Reply";
import type { ValueChange } from "../wire/ValueChange";
import type { ValuesView } from "../wire/ValuesView";
import type { VersionList } from "../wire/VersionList";
import type { Span } from "../wire/Span";
import type { Block } from "../wire/Block";
import type { BlockId } from "../wire/BlockId";
import type { Diagnostic } from "../wire/Diagnostic";
import type { OutlineEntry } from "../wire/OutlineEntry";
import { readLatex } from "./latex";
import { AS_THE_DOCUMENT_SAYS } from "./pdf";
import { SharedFile } from "../session/shared.svelte";

/** The calls about one open document. */
export abstract class DocumentCalls extends SharedFile {
  /** Where the document was left the last time on this computer; `null` when there is nothing to offer. */
  async leftAt(): Promise<FoundAgain | null> {
    const reply = await this.backend.call({ type: "LeftAt", value: { session: this.session } });
    return reply.type === "LeftAt" ? reply.value : null;
  }

  /**
   * The named values of a file, `values.toml` when none is asked, with the number of times each is used. `null` when
   * that file cannot be read, as after the undoing of a new variant.
   */
  async values(file: string | null = null): Promise<ValuesView | null> {
    const reply = await this.backend.call({ type: "Values", value: { session: this.session, file } });
    return reply.type === "Values" ? reply.value : null;
  }

  /**
   * Adds, changes, renames or deletes a named value of a file, or makes a variant: one step of undo. Throws `CallFailed`
   * with the reason.
   */
  async changeValues(change: ValueChange, file: string | null = null): Promise<void> {
    this.flush();
    const reply = await this.backend.call({ type: "ChangeValues", value: { session: this.session, file, change } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }

  /** The questions of another document. Throws `CallFailed` with the reason. */
  async bank(path: string): Promise<Bank> {
    const reply = await this.backend.call({ type: "Questions", value: { path } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "Questions" ? reply.value : { title: "", questions: [], beside: [] };
  }

  /** Copies questions of another document, by rank, after the one at the caret. Throws `CallFailed` with the reason. */
  async bringQuestions(path: string, questions: number[]): Promise<BroughtQuestions | null> {
    this.flush();
    const reply = await this.backend.call({ type: "BringQuestions", value: { session: this.session, path, questions, after: null } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "QuestionsBrought" ? reply.value : null;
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

  /** An example of the captions and the references of every kind, as the layout prints them now. */
  async kindSamples(): Promise<KindSample[]> {
    const reply = await this.backend.call({ type: "KindSamples", value: { session: this.session } });
    return reply.type === "KindSamples" ? reply.value : [];
  }

  /** What a reference at the caret prints in each form it can have. */
  async formSamples(reference: Reference): Promise<FormSample[]> {
    const reply = await this.backend.call({ type: "FormSamples", value: { session: this.session, reference } });
    return reply.type === "FormSamples" ? reply.value : [];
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

  /** Writes the pages as a PDF file. Resolves when the file is written, with what its edition leaves out. */
  async exportPdf(path: string, choices = AS_THE_DOCUMENT_SAYS): Promise<Diagnostic[]> {
    this.flush();
    const reply = await this.backend.call({ type: "ExportPdf", value: { session: this.session, path, choices } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "Exported" ? reply.value : [];
  }
}
