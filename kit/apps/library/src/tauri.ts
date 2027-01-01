// The backend inside the app: calls go through Tauri to the Rust side of decker Library
// (kit/crates/decker/src/apps/library.rs), and file dialogs are those of the system.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";
import { FileBoxes } from "$ui/backend/boxes";
import type { Listener } from "$ui/backend/backend";
import { inPlace } from "$ui/backend/aside";
import { exportFilter, exportTitle, fileFilter, libraryFilter, withExtension } from "$ui/backend/files";
import { Pushes } from "$ui/backend/pushes";
import { PICTURE_ENDINGS } from "$ui/slides/pictures";
import { showLibrary } from "$ui/library/open.svelte";
import { openWritten } from "$ui/backend/written";
import type { Call } from "$ui/wire/Call";
import type { LibraryKind } from "$ui/wire/LibraryKind";
import type { Push } from "$ui/wire/Push";
import type { Reply } from "$ui/wire/Reply";
import type { Asked, Dropped, LibraryBackend, Point } from "./backend";
import { say } from "$ui/words/words";
import { KINDS, newPath } from "$ui/library/kinds";

export class TauriBackend implements LibraryBackend {
  /** The boxes that ask for a file (`backend/boxes.ts`). */
  private readonly boxes = new FileBoxes({ open, save });

  /** What the host pushes, heard once for the whole window (`backend/pushes.ts`). */
  private readonly pushes = new Pushes((hear) => listen<Push>("push", (event) => hear(event.payload)));

  /** Sends the calls in order (see decker Write's `tauri.ts`). */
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

  asked(): Promise<Asked | null> {
    return invoke<Asked | null>("asked");
  }

  showing(kind: LibraryKind, path: string): void {
    this.boxes.shows(path);
    void invoke("showing", { kind, path });
  }

  onAsked(listener: (from: string | null) => void): () => void {
    const stop = getCurrentWindow().listen<string | null>("asked", (event) => listener(event.payload));
    return () => void stop.then((end) => end());
  }

  onDrop(listener: (files: Dropped[], at: Point) => void, over: (at: Point | null) => void): () => void {
    // Windows counts the dots of the screen; a Mac and Linux give the pixels of the page, though Tauri calls them physical.
    const dots = /Windows/.test(navigator.userAgent) ? window.devicePixelRatio : 1;
    const inPage = ({ x, y }: Point): Point => ({ x: x / dots, y: y / dots });
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "leave") over(null);
      else if (payload.type === "drop") {
        over(null);
        listener(payload.paths, inPage(payload.position));
      } else over(inPage(payload.position));
    });
    return () => void stop.then((end) => end());
  }

  async startDocument(): Promise<string | null> {
    return null;
  }

  async choosePapers(): Promise<string[]> {
    return this.boxes.openSeveral({ title: say("file.addPapers"), filters: [fileFilter("file.papers", "pdf", "bib", "ris", "txt", "json")] });
  }

  async chooseFiles(): Promise<string[]> {
    return this.boxes.openSeveral({ title: say("file.attach") });
  }

  async choosePictures(): Promise<string[]> {
    return this.boxes.openSeveral({ title: say("file.addPictures"), filters: [fileFilter("file.pictures", ...PICTURE_ENDINGS)] });
  }

  async chooseFile(): Promise<string | null> {
    return this.boxes.open({ title: say("file.attach") });
  }

  async chooseLibrary(kind: LibraryKind): Promise<string | null> {
    return this.boxes.open({ title: say("file.chooseLibrary"), filters: [libraryFilter(kind)] });
  }

  async chooseAnyLibrary(): Promise<string | null> {
    return this.boxes.open({ title: say("file.chooseLibrary"), filters: [fileFilter("file.libraries", "bib", "toml")] });
  }

  async chooseNewLibrary(kind: LibraryKind): Promise<string | null> {
    const path = await this.boxes.save(say("file.newLibrary"), KINDS[kind].newFile, kind === "Pictures" ? undefined : [libraryFilter(kind)]);
    return path ? newPath(kind, path) : null;
  }

  async chooseCiting(): Promise<string | null> {
    return this.boxes.open({ title: say("file.chooseCiting"), filters: [fileFilter("file.deckerFiles", "dkw", "dks", "md")] });
  }

  async chooseDocument(): Promise<string | null> {
    return this.chooseAnyLibrary();
  }

  async chooseFolder(): Promise<string | null> {
    return this.boxes.open({ title: say("file.chooseFolder"), directory: true });
  }

  chooseImport(): Promise<string | null> {
    return this.chooseFile();
  }

  async chooseWordFile(): Promise<string | null> {
    return null;
  }

  async chooseNewDocument(): Promise<string | null> {
    return null;
  }

  async chooseNewFolder(): Promise<string | null> {
    return null;
  }

  async choosePicture(): Promise<string | null> {
    return null;
  }

  async chooseTarget(proposed: string, title = exportTitle(proposed)): Promise<string | null> {
    // A file of a known format has its filter and its ending.
    const { filters, extension } = exportFilter(proposed);
    const path = await this.boxes.save(title, proposed, filters);
    return path && extension ? withExtension(path, extension) : path;
  }

  copy(text: string): Promise<void> {
    return writeText(text);
  }

  pasted(): Promise<string> {
    // The plugin refuses when the clipboard holds no text: nothing to paste.
    return readText().catch(() => "");
  }

  async openAddress(address: string): Promise<void> {
    const reply = await this.call({ type: "OpenAddress", value: { address } });
    if (reply.type === "Failed") throw new Error(reply.value);
  }

  showLibrary(kind: LibraryKind, path: string | null): Promise<void> {
    return showLibrary(this, kind, null, path);
  }

  closeSelf(): void {
    void getCurrentWindow().close();
  }

  openExported(path: string, show: boolean): Promise<void> {
    return openWritten((call) => this.call(call), path, show);
  }
}
