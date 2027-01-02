// The backend inside the app: calls go through Tauri to the Rust side of decker Write
// (kit/crates/decker/src/apps/write.rs), and file dialogs are those of the system.

import type { Backend, ClipboardContents, Listener } from "$ui/backend/backend";
import { contentsNow, pngOf } from "$ui/backend/clipboard";
import { openWritten } from "$ui/backend/written";
import type { Call } from "$ui/wire/Call";
import type { LibraryKind } from "$ui/wire/LibraryKind";
import type { Push } from "$ui/wire/Push";
import type { Reply } from "$ui/wire/Reply";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { readImage, readText, writeHtml, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";
import { FileBoxes } from "$ui/backend/boxes";
import { inPlace } from "$ui/backend/aside";
import { passDrops, refuseStrayDrops } from "$ui/backend/dropped";
import { Closing } from "$ui/backend/closing";
import type { HandedFiles } from "$ui/backend/handed";
import { isAlone } from "$ui/panels/documents";
import { Pushes } from "$ui/backend/pushes";
import { DOCUMENT_FILE, exportFilter, exportTitle, fileFilter, libraryFilter, folderFilter, withExtension } from "$ui/backend/files";
import { say } from "$ui/words/words";

export class TauriBackend implements Backend {
  /** The boxes that ask for a file (`backend/boxes.ts`). */
  private readonly boxes = new FileBoxes({ open, save });

  /** What the host pushes, heard once for the whole window (`backend/pushes.ts`). */
  private readonly pushes = new Pushes((hear) => listen<Push>("push", (event) => hear(event.payload)));

  /** Asks before the window closes, or the app quits. */
  private readonly closing = new Closing({ onCloseRequested: (heard) => getCurrentWindow().onCloseRequested(heard), invoke });

  constructor() {
    refuseStrayDrops(window);
    // Of the window of the app only: a browser gives a page its files.
    passDrops({ listen: (told) => getCurrentWebview().onDragDropEvent(told), take: (rank) => invoke("take_dropped", { rank }) });
  }

  /**
   * `call` is the one command the Rust side has; the name of what is asked is inside the
   * message. Tauri would run the calls at the same time, and keys typed quickly could arrive in
   * the wrong order: they are sent one after the other, but for those that need not wait
   * (`backend/aside.ts`).
   */
  private readonly send = inPlace(async (call: Call) => {
    await this.pushes.heard;
    return invoke<Reply>("call", { call });
  });

  call(call: Call): Promise<Reply> {
    return this.send(call);
  }

  listen(listener: Listener): () => void {
    return this.pushes.listen(listener);
  }

  startDocument(): Promise<string | null> {
    // The window of a chapter has it in its address; the first window shows what the app was started for.
    const chapter = new URLSearchParams(location.search).get("open");
    return chapter === null ? invoke<string | null>("start_document") : Promise.resolve(chapter);
  }

  onCloseAsked(ask: () => Promise<boolean>): () => void {
    return this.closing.listen(ask);
  }

  quit(): Promise<boolean> {
    return this.closing.quit();
  }

  /** What a Mac hands over while the app runs (kit/crates/decker/src/handed.rs): the first window takes it. */
  readonly handed?: HandedFiles = isAlone(location.search) ? undefined : {
    listen: (told) => listen("handed", told),
    take: () => invoke<string[]>("take_handed"),
    openAnother: (path) => invoke("open_another", { path }),
  };

  shows(path: string | null): void {
    this.boxes.shows(path);
  }

  async chooseDocument(title = say("file.openDocument")): Promise<string | null> {
    // A document is one `.dkw` file. The file of the text of a folder (`document.md`) opens
    // the folder, and the main file of a Typst project (`.typ`) opens as source only.
    const filters = [
      fileFilter("file.document", "dkw"),
      folderFilter("file.documentFolder", "document.md"),
      fileFilter("file.typst", "typ"),
    ];
    return this.boxes.open({ title, filters });
  }

  async chooseFolder(): Promise<string | null> {
    // A native box shows files or folders, not both: a folder has a box of its own.
    return this.boxes.open({ title: say("file.openFolder"), directory: true });
  }

  async chooseImport(): Promise<string | null> {
    // The formats decker reads: the ending of the file tells which.
    return this.boxes.open({ title: say("file.import"), filters: [fileFilter("file.importable", "tex", "md", "typ", "docx")] });
  }

  async chooseWordFile(): Promise<string | null> {
    return this.boxes.open({ title: say("file.chooseWord"), filters: [fileFilter("file.word", "docx")] });
  }

  copy(text: string): Promise<void> {
    return writeText(text);
  }

  pasted(): Promise<string> {
    // The plugin refuses when the clipboard holds no text (a picture): nothing to paste.
    return readText().catch(() => "");
  }

  copyRich(text: string, html: string): Promise<void> {
    // The plugin writes the HTML in the form each system wants, and the text beside it.
    return writeHtml(html, text);
  }

  async pastedRich(): Promise<ClipboardContents> {
    // The plugin reads text and pictures but not HTML: the page's own clipboard is asked
    // for that, and may refuse (a web view without it): then there is no HTML.
    const text = await readText().catch(() => "");
    const web = await contentsNow(() => navigator.clipboard.read());
    const html = web?.html ?? "";
    // With no text and no HTML, a picture is asked of the plugin.
    const picture = web?.picture ?? (text === "" && html === "" ? await readImage().then(pngOf, () => null) : null);
    return { text, html, picture };
  }

  async chooseNewDocument(name?: string, title?: string): Promise<string | null> {
    // A document is one file: the ending is added when the person typed none, whatever the
    // system's box does.
    const filters = [fileFilter(DOCUMENT_FILE.words, DOCUMENT_FILE.extension)];
    const proposed = name ? `${name}.${DOCUMENT_FILE.extension}` : DOCUMENT_FILE.proposed;
    const path = await this.boxes.save(title ?? say("file.newDocument"), proposed, filters);
    return path ? withExtension(path, DOCUMENT_FILE.extension) : null;
  }

  async chooseNewFolder(name?: string): Promise<string | null> {
    // The name the person gives is that of the folder, which decker makes.
    return this.boxes.save(say("file.saveAsFolder"), name || say("file.untitled"));
  }

  async choosePicture(): Promise<string | null> {
    // The kinds of pictures the typesetter reads.
    const pictures = fileFilter("file.pictures", "png", "jpg", "jpeg", "gif", "webp", "svg", "pdf");
    return this.boxes.open({ title: say("file.choosePicture"), filters: [pictures] });
  }

  async choosePython(): Promise<string | null> {
    // No filter: the program has no ending but on Windows.
    return this.boxes.open({ title: say("python.title") });
  }

  async chooseLibrary(kind: LibraryKind): Promise<string | null> {
    return this.boxes.open({ title: say("file.chooseLibrary"), filters: [libraryFilter(kind)] });
  }

  async chooseTarget(proposed: string, title = exportTitle(proposed)): Promise<string | null> {
    // A file of a known format (PDF, Word) has its filter and its ending; a name without
    // one is that of a folder.
    const { filters, extension } = exportFilter(proposed);
    const path = await this.boxes.save(title, proposed, filters);
    return path && extension ? withExtension(path, extension) : path;
  }

  async openAddress(address: string): Promise<void> {
    // The Rust side opens it with the system's opener, web and mail addresses only.
    const reply = await this.call({ type: "OpenAddress", value: { address } });
    if (reply.type === "Failed") throw new Error(reply.value);
  }

  openExported(path: string, show: boolean): Promise<void> {
    return openWritten((call) => this.call(call), path, show);
  }
}
