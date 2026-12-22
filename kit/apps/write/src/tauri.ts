// The backend inside the app: calls go through Tauri to the Rust side of decker Write
// (src-tauri/src/lib.rs), and file dialogs are those of the system.

import type { Backend, ClipboardContents, Listener } from "$ui/backend/backend";
import { contentsOf, pngOf } from "$ui/backend/clipboard";
import type { Call } from "$ui/wire/Call";
import type { MasterKind } from "$ui/wire/MasterKind";
import type { Push } from "$ui/wire/Push";
import type { Reply } from "$ui/wire/Reply";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { readImage, readText, writeHtml, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";
import { inOrder } from "$ui/backend/ordered";
import { isReportCall, SLOW_CALL } from "$ui/diagnosis/calls";
import { DOCUMENT_FILE, exportFilter, withExtension } from "$ui/backend/files";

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
    // A document is one `.dkw` file. The file of the text of a folder (`document.md`) opens
    // the folder, and the main file of a Typst project (`.typ`) opens as source only.
    const filters = [
      { name: "decker document (*.dkw)", extensions: ["dkw"] },
      { name: "Folder of a document (document.md)", extensions: ["md"] },
      { name: "Typst project", extensions: ["typ"] },
    ];
    return open({ multiple: false, filters });
  }

  async chooseFolder(): Promise<string | null> {
    // A native box shows files or folders, not both: a folder has a box of its own.
    return open({ multiple: false, directory: true, title: "Open a folder" });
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

  copyRich(text: string, html: string): Promise<void> {
    // The plugin writes the HTML in the form each system wants, and the text beside it.
    return writeHtml(html, text);
  }

  async pastedRich(): Promise<ClipboardContents> {
    // The plugin reads text and pictures but not HTML: the page's own clipboard is asked
    // for that, and may refuse (a web view without it): then there is no HTML.
    const text = await readText().catch(() => "");
    const items = await navigator.clipboard.read().catch(() => null);
    const web = items ? await contentsOf(items).catch(() => null) : null;
    const html = web?.html ?? "";
    // With no text and no HTML, a picture is asked of the plugin.
    const picture = web?.picture ?? (text === "" && html === "" ? await readImage().then(pngOf, () => null) : null);
    return { text, html, picture };
  }

  async chooseNewDocument(): Promise<string | null> {
    // A document is one file: the ending is added when the person typed none, whatever the
    // system's box does.
    const filters = [{ name: `${DOCUMENT_FILE.label} (*.${DOCUMENT_FILE.extension})`, extensions: [DOCUMENT_FILE.extension] }];
    const path = await save({ title: "New document", defaultPath: DOCUMENT_FILE.proposed, filters });
    return path ? withExtension(path, DOCUMENT_FILE.extension) : null;
  }

  async chooseNewFolder(): Promise<string | null> {
    // The name the person gives is that of the folder, which decker makes.
    return save({ title: "Save as a folder", defaultPath: "Untitled" });
  }

  async choosePicture(): Promise<string | null> {
    // The kinds of pictures the typesetter reads.
    const extensions = ["png", "jpg", "jpeg", "gif", "webp", "svg", "pdf"];
    return open({ multiple: false, filters: [{ name: "Pictures", extensions }] });
  }

  async chooseLibrary(kind: MasterKind): Promise<string | null> {
    const filter =
      kind === "Notations"
        ? { name: "Notations library", extensions: ["toml"] }
        : { name: "BibTeX library", extensions: ["bib"] };
    return open({ multiple: false, filters: [filter] });
  }

  async chooseTarget(proposed: string): Promise<string | null> {
    // A file of a known format (PDF, Word) has its filter and its ending; a name without
    // one is that of a folder.
    const { filters, extension } = exportFilter(proposed);
    const path = await save({ defaultPath: proposed, filters });
    return path && extension ? withExtension(path, extension) : path;
  }

  async openAddress(address: string): Promise<void> {
    // The Rust side opens it with the system's opener, web and mail addresses only.
    const reply = await this.call({ type: "OpenAddress", value: { address } });
    if (reply.type === "Failed") throw new Error(reply.value);
  }
}
