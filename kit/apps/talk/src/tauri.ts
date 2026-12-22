// The backend inside the app: calls go through Tauri to the Rust side of decker Talk
// (src-tauri/src/lib.rs), and the presentation is chosen with the system's dialog.
//
// It is decker Stage's, without what Talk never asks (making, importing, saving
// presentations); those answer "nothing chosen".

import type { Backend, Listener } from "$ui/backend/backend";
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
import { audienceAddress, type Windows } from "./windows";
import { exportFilter, withExtension } from "$ui/backend/files";
import { inOrder } from "$ui/backend/ordered";
import { isReportCall, SLOW_CALL } from "$ui/diagnosis/calls";

/** The backend of the app's windows: Tauri's commands, events and the dialog to open. */
export class TauriBackend implements Backend {
  /**
   * `call` is the one command the Rust side has; the name of what is asked is inside the
   * message. Calls are sent one after the other (`inOrder`): Tauri would otherwise run
   * them at the same time, and keys typed quickly could arrive in the wrong order.
   */
  private readonly send = inOrder((call: Call) => invoke<Reply>("call", { call }), SLOW_CALL);

  call(call: Call): Promise<Reply> {
    // What reports problems gets through even when a call before it does not answer.
    return isReportCall(call) ? invoke<Reply>("call", { call }) : this.send(call);
  }

  listen(listener: Listener): () => void {
    // `listen` answers later with the function that stops it; until then, stopping
    // waits for it.
    const stop = listen<Push>("push", (event) => listener(event.payload));
    return () => void stop.then((unlisten) => unlisten());
  }

  startDocument(): Promise<string | null> {
    return invoke<string | null>("start_document");
  }

  async chooseDocument(): Promise<string | null> {
    // A presentation is one `.dks` file, or a PDF made elsewhere. The `presentation.toml` of
    // a folder opens the folder.
    const filters = [
      { name: "Presentation or PDF (*.dks, *.pdf)", extensions: ["dks", "pdf"] },
      { name: "PDF (*.pdf)", extensions: ["pdf"] },
      { name: "decker presentation (*.dks)", extensions: ["dks"] },
      { name: "Folder of a presentation (presentation.toml)", extensions: ["toml"] },
    ];
    return open({ multiple: false, filters });
  }

  async chooseFolder(): Promise<string | null> {
    return open({ multiple: false, directory: true, title: "Open a folder" });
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

  async chooseTarget(proposed: string): Promise<string | null> {
    // The file of the diagnostics is all Talk writes where the person says.
    const { filters, extension } = exportFilter(proposed);
    const path = await save({ defaultPath: proposed, filters });
    return path && extension ? withExtension(path, extension) : path;
  }
}

/** The audience's window in the app: a second window, full screen on the screen chosen for it. */
export class TauriWindows implements Windows {
  screens(): Promise<ScreenInfo[]> {
    return invoke<ScreenInfo[]>("screens").catch(() => []);
  }

  openAudience(session: SessionId, folder: string, screen: ScreenInfo | null): void {
    // The page of the app is `index.html`; the query says which session to follow.
    const address = `index.html${audienceAddress(session, folder).slice(location.pathname.length)}`;
    // The Rust side lets the windows read the files of `folder`, for the videos.
    void invoke("open_audience", { address, folder, x: screen?.x ?? null, y: screen?.y ?? null });
  }

  closeAudience(): void {
    void invoke("close_audience");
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
