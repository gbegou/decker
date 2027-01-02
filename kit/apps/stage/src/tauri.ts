// The backend inside the app: calls go through Tauri to the Rust side of decker Stage
// (kit/crates/decker/src/apps/stage.rs), and file dialogs are those of the system.
//
// It is decker Write's, but for the files it asks for: a presentation is a folder with
// a `presentation.toml`, and what is imported is a PowerPoint file.

import type { Backend, Listener } from "$ui/backend/backend";
import { openWritten } from "$ui/backend/written";
import type { Call } from "$ui/wire/Call";
import type { Push } from "$ui/wire/Push";
import type { Reply } from "$ui/wire/Reply";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { readImage, readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";
import { FileBoxes } from "$ui/backend/boxes";
import { pngOf } from "$ui/backend/clipboard";
import { exportFilter, exportTitle, fileFilter, folderFilter, PRESENTATION_FILE, withExtension } from "$ui/backend/files";
import { inPlace } from "$ui/backend/aside";
import { passDrops, refuseStrayDrops } from "$ui/backend/dropped";
import { Closing } from "$ui/backend/closing";
import type { HandedFiles } from "$ui/backend/handed";
import { Pushes } from "$ui/backend/pushes";
import { say } from "$ui/words/words";

/** The backend of the app's window: Tauri's commands, events and dialogs. */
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
    return invoke<string | null>("start_document");
  }

  onCloseAsked(ask: () => Promise<boolean>): () => void {
    return this.closing.listen(ask);
  }

  quit(): Promise<boolean> {
    return this.closing.quit();
  }

  /** What a Mac hands over while the app runs (kit/crates/decker/src/handed.rs). */
  readonly handed: HandedFiles = {
    listen: (told) => listen("handed", told),
    take: () => invoke<string[]>("take_handed"),
    openAnother: (path) => invoke("open_another", { path }),
  };

  shows(path: string | null): void {
    this.boxes.shows(path);
  }

  async chooseDocument(title = say("file.openPresentation")): Promise<string | null> {
    // A presentation is one `.dks` file. The `presentation.toml` of a folder opens the folder.
    const filters = [
      fileFilter("file.presentation", "dks"),
      folderFilter("file.presentationFolder", "presentation.toml"),
    ];
    return this.boxes.open({ title, filters });
  }

  async chooseFolder(): Promise<string | null> {
    // A native box shows files or folders, not both: a folder has a box of its own.
    return this.boxes.open({ title: say("file.openFolder"), directory: true });
  }

  async chooseImport(): Promise<string | null> {
    return this.boxes.open({ title: say("file.import"), filters: [fileFilter("file.powerPoint", "pptx", "pptm")] });
  }

  async chooseWordFile(): Promise<string | null> {
    // decker Stage merges no Word file; the dialog is there for the interface's sake.
    return this.boxes.open({ title: say("file.chooseWord"), filters: [fileFilter("file.word", "docx")] });
  }

  copy(text: string): Promise<void> {
    return writeText(text);
  }

  pasted(): Promise<string> {
    // The plugin refuses when the clipboard holds no text (a picture): nothing to paste.
    return readText().catch(() => "");
  }

  async pastedPicture(): Promise<Blob | null> {
    // The plugin gives the pixels; it refuses when the clipboard holds no picture.
    return readImage().then(pngOf, () => null);
  }

  async chooseNewDocument(name?: string, title?: string): Promise<string | null> {
    // A presentation is one file: the ending is added when the person typed none, whatever
    // the system's box does.
    const kind = PRESENTATION_FILE;
    const filters = [fileFilter(kind.words, kind.extension)];
    const proposed = name ? `${name}.${kind.extension}` : kind.proposed;
    const path = await this.boxes.save(title ?? say("file.newPresentation"), proposed, filters);
    return path ? withExtension(path, kind.extension) : null;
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

  async chooseVideo(): Promise<string | null> {
    // The kinds of videos a window plays, and animated pictures.
    return this.boxes.open({ title: say("file.chooseVideo"), filters: [fileFilter("file.videos", "mp4", "webm", "ogv", "mov", "gif")] });
  }

  async choosePresentation(): Promise<string | null> {
    // One filter with all of them first: the person need not know which kind they look for.
    const kinds = [
      fileFilter("file.presentation", "dks"),
      fileFilter("file.layouts", "dkl"),
      fileFilter("file.powerPoint", "pptx"),
      folderFilter("file.presentationFolder", "presentation.toml"),
    ];
    const all = fileFilter("file.reusable", "dks", "dkl", "pptx");
    return this.boxes.open({ title: say("file.choosePresentation"), filters: [all, ...kinds] });
  }

  async chooseTarget(proposed: string, title = exportTitle(proposed)): Promise<string | null> {
    // A file of a known format (PDF, PowerPoint) has its filter and its ending.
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
