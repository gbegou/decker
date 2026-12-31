// A library that is open by itself: a person's `.bib` file, notation file or folder of pictures, without a
// document.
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
import type { Citing } from "../wire/Citing";
import type { EntryFiles } from "../wire/EntryFiles";
import type { ExportForm } from "../wire/ExportForm";
import type { FilePlan } from "../wire/FilePlan";
import type { FilesFiled } from "../wire/FilesFiled";
import type { Filing } from "../wire/Filing";
import type { LibraryProposal } from "../wire/LibraryProposal";
import type { LibraryState } from "../wire/LibraryState";
import type { MacroReview } from "../wire/MacroReview";
import type { ManagerCall } from "../wire/ManagerCall";
import type { ManagerOptions } from "../wire/ManagerOptions";
import type { ManagerReply } from "../wire/ManagerReply";
import type { KeptPicture } from "../wire/KeptPicture";
import type { LibraryKind } from "../wire/LibraryKind";
import type { LibraryPictures } from "../wire/LibraryPictures";
import type { NotationChange } from "../wire/NotationChange";
import type { Notations } from "../wire/Notations";
import type { NotationsChanged } from "../wire/NotationsChanged";
import type { OnClash } from "../wire/OnClash";
import type { OpenPlace } from "../wire/OpenPlace";
import type { PictureLibraryChange } from "../wire/PictureLibraryChange";
import type { ProposalAnswer } from "../wire/ProposalAnswer";
import type { SessionId } from "../wire/SessionId";
import type { Spelled } from "../wire/Spelled";
import type { Taking } from "../wire/Taking";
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

/** An entry that was written. */
export interface TakenEntry {
  /** Its key or its name; `null` when nothing was written. */
  key: string | null;
  /** The key a new entry would have, which another entry has. */
  taken: string | null;
}

/** What became of a file that was given to a library. */
export interface TakenFile extends TakenEntry {
  /** The key of the entry that has it. */
  key: string;
  /** Whether the entry is new, got the file, or had it. */
  how: Taking;
  /** Whether a DOI or an arXiv ID is known of a new entry. */
  identified: boolean;
}

/** What became of entries in a document. */
export interface UsedEntries {
  /** Those it has with another content, which were left. */
  clashes: string[];
  /** Those with another key there than they came with, or than they had. */
  renamed: [string, string][];
  /** Whether a picture came with its credit printed, since its license asks for it. */
  credited: boolean;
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

  /** The pictures, for a library of them. */
  async pictures(): Promise<LibraryPictures | null> {
    const reply = await this.ask({ type: "Pictures", value: { session: this.session } });
    return reply?.type === "Pictures" ? reply.value : null;
  }

  /** Changes what is said of the pictures. The file is saved, and the change is one step of undo. */
  async changePictures(change: PictureLibraryChange): Promise<void> {
    await this.ask({ type: "ChangePictures", value: { session: this.session, change } });
  }

  /** A picture drawn small, as an address for an `<img>`; `null` when its file is missing or cannot be drawn. */
  async smallPicture(file: string): Promise<string | null> {
    const reply = await this.ask({ type: "SmallPicture", value: { session: this.session, file } });
    return reply?.type === "SmallPicture" && reply.value ? `data:image/png;base64,${reply.value}` : null;
  }

  /** The pictures of the library that the document at `place` has copies of, whatever their names there. */
  async picturesIn(place: string): Promise<string[]> {
    const reply = await this.ask({ type: "PicturesIn", value: { session: this.session, place } });
    return reply?.type === "Names" ? reply.value : [];
  }

  /** Copies a picture file into the library. Those with the same `group` are one step of undo. */
  async keepPicture(file: string | File, group: number | null = null): Promise<KeptPicture> {
    const session = this.session;
    const reply = await this.ask(
      typeof file === "string"
        ? { type: "KeepPicture", value: { session, path: file, group } }
        : { type: "KeepPictureData", value: { session, name: file.name, data: await base64(file), group } },
    );
    if (reply?.type !== "PictureKept") throw new CallFailed("unexpected answer");
    return reply.value;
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

  /**
   * Makes an entry from a PDF, or attaches it to the entry it is of. Those with the same `group` are one
   * step of undo.
   */
  async takePaper(paper: string | File, group: number | null = null): Promise<TakenFile> {
    const session = this.session;
    return this.taken(
      typeof paper === "string"
        ? { type: "TakePaper", value: { session, path: paper, group } }
        : { type: "TakePaperData", value: { session, name: paper.name, data: await base64(paper), group } },
    );
  }

  /** Attaches a file to an entry, any file. */
  async attach(key: string, file: string | File, group: number | null = null): Promise<TakenFile> {
    const session = this.session;
    return this.taken(
      typeof file === "string"
        ? { type: "AttachFile", value: { session, key, path: file, group } }
        : { type: "AttachFileData", value: { session, key, name: file.name, data: await base64(file), group } },
    );
  }

  /** Gives the library a file: what became of it. */
  private async taken(call: ManagerCall): Promise<TakenFile> {
    const reply = await this.ask(call);
    if (reply?.type !== "PaperTaken") throw new CallFailed("unexpected answer");
    return reply.value;
  }

  /** The files to take of what was dropped: of a folder, the PDF files in it. */
  async dropped(paths: string[]): Promise<{ files: string[]; folders: number }> {
    const reply = await this.ask({ type: "Dropped", value: { paths } });
    return reply?.type === "Dropped" ? reply.value : { files: paths, folders: 0 };
  }

  /** The files of an entry, and its pages on the web. */
  async files(key: string): Promise<EntryFiles> {
    const reply = await this.ask({ type: "Files", value: { session: this.session, key } });
    return reply?.type === "Files" ? reply.value : { files: [], links: [] };
  }

  /** Opens a file of an entry in the person's program for it, or shows it in its `folder`. */
  async openAttached(key: string, path: string, folder: boolean): Promise<void> {
    await this.ask({ type: "OpenAttached", value: { session: this.session, key, path, folder } });
  }

  /** Says where a file that is missing is now. */
  async locate(key: string, path: string, found: string): Promise<void> {
    await this.ask({ type: "LocateFile", value: { session: this.session, key, path, found } });
  }

  /** Opens a page of the web in the person's browser. */
  async openPage(address: string): Promise<void> {
    await this.ask({ type: "OpenPage", value: { address } });
  }

  /** What storing or renaming the files of entries would do. */
  async filePlan(keys: string[], what: Filing): Promise<FilePlan> {
    const reply = await this.ask({ type: "FilePlan", value: { session: this.session, keys, what } });
    return reply?.type === "FilePlan" ? reply.value : { moves: [], missing: 0 };
  }

  /** Stores the files of entries in the person's folder, or names them by the pattern, as one step of undo. */
  async fileAway(keys: string[], what: Filing): Promise<FilesFiled> {
    const reply = await this.ask({ type: "FileAway", value: { session: this.session, keys, what } });
    return reply?.type === "Filed" ? reply.value : { count: 0, failed: [] };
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

  /** Writes the fields the person took, in an entry or a new one. */
  async takeFields(old: string | null, kind: string | null, key: string | null, fields: BibEntryField[], group: number | null = null): Promise<TakenEntry> {
    const reply = await this.ask({ type: "TakeFields", value: { session: this.session, old, kind, key, fields, group } });
    return reply?.type === "Taken" ? reply.value : { key: null, taken: null };
  }

  /** Answers a proposal. */
  async answer(id: number, answer: ProposalAnswer): Promise<TakenEntry> {
    const reply = await this.ask({ type: "AnswerProposal", value: { session: this.session, id, answer } });
    // Before the program says so: its button would be there for a moment more, and answer nothing.
    this.proposals = this.proposals.filter((proposal) => proposal.id !== id);
    return reply?.type === "Taken" ? reply.value : { key: null, taken: null };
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
   * Puts entries in an open document; `insert` cites them at the caret too, `clash` says what to do
   * with those the document has with another content.
   */
  async use(names: string[], place: string, how: { insert: boolean; clash: OnClash }): Promise<UsedEntries> {
    const reply = await this.ask({ type: "Use", value: { session: this.session, names, place, ...how } });
    return reply?.type === "Used" ? reply.value : { clashes: [], renamed: [], credited: false };
  }

  /** The keys entries would get if they were made again: those that would change, old and new. */
  async newKeys(keys: string[]): Promise<[string, string][]> {
    const reply = await this.ask({ type: "NewKeys", value: { session: this.session, keys } });
    return reply?.type === "NewKeys" ? reply.value : [];
  }

  /** Where entries are cited, in all that is open, and in the document at `also` even closed. */
  async citedIn(keys: string[], also: string | null): Promise<Citing[]> {
    const reply = await this.ask({ type: "CitedIn", value: { session: this.session, keys, also } });
    return reply?.type === "Cited" ? reply.value : [];
  }

  /** Has an open document take keys that changed, in its text and in its own entries. */
  async followKeys(place: string, renamed: [string, string][]): Promise<UsedEntries> {
    const reply = await this.ask({ type: "FollowKeys", value: { place, renamed } });
    return reply?.type === "Used" ? reply.value : { clashes: [], renamed: [], credited: false };
  }

  /** The key an entry being written would get; `old` is the one it has. */
  async makeKey(entry: BibEntryEdit, old: string | null): Promise<string> {
    const reply = await this.backend.call({ type: "MakeKey", value: { session: this.session, entry, old } });
    return reply.type === "KeyMade" ? reply.value : entry.key;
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
