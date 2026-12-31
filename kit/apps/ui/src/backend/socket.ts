// The backend of a plain browser: a web socket to `decker serve`.
//
// Every call is sent with a number; the answer carries the same number, which is how
// it finds the promise that waits for it. Messages without a number are pushes.
// (The Rust side of this is kit/crates/decker-cli/src/serve.rs.)

import type { Call } from "../wire/Call";
import type { LibraryKind } from "../wire/LibraryKind";
import type { Push } from "../wire/Push";
import type { Reply } from "../wire/Reply";
import type { Backend, ClipboardContents, Listener } from "./backend";
import { openWritten } from "./written";
import { contentsNow, writeRich } from "./clipboard";
import { askPath, DOCUMENT_FILE, endingOf, EXPORT_ENDINGS, exportFilter, fileFilter, withExtension, type FileKind } from "./files";
import { say } from "../words/words";

/** Whether the page only notes what it would open (see `addressOpener`). */
const keepsAddresses = (search: string): boolean => new URLSearchParams(search).get("addresses") === "keep";

/**
 * What opening an address (a link of the document) does in a browser, by the page's own
 * address (`location.search`): a new tab; or, with `addresses=keep` (what the browser tests
 * ask), nothing but adding it to `globalThis.deckerAddresses`, so that no test opens a tab
 * or reaches the network, and a test can read what would have been opened.
 */
export function addressOpener(search: string): (address: string) => void {
  if (keepsAddresses(search)) {
    return (address) => {
      const kept = globalThis as { deckerAddresses?: string[] };
      kept.deckerAddresses = [...(kept.deckerAddresses ?? []), address];
    };
  }
  // In a browser the page opens it in a new tab: the server may be another computer, whose
  // browser the person does not see.
  return (address) => void window.open(address, "_blank", "noopener");
}

/** What `decker serve` sends: an answer to a call, or a push. */
type Received = { id: number; reply: Reply } | { push: Push };

/** What every call is answered once the program behind the page is gone. */
const STOPPED: Reply = { type: "Failed", value: "decker serve has stopped" };

export class SocketBackend implements Backend {
  private socket: WebSocket;
  /** Resolves once the socket is open: calls made before that wait for it. */
  private opened: Promise<void>;
  /** The number of the last call. */
  private last = 0;
  /** The calls that wait for their answer, by number. */
  private waiting = new Map<number, (reply: Reply) => void>();
  private listeners = new Set<Listener>();
  /** Opens an address (see `addressOpener`). */
  private readonly opener = addressOpener(typeof location === "undefined" ? "" : location.search);

  /**
   * `kind` is what the app keeps its documents in (a `.dkw` file for decker Write, a
   * `.dks` file for decker Stage): the boxes that ask for a new one add its ending.
   */
  constructor(
    address: string,
    private readonly kind: FileKind = DOCUMENT_FILE,
  ) {
    this.socket = new WebSocket(address);
    this.opened = new Promise((resolve, reject) => {
      this.socket.onopen = () => resolve();
      this.socket.onerror = () => reject(new Error(`cannot reach decker serve at ${address}`));
    });
    this.socket.onmessage = (message) => this.receive(JSON.parse(message.data as string) as Received);
    // A socket that closes answers nothing more: the calls that wait are told so.
    this.socket.onclose = () => {
      for (const resolve of this.waiting.values()) resolve(STOPPED);
      this.waiting.clear();
    };
  }

  async call(call: Call): Promise<Reply> {
    await this.opened;
    // A closed socket takes a message without a word and never answers: the call is answered as
    // those that waited when it closed, for the page goes on asking by itself (the spelling of
    // what was typed last), and nobody handles an error there.
    if (this.socket.readyState > WebSocket.OPEN) return STOPPED;
    const id = ++this.last;
    return new Promise((resolve) => {
      this.waiting.set(id, resolve);
      this.socket.send(JSON.stringify({ id, call }));
    });
  }

  listen(listener: Listener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  // In a browser the document is named in the address of the page: `?open=/a/path`.
  async startDocument(): Promise<string | null> {
    return new URLSearchParams(location.search).get("open");
  }

  // A browser cannot show the file dialogs of the system for a path; while
  // developing, typing the path is enough.
  async chooseDocument(): Promise<string | null> {
    return askPath(fileFilter(this.kind.words, this.kind.extension).name);
  }

  async chooseFolder(): Promise<string | null> {
    return askPath(say("file.folder"));
  }

  async chooseImport(): Promise<string | null> {
    return askPath(fileFilter("file.importable", "tex", "md", "typ", "docx").name);
  }

  async chooseWordFile(): Promise<string | null> {
    return askPath(fileFilter("file.word", "docx").name);
  }

  copy(text: string): Promise<void> {
    return navigator.clipboard.writeText(text);
  }

  pasted(): Promise<string> {
    // The browser refuses without permission, or when the clipboard changes meanwhile: nothing to paste.
    return navigator.clipboard.readText().catch(() => "");
  }

  async pastedPicture(): Promise<Blob | null> {
    // The browser may refuse to read the clipboard (no permission): then there is none.
    const items = await navigator.clipboard.read().catch(() => []);
    for (const item of items) {
      const type = item.types.find((kind) => kind.startsWith("image/"));
      if (type) return item.getType(type).catch(() => null);
    }
    return null;
  }

  copyRich(text: string, html: string): Promise<void> {
    return writeRich(text, html);
  }

  async pastedRich(): Promise<ClipboardContents> {
    // The browser may refuse to read the clipboard as items (no permission, or a browser
    // that cannot): the text is then all there is.
    const contents = await contentsNow(() => navigator.clipboard.read());
    if (contents) return contents;
    return { text: await navigator.clipboard.readText().catch(() => ""), html: "", picture: null };
  }

  async chooseNewDocument(name?: string): Promise<string | null> {
    const proposed = name ? `${name}.${this.kind.extension}` : this.kind.proposed;
    const path = askPath(fileFilter(this.kind.words, this.kind.extension).name, proposed);
    return path ? withExtension(path, this.kind.extension) : null;
  }

  async chooseNewFolder(): Promise<string | null> {
    return askPath(say("file.folder"));
  }

  async choosePicture(): Promise<string | null> {
    return askPath(say("file.pictures"));
  }

  async choosePython(): Promise<string | null> {
    return askPath(say("python.title"));
  }

  async chooseVideo(): Promise<string | null> {
    return askPath(fileFilter("file.videos", "mp4", "webm", "gif").name);
  }

  async choosePresentation(): Promise<string | null> {
    return askPath(fileFilter("file.reusable", "dks", "dkl", "pptx").name);
  }

  async chooseLibrary(kind: LibraryKind): Promise<string | null> {
    return askPath((kind === "Notations" ? fileFilter("file.notations", "toml") : fileFilter("file.bibtex", "bib")).name);
  }

  async chooseTarget(proposed: string): Promise<string | null> {
    const path = askPath(exportFilter(proposed).filters[0]?.name ?? say("file.folder"), proposed);
    const ending = endingOf(proposed, EXPORT_ENDINGS);
    return path && ending ? withExtension(path, ending) : path;
  }

  async openAddress(address: string): Promise<void> {
    this.opener(address);
  }

  async openExported(path: string, show: boolean): Promise<void> {
    // The browser tests open nothing: what would be opened is noted with the addresses.
    if (keepsAddresses(location.search)) return this.opener(`file://${show ? path.replace(/[^/\\]+$/, "") : path}`);
    await openWritten((call) => this.call(call), path, show);
  }

  private receive(received: Received): void {
    if ("push" in received) {
      for (const listener of this.listeners) listener(received.push);
      return;
    }
    this.waiting.get(received.id)?.(received.reply);
    this.waiting.delete(received.id);
  }
}
