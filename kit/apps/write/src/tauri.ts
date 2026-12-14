// The backend inside the app: calls go through Tauri to the Rust side of decker Write
// (src-tauri/src/lib.rs), and file dialogs are those of the system.

import type { Backend, Listener } from "$ui/backend/backend";
import type { Call } from "$ui/wire/Call";
import type { Push } from "$ui/wire/Push";
import type { Reply } from "$ui/wire/Reply";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";

export class TauriBackend implements Backend {
  call(call: Call): Promise<Reply> {
    // `call` is the one command the Rust side has; the name of what is asked is
    // inside the message.
    return invoke<Reply>("call", { call });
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
    // A document is a folder with a `document.md` in it: the person picks that file.
    // The main file of a Typst project (`.typ`) opens as source only.
    const filters = [
      { name: "decker document", extensions: ["md"] },
      { name: "Typst project", extensions: ["typ"] },
    ];
    return open({ multiple: false, filters });
  }

  async chooseImport(): Promise<string | null> {
    // The formats decker reads: the ending of the file tells which.
    const extensions = ["tex", "md", "typ", "docx"];
    return open({ multiple: false, filters: [{ name: "LaTeX, Markdown, Typst, Word", extensions }] });
  }

  async chooseWordFile(): Promise<string | null> {
    return open({ multiple: false, filters: [{ name: "Word", extensions: ["docx"] }] });
  }

  copy(text: string): Promise<void> {
    return writeText(text);
  }

  pasted(): Promise<string> {
    // The plugin refuses when the clipboard holds no text (a picture): nothing to paste.
    return readText().catch(() => "");
  }

  async chooseNewDocument(): Promise<string | null> {
    // A document is a folder: the name the person gives is that of the folder, which
    // decker makes.
    return save({ title: "New document", defaultPath: "Untitled" });
  }

  async choosePicture(): Promise<string | null> {
    // The kinds of pictures the typesetter reads.
    const extensions = ["png", "jpg", "jpeg", "gif", "webp", "svg", "pdf"];
    return open({ multiple: false, filters: [{ name: "Pictures", extensions }] });
  }

  async chooseTarget(proposed: string): Promise<string | null> {
    return save({ defaultPath: proposed });
  }

  async openAddress(address: string): Promise<void> {
    // The Rust side opens it with the system's opener, web and mail addresses only.
    const reply = await this.call({ type: "OpenAddress", value: { address } });
    if (reply.type === "Failed") throw new Error(reply.value);
  }
}
