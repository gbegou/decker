// The backend inside the app: calls go through Tauri to the Rust side of decker Talk
// (src-tauri/src/lib.rs), and the presentation is chosen with the system's dialog.
//
// It is decker Stage's, without what Talk never asks (making, importing, saving
// files); those answer "nothing chosen".

import type { Backend, Listener } from "$ui/backend/backend";
import type { Call } from "$ui/wire/Call";
import type { Push } from "$ui/wire/Push";
import type { Reply } from "$ui/wire/Reply";
import type { SessionId } from "$ui/wire/SessionId";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { audienceAddress, type Windows } from "./windows";
import { inOrder } from "$ui/backend/ordered";
import { isReportCall, SLOW_CALL } from "$ui/backend/report";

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
    // A presentation is one `.dks` file. The `presentation.toml` of a folder opens the folder.
    const filters = [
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

  async copy(): Promise<void> {}

  async pasted(): Promise<string> {
    return "";
  }

  async chooseNewDocument(): Promise<string | null> {
    return null;
  }

  async choosePicture(): Promise<string | null> {
    return null;
  }

  async chooseTarget(): Promise<string | null> {
    return null;
  }
}

/** The audience's window in the app: a second window, on the second screen when there is one. */
export class TauriWindows implements Windows {
  openAudience(session: SessionId, folder: string): void {
    // The page of the app is `index.html`; the query says which session to follow.
    const address = `index.html${audienceAddress(session, folder).slice(location.pathname.length)}`;
    // The Rust side lets the windows read the files of `folder`, for the videos.
    void invoke("open_audience", { address, folder });
  }

  closeAudience(): void {
    void invoke("close_audience");
  }

  fileAddress(_session: SessionId, folder: string, source: string): string | null {
    // The asset protocol of Tauri serves the files of the computer to the page
    // (`assetProtocol` in tauri.conf.json), from the folder given to `open_audience` only.
    return convertFileSrc(`${folder}/${source}`);
  }
}
