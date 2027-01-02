// How decker Talk places its windows, wherever it runs.
//
// The audience's page is this page with `?audience=<session>` in its address: it
// follows that session, which the presenter's window opened (see Audience.svelte).
// Inside the app it is a second window, full screen on the screen chosen for the audience
// (tauri.ts); in a browser, a second tab, which knows no screens.

import { mediaAddress } from "$ui/slides/present";
import type { ScreenInfo } from "$ui/talk/screens";
import type { SessionId } from "$ui/wire/SessionId";

/** What decker Talk asks of where it runs, besides the calls. */
export interface Windows {
  /** The screens of the computer; none in a browser, which cannot tell. */
  screens(): Promise<ScreenInfo[]>;
  /**
   * Opens the audience's window, which follows a session; `folder` is the presentation's.
   * It fills `screen` when one is given.
   */
  openAudience(session: SessionId, folder: string, screen: ScreenInfo | null): void;
  /** Closes the audience's window, if this window opened one. */
  closeAudience(): void;
  /** Closes the audience's window from itself, when the talk it shows is gone. */
  closeThisAudience(): void;
  /** Puts the presenter's window on a screen: filling it, or as an ordinary window there. */
  placePresenter(screen: ScreenInfo, full: boolean): void;
  /**
   * The address a file of the presentation (a video) plays from; `null` when it cannot.
   * `source` is its path inside the folder, as the presentation writes it.
   */
  fileAddress(session: SessionId, folder: string, source: string): string | null;
  /** Hears the files dropped on the window, by their paths. Gives what stops it. */
  onDrop(listener: (path: string) => void): () => void;
  /** The talk given for decker Stage is over: the app ends (in a browser, the tab closes). */
  finish(): void;
}

/** The address of the audience's page for a session: this page, with the session to follow. */
export function audienceAddress(session: SessionId, folder: string): string {
  const query = new URLSearchParams(location.search);
  for (const name of ["open", "follow", "from", "screens"]) query.delete(name);
  query.set("audience", String(session));
  query.set("folder", folder);
  return `${location.pathname}?${query.toString()}`;
}

/**
 * The path of a file dropped from the file manager on a browser's page: the browser gives
 * no path, but the file manager writes the file's address (`file:///…`) beside it.
 */
export function droppedPath(transfer: DataTransfer | null): string | null {
  const text = transfer?.getData("text/uri-list") || transfer?.getData("text/plain") || "";
  const address = text.split(/\r?\n/).find((line) => line.startsWith("file://"));
  if (!address) return null;
  try {
    return decodeURIComponent(new URL(address).pathname);
  } catch {
    return null;
  }
}

/** The audience's window in a browser: a second tab, opened by the person's click. */
export class BrowserWindows implements Windows {
  /** The tab opened, to close it at the end. */
  private opened: WindowProxy | null = null;

  /** `port` is that of `decker serve`, which also serves the presentation's files. */
  constructor(private readonly port: string) {
    // The audience's tab goes with the presenter's: it would show a slide nobody can change.
    window.addEventListener("pagehide", () => this.closeAudience());
  }

  /**
   * None: a browser cannot tell. With `?screens=1` in the address of the page it says it has
   * one, as the app does on a laptop with no projector: that is how the tests see that mode.
   */
  async screens(): Promise<ScreenInfo[]> {
    if (new URLSearchParams(location.search).get("screens") !== "1") return [];
    return [{ name: "the only one", x: 0, y: 0, width: screen.width, height: screen.height, primary: true }];
  }

  openAudience(session: SessionId, folder: string): void {
    this.opened = window.open(audienceAddress(session, folder), "decker-talk-audience");
  }

  closeAudience(): void {
    this.opened?.close();
    this.opened = null;
  }

  closeThisAudience(): void {
    window.close();
  }

  placePresenter(): void {}

  fileAddress(session: SessionId, _folder: string, source: string): string | null {
    return mediaAddress(this.port, session, source);
  }

  onDrop(listener: (path: string) => void): () => void {
    const over = (event: DragEvent) => event.preventDefault();
    const drop = (event: DragEvent) => {
      event.preventDefault();
      const path = droppedPath(event.dataTransfer);
      if (path) listener(path);
    };
    window.addEventListener("dragover", over);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragover", over);
      window.removeEventListener("drop", drop);
    };
  }

  finish(): void {
    window.close();
  }
}
