// The backend inside the app: calls go through Tauri to the Rust side of decker Library
// (src-tauri/src/lib.rs), and file dialogs are those of the system.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { Listener } from "$ui/backend/backend";
import { inPlace } from "$ui/backend/aside";
import { exportFilter, withExtension } from "$ui/backend/files";
import { Pushes } from "$ui/backend/pushes";
import type { Call } from "$ui/wire/Call";
import type { MasterKind } from "$ui/wire/MasterKind";
import type { Push } from "$ui/wire/Push";
import type { Reply } from "$ui/wire/Reply";
import { NEW_FILE, type Asked, type Dropped, type LibraryBackend } from "./backend";

/** The filters of the boxes that ask for a library. */
const LIBRARY_FILTERS = {
  Bibliography: { name: "BibTeX (*.bib)", extensions: ["bib"] },
  Notations: { name: "decker notations (*.toml)", extensions: ["toml"] },
};

export class TauriBackend implements LibraryBackend {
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

  showing(kind: MasterKind, path: string): void {
    void invoke("showing", { kind, path });
  }

  onAsked(listener: (from: string | null) => void): () => void {
    const stop = getCurrentWindow().listen<string | null>("asked", (event) => listener(event.payload));
    return () => void stop.then((end) => end());
  }

  onDrop(listener: (files: Dropped[]) => void, over: (held: boolean) => void): () => void {
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "enter") over(true);
      else if (payload.type === "leave") over(false);
      else if (payload.type === "drop") {
        over(false);
        listener(payload.paths);
      }
    });
    return () => void stop.then((end) => end());
  }

  async startDocument(): Promise<string | null> {
    return null;
  }

  async choosePapers(): Promise<string[]> {
    return (await open({ multiple: true, filters: [{ name: "PDF, BibTeX, RIS", extensions: ["pdf", "bib", "ris", "txt", "json"] }] })) ?? [];
  }

  async choosePdf(): Promise<string | null> {
    return open({ multiple: false, filters: [{ name: "PDF (*.pdf)", extensions: ["pdf"] }] });
  }

  async chooseLibrary(kind: MasterKind): Promise<string | null> {
    return open({ multiple: false, filters: [LIBRARY_FILTERS[kind]] });
  }

  async chooseAnyLibrary(): Promise<string | null> {
    return open({ multiple: false, filters: [{ name: "Libraries (*.bib, *.toml)", extensions: ["bib", "toml"] }] });
  }

  async chooseNewLibrary(kind: MasterKind): Promise<string | null> {
    const path = await save({ title: "New library", defaultPath: NEW_FILE[kind], filters: [LIBRARY_FILTERS[kind]] });
    return path ? withExtension(path, LIBRARY_FILTERS[kind].extensions[0] ?? "bib") : null;
  }

  async chooseCiting(): Promise<string | null> {
    return open({ multiple: false, filters: [{ name: "decker files (*.dkw, *.dks)", extensions: ["dkw", "dks", "md"] }] });
  }

  async chooseDocument(): Promise<string | null> {
    return this.chooseAnyLibrary();
  }

  async chooseFolder(): Promise<string | null> {
    return open({ multiple: false, directory: true });
  }

  chooseImport(): Promise<string | null> {
    return this.choosePdf();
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

  async chooseTarget(proposed: string): Promise<string | null> {
    // A file of a known format has its filter and its ending.
    const { filters, extension } = exportFilter(proposed);
    const path = await save({ defaultPath: proposed, filters });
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

  closeSelf(): void {
    void getCurrentWindow().close();
  }
}
