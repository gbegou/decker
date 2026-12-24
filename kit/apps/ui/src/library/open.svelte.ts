// A library that is open by itself: a person's `.bib` file or notation file, without a document.
//
// The window of decker Library has one. It is to a library what `OpenDocument` is to a document:
// the calls, and what is shown, asked again whenever the file changes, by this window or by
// another program. The managers of a document and this one draw their lists with the same parts
// (`parts/bibliography`, `parts/notations`), which only need the methods both have.
//
// The fields marked `$state` are Svelte "runes": a component that reads one is drawn again when
// it changes.

import { CallFailed, type Backend } from "../backend/backend";
import type { BibChange } from "../wire/BibChange";
import type { ExportForm } from "../wire/ExportForm";
import type { LibraryProposal } from "../wire/LibraryProposal";
import type { LibraryState } from "../wire/LibraryState";
import type { MacroReview } from "../wire/MacroReview";
import type { ManagerCall } from "../wire/ManagerCall";
import type { ManagerOptions } from "../wire/ManagerOptions";
import type { ManagerReply } from "../wire/ManagerReply";
import type { LibraryKind } from "../wire/LibraryKind";
import type { NotationChange } from "../wire/NotationChange";
import type { Notations } from "../wire/Notations";
import type { NotationsChanged } from "../wire/NotationsChanged";
import type { OpenPlace } from "../wire/OpenPlace";
import type { ProposalAnswer } from "../wire/ProposalAnswer";
import type { SessionId } from "../wire/SessionId";
import type { Spelled } from "../wire/Spelled";
import type { BibEntriesChanged } from "../wire/BibEntriesChanged";
import type { BibEntryEdit } from "../wire/BibEntryEdit";
import type { BibEntryField } from "../wire/BibEntryField";
import type { BibEntries } from "../wire/BibEntries";

/** Asks something of the libraries; throws `CallFailed` with the reason when it cannot be done. */
export async function askLibraries(backend: Backend, call: ManagerCall): Promise<ManagerReply | null> {
  const reply = await backend.call({ type: "Manager", value: call });
  if (reply.type === "Manager") return reply.value;
  if (reply.type === "Failed") throw new CallFailed(reply.value);
  return null;
}

/** What the person chose about their libraries: which files, looking up DOIs, their profile. */
export async function libraryOptions(backend: Backend, call: ManagerCall = { type: "Options" }): Promise<ManagerOptions> {
  const reply = await askLibraries(backend, call);
  if (reply?.type !== "Options") throw new CallFailed("unexpected answer");
  return reply.value;
}

/** Shows the window of a library, whoever has it: `from` is the document that asks. */
export async function showLibrary(backend: Backend, kind: LibraryKind, from: SessionId | null = null, path: string | null = null): Promise<void> {
  await askLibraries(backend, { type: "Show", value: { kind, path, from } });
}

export class OpenLibrary {
  /** Where the file is, what can be undone, why it cannot be read. */
  state: LibraryState = $state() as LibraryState;
  /** Grows with each change of the file: whoever shows its content asks again. */
  revision = $state(0);
  /** What assistants propose, until the person says. */
  proposals: LibraryProposal[] = $state([]);

  private stop: () => void = () => {};

  private constructor(
    private readonly backend: Backend,
    /** The number of the library. */
    readonly session: SessionId,
    state: LibraryState,
  ) {
    this.state = state;
  }

  /**
   * Opens a library file, or the person's own when `path` is `null`. Gives `null` when they have
   * none yet, and throws `CallFailed` with the reason when the file cannot be opened.
   */
  static async open(backend: Backend, kind: LibraryKind, path: string | null): Promise<OpenLibrary | null> {
    const reply = await askLibraries(backend, { type: "Open", value: { kind, path } });
    if (reply?.type === "NoLibrary") return null;
    if (reply?.type !== "Opened") throw new CallFailed("unexpected answer");
    const open = new OpenLibrary(backend, reply.value.session, reply.value.state);
    open.stop = backend.listen((push) => {
      if (push.session === open.session && push.event.type === "Library") void open.refresh();
    });
    await open.refresh();
    return open;
  }

  /** Asks where things stand, after a change of the file or of what is proposed. */
  private async refresh(): Promise<void> {
    const state = await this.ask({ type: "State", value: { session: this.session } });
    if (state?.type === "State") this.state = state.value;
    const proposed = await this.ask({ type: "Proposals", value: { session: this.session } });
    if (proposed?.type === "Proposals") this.proposals = proposed.value;
    this.revision += 1;
  }

  /** The name of the file. */
  get name(): string {
    return this.state.path.split(/[\\/]/).pop() ?? this.state.path;
  }

  /** Lets go of the library. The file is saved at each change: nothing can be lost. */
  async close(): Promise<void> {
    this.stop();
    await this.backend.call({ type: "Close", value: { session: this.session } });
  }

  /** The entries, for a `.bib` file. */
  async entries(): Promise<BibEntries | null> {
    const reply = await this.backend.call({ type: "BibEntries", value: { session: this.session } });
    return reply.type === "BibEntries" ? reply.value : null;
  }

  /** Changes the entries. The file is saved, and the change is one step of undo. */
  async changeBibEntries(change: BibChange): Promise<BibEntriesChanged> {
    const reply = await this.backend.call({ type: "ChangeBibEntries", value: { session: this.session, file: null, change } });
    if (reply.type === "BibEntriesChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The notations and acronyms, for a notation file. */
  async notations(): Promise<Notations | null> {
    const reply = await this.backend.call({ type: "Notations", value: { session: this.session } });
    return reply.type === "Notations" ? reply.value : null;
  }

  /** Changes the notations. The file is saved, and the change is one step of undo. */
  async changeNotations(change: NotationChange): Promise<NotationsChanged> {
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

  /** Undoes the last step (`back`), or does again the last one undone. */
  async step(back: boolean): Promise<void> {
    await this.ask({ type: "Step", value: { session: this.session, back } });
  }

  /** Writes entries to a file. */
  async export(names: string[], form: ExportForm, path: string): Promise<void> {
    await this.ask({ type: "Export", value: { session: this.session, names, form, path } });
  }

  /** Entries as text, for the clipboard. */
  async exportText(names: string[], form: ExportForm): Promise<string> {
    const reply = await this.ask({ type: "ExportText", value: { session: this.session, names, form } });
    return reply?.type === "Text" ? reply.value : "";
  }

  /** The text of a file to import, whatever its encoding. */
  async readFile(path: string): Promise<string> {
    const reply = await this.ask({ type: "ReadFile", value: { path } });
    return reply?.type === "Text" ? reply.value : "";
  }

  /** An entry as a citation style prints it, as HTML; empty when it cannot be read. */
  async formatted(key: string, style: string): Promise<string> {
    const reply = await this.ask({ type: "Formatted", value: { session: this.session, keys: [key], style } });
    return reply?.type === "Formatted" ? (reply.value[0]?.[1] ?? "") : "";
  }

  /** Makes an entry from a PDF, or attaches it to the entry of the same work. */
  async takePaper(paper: string | File): Promise<{ key: string; new: boolean }> {
    const session = this.session;
    const call: ManagerCall =
      typeof paper === "string"
        ? { type: "TakePaper", value: { session, path: paper } }
        : { type: "TakePaperData", value: { session, name: paper.name, data: await base64(paper) } };
    const reply = await this.ask(call);
    if (reply?.type !== "PaperTaken") throw new CallFailed("unexpected answer");
    return reply.value;
  }

  /** Attaches a file to an entry. */
  async attach(key: string, path: string): Promise<void> {
    await this.ask({ type: "AttachPaper", value: { session: this.session, key, path } });
  }

  /** Opens the PDF of an entry in the person's reader. */
  async openPaper(key: string): Promise<void> {
    await this.ask({ type: "OpenPaper", value: { session: this.session, key } });
  }

  /** The record of a DOI or arXiv id; `null` when the person has not allowed looking it up. */
  async lookUp(text: string): Promise<BibEntryEdit | null> {
    const reply = await this.ask({ type: "LookUp", value: { text } });
    return reply?.type === "Found" ? reply.value : null;
  }

  /** Writes the fields the person took, in an entry or a new one. Gives the key. */
  async takeFields(old: string | null, kind: string | null, key: string | null, fields: BibEntryField[]): Promise<string | null> {
    const reply = await this.ask({ type: "TakeFields", value: { session: this.session, old, kind, key, fields } });
    return reply?.type === "Taken" ? reply.value : null;
  }

  /** Answers a proposal. Gives the key or the name of what was written. */
  async answer(id: number, answer: ProposalAnswer): Promise<string | null> {
    const reply = await this.ask({ type: "AnswerProposal", value: { session: this.session, id, answer } });
    return reply?.type === "Taken" ? reply.value : null;
  }

  /** The documents and presentations open in any decker app. */
  async places(): Promise<OpenPlace[]> {
    const reply = await this.ask({ type: "Places" });
    return reply?.type === "Places" ? reply.value : [];
  }

  /** What a document cites, or the notations it uses, open or not. */
  async usedIn(place: string): Promise<string[]> {
    const reply = await this.ask({ type: "UsedIn", value: { kind: this.state.kind, place } });
    return reply?.type === "Names" ? reply.value : [];
  }

  /**
   * Puts entries in an open document; `insert` cites them at the caret too. Gives those the
   * document has with another content, which were left unless `replace` is set.
   */
  async use(names: string[], place: string, how: { insert: boolean; replace: boolean }): Promise<string[]> {
    const reply = await this.ask({ type: "Use", value: { session: this.session, names, place, ...how } });
    return reply?.type === "Clashes" ? reply.value : [];
  }

  private ask(call: ManagerCall): Promise<ManagerReply | null> {
    return askLibraries(this.backend, call);
  }
}

/** The bytes of a file, in base64. */
function base64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    // A data address: "data:application/pdf;base64,…".
    reader.onload = () => resolve(String(reader.result).split(",")[1] ?? "");
    reader.onerror = () => reject(new CallFailed("the file cannot be read"));
    reader.readAsDataURL(file);
  });
}
