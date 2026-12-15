// The backend inside the app: calls go through Tauri to the Rust side of decker Stage
// (src-tauri/src/lib.rs), and file dialogs are those of the system.
//
// It is decker Write's, but for the files it asks for: a presentation is a folder with
// a `presentation.toml`, and what is imported is a PowerPoint file.

import type { Backend, Listener } from "$ui/backend/backend";
import type { Call } from "$ui/wire/Call";
import type { Push } from "$ui/wire/Push";
import type { Reply } from "$ui/wire/Reply";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { readImage, readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";
import { pngOf } from "$ui/backend/clipboard";
import { inOrder } from "$ui/backend/ordered";

/** The backend of the app's window: Tauri's commands, events and dialogs. */
export class TauriBackend implements Backend {
  /**
   * `call` is the one command the Rust side has; the name of what is asked is inside the
   * message. Calls are sent one after the other (`inOrder`): Tauri would otherwise run
   * them at the same time, and keys typed quickly could arrive in the wrong order.
   */
  private readonly send = inOrder((call: Call) => invoke<Reply>("call", { call }));

  call(call: Call): Promise<Reply> {
    return this.send(call);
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
    // A presentation is a folder with a `presentation.toml` in it: the person picks that file.
    return open({ multiple: false, filters: [{ name: "decker presentation", extensions: ["toml"] }] });
  }

  async chooseImport(): Promise<string | null> {
    return open({ multiple: false, filters: [{ name: "PowerPoint", extensions: ["pptx"] }] });
  }

  async chooseWordFile(): Promise<string | null> {
    // decker Stage merges no Word file; the dialog is there for the interface's sake.
    return open({ multiple: false, filters: [{ name: "Word", extensions: ["docx"] }] });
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

  async chooseNewDocument(): Promise<string | null> {
    // A presentation is a folder: the name the person gives is that of the folder,
    // which decker makes.
    return save({ title: "New presentation", defaultPath: "Untitled" });
  }

  async choosePicture(): Promise<string | null> {
    // The kinds of pictures the typesetter reads.
    const extensions = ["png", "jpg", "jpeg", "gif", "webp", "svg", "pdf"];
    return open({ multiple: false, filters: [{ name: "Pictures", extensions }] });
  }

  async chooseTarget(proposed: string): Promise<string | null> {
    return save({ defaultPath: proposed });
  }
}
