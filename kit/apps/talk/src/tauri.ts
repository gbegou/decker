// The backend inside the app: calls go through Tauri to the Rust side of decker Talk
// (kit/crates/decker/src/apps/talk.rs), and the presentation is chosen with the system's dialog.
//
// It is decker Stage's, without what Talk never asks (making, importing, saving
// presentations); those answer "nothing chosen".

import type { Backend, Listener } from "$ui/backend/backend";
import { openWritten } from "$ui/backend/written";
import type { Call } from "$ui/wire/Call";
import type { Push } from "$ui/wire/Push";
import type { Reply } from "$ui/wire/Reply";
import type { SessionId } from "$ui/wire/SessionId";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { ScreenInfo } from "$ui/talk/screens";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";
import { FileBoxes } from "$ui/backend/boxes";
import { audienceAddress, type Windows } from "./windows";
import { exportFilter, exportTitle, fileFilter, folderFilter, withExtension } from "$ui/backend/files";
import { inPlace } from "$ui/backend/aside";
import type { HandedFiles } from "$ui/backend/handed";
import { Pushes } from "$ui/backend/pushes";
import { say } from "$ui/words/words";

/** The backend of the app's windows: Tauri's commands, events and the dialog to open. */
export class TauriBackend implements Backend {
  /** The boxes that ask for a file (`backend/boxes.ts`). */
  private readonly boxes = new FileBoxes({ open, save });

  /** What the host pushes, heard once for the whole window (`backend/pushes.ts`). */
  private readonly pushes = new Pushes((hear) => listen<Push>("push", (event) => hear(event.payload)));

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
    // A presentation is one `.dks` file, or a PDF made elsewhere. The `presentation.toml` of
    // a folder opens the folder.
    const filters = [
      fileFilter("file.presentable", "dks", "pdf"),
      fileFilter("file.pdf", "pdf"),
      fileFilter("file.presentation", "dks"),
      folderFilter("file.presentationFolder", "presentation.toml"),
    ];
    return this.boxes.open({ title, filters });
  }

  async chooseFolder(): Promise<string | null> {
    return this.boxes.open({ title: say("file.openFolder"), directory: true });
  }

  async chooseNewFolder(): Promise<string | null> {
    return null;
  }

  async chooseImport(): Promise<string | null> {
    return null;
  }

  async chooseWordFile(): Promise<string | null> {
    return null;
  }

  copy(text: string): Promise<void> {
    return writeText(text);
  }

  async pasted(): Promise<string> {
    // Nothing is pasted in Talk: the clipboard is only written, with the diagnostics.
    return "";
  }

  async chooseNewDocument(): Promise<string | null> {
    return null;
  }

  async choosePicture(): Promise<string | null> {
    return null;
  }

  async chooseTarget(proposed: string, title = exportTitle(proposed)): Promise<string | null> {
    // The file of the diagnostics is all Talk writes where the person says.
    const { filters, extension } = exportFilter(proposed);
    const path = await this.boxes.save(title, proposed, filters);
    return path && extension ? withExtension(path, extension) : path;
  }

  openExported(path: string, show: boolean): Promise<void> {
    return openWritten((call) => this.call(call), path, show);
  }
}

/** The audience's window in the app: a second window, full screen on the screen chosen for it. */
export class TauriWindows implements Windows {
  screens(): Promise<ScreenInfo[]> {
    return invoke<ScreenInfo[]>("screens").catch(() => []);
  }

  openAudience(session: SessionId, folder: string, screen: ScreenInfo | null): void {
    // The page is the one of the app; the query says which session to follow.
    const query = audienceAddress(session, folder).slice(location.pathname.length + 1);
    // The Rust side lets the windows read the files of `folder`, for the videos.
    void invoke("open_audience", { query, folder, x: screen?.x ?? null, y: screen?.y ?? null });
  }

  closeAudience(): void {
    void invoke("close_audience");
  }

  closeThisAudience(): void {
    this.closeAudience();
  }

  placePresenter(screen: ScreenInfo, full: boolean): void {
    void invoke("place_presenter", { x: screen.x, y: screen.y, full });
  }

  fileAddress(_session: SessionId, folder: string, source: string): string | null {
    // The asset protocol of Tauri serves the files of the computer to the page
    // (`assetProtocol` in tauri.conf.json), from the folder given to `open_audience` only.
    return convertFileSrc(`${folder}/${source}`);
  }

  onDrop(listener: (path: string) => void): () => void {
    // Tauri gives the paths of the files dropped on the window (a page in a web view is not
    // told them).
    const stop = getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "drop") event.payload.paths.slice(0, 1).forEach(listener);
    });
    return () => void stop.then((unlisten) => unlisten());
  }

  finish(): void {
    void invoke("finish");
  }
}

/** What decker Stage asked Talk to present, when Stage started it (`--follow`, `--from`); `null` otherwise. */
export function startFollowing(): Promise<{ session: number; slide: number | null } | null> {
  return invoke("start_following");
}
