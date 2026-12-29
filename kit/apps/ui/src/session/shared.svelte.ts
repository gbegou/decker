// What a document and a presentation have in common beyond the file itself (`openFile.svelte.ts`):
// their notations and the person's library, which the panel of the notations shows, and the other
// windows of the same session, where that panel can be (see `panels/panels.ts`).
//
// The fields marked `$state` are Svelte "runes": a component that reads one is drawn again
// when it changes. That is why this file is called `.svelte.ts`.

import { CallFailed } from "../backend/backend";
import type { Event } from "../wire/Event";
import type { LibraryChanged } from "../wire/LibraryChanged";
import type { LibraryKind } from "../wire/LibraryKind";
import type { MacroReview } from "../wire/MacroReview";
import type { NotationChange } from "../wire/NotationChange";
import type { NotationLibraryChange } from "../wire/NotationLibraryChange";
import type { NotationLibraryView } from "../wire/NotationLibraryView";
import type { Notations } from "../wire/Notations";
import type { NotationsChanged } from "../wire/NotationsChanged";
import type { Text } from "../wire/Text";
import type { UsePlace } from "../wire/UsePlace";
import type { WindowRequest } from "../wire/WindowRequest";
import { OpenFile } from "./openFile.svelte";

/** An open document or presentation, with its notations and its other windows. */
export abstract class SharedFile extends OpenFile {
  /** Whether the session was closed (by the window that opened it): see `follow` in `follow.ts`. */
  closed = $state(false);
  /** Grows when the person's library changed elsewhere: a manager that shows it asks again. */
  libraryRevision = $state(0);

  /** Who wants to hear what another window asks of this one: see `onWindowRequest`. */
  private requestListeners = new Set<(request: WindowRequest) => void>();

  /** Puts a formula or an acronym where the person types. */
  abstract putInline(content: Text): void;

  /** Shows a place where a notation is used. */
  abstract goToUse(at: UsePlace): void;

  /**
   * Asks the other windows of this document for something (show the selection, put a panel
   * back). The session passes it on, after the edits sent before it.
   */
  tell(request: WindowRequest): void {
    this.ask({ type: "Tell", value: { session: this.session, request } });
  }

  /** Calls a function with each request another window makes of this one. Gives the way to stop. */
  onWindowRequest(listener: (request: WindowRequest) => void): () => void {
    this.requestListeners.add(listener);
    return () => this.requestListeners.delete(listener);
  }

  /** Asks the person for a library file; `null` when they change their mind or this backend cannot ask. */
  async chooseLibrary(kind: LibraryKind): Promise<string | null> {
    return (await this.backend.chooseLibrary?.(kind)) ?? null;
  }

  /**
   * Sets a library file (the `.bib` library or the notations file), or clears the setting
   * with `null`; the session reads it. Throws `CallFailed` with the reason.
   */
  async setLibrary(kind: LibraryKind, path: string | null): Promise<void> {
    const reply = await this.backend.call({ type: "ChooseLibrary", value: { session: this.session, kind, path } });
    if (reply.type !== "LibraryChanged") throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The person's notation library, as summaries; `reload` reads its file again. */
  async notationLibrary(reload = false): Promise<NotationLibraryView | null> {
    const reply = await this.backend.call({ type: "NotationLibrary", value: { session: this.session, reload } });
    return reply.type === "NotationLibrary" ? reply.value : null;
  }

  /**
   * Sends entries of the file to the notation library (not a step of undo). Throws
   * `CallFailed` with the reason when it cannot be done.
   */
  async changeNotationLibrary(change: NotationLibraryChange): Promise<LibraryChanged> {
    this.flush();
    const reply = await this.backend.call({ type: "ChangeNotationLibrary", value: { session: this.session, change } });
    if (reply.type === "LibraryChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The notations and acronyms, with where each is used; `null` when they cannot be read. */
  async notations(): Promise<Notations | null> {
    const reply = await this.backend.call({ type: "Notations", value: { session: this.session } });
    return reply.type === "Notations" ? reply.value : null;
  }

  /**
   * Adds, changes, renames, deletes, duplicates, moves or imports notations (one step of
   * undo). A new name changes the formulas and the text that use the old one. Throws
   * `CallFailed` with the reason when it cannot be done.
   */
  async changeNotations(change: NotationChange): Promise<NotationsChanged> {
    this.flush();
    const reply = await this.backend.call({ type: "ChangeNotations", value: { session: this.session, change } });
    if (reply.type === "NotationsChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** Reads the macros and acronyms of a LaTeX preamble: what accepting each would do. */
  async readPreamble(text: string): Promise<MacroReview[]> {
    const reply = await this.backend.call({ type: "ReadPreamble", value: { session: this.session, text } });
    if (reply.type === "PreambleRead") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  protected override receive(event: Event): void {
    switch (event.type) {
      case "Window":
        this.requestListeners.forEach((listen) => listen(event.value));
        break;
      case "Closed":
        this.closed = true;
        break;
      case "Library":
        this.libraryRevision += 1;
        break;
      default:
        super.receive(event);
    }
  }
}
