// How decker Talk opens the audience's window, wherever it runs.
//
// The audience's page is this page with `?audience=<session>` in its address: it
// follows that session, which the presenter's window opened (see Audience.svelte).
// Inside the app it is a second window (tauri.ts); in a browser, a second tab.

import { mediaAddress } from "$ui/slides/present";
import type { SessionId } from "$ui/wire/SessionId";

/** What decker Talk asks of where it runs, besides the calls. */
export interface Windows {
  /** Opens the audience's window, which follows a session; `folder` is the presentation's. */
  openAudience(session: SessionId, folder: string): void;
  /** Closes the audience's window, if this window opened one. */
  closeAudience(): void;
  /**
   * The address a file of the presentation (a video) plays from; `null` when it cannot.
   * `source` is its path inside the folder, as the presentation writes it.
   */
  fileAddress(session: SessionId, folder: string, source: string): string | null;
}

/** The address of the audience's page for a session: this page, with the session to follow. */
export function audienceAddress(session: SessionId, folder: string): string {
  const query = new URLSearchParams(location.search);
  query.delete("open");
  query.set("audience", String(session));
  query.set("folder", folder);
  return `${location.pathname}?${query.toString()}`;
}

/** The audience's window in a browser: a second tab, opened by the person's click. */
export class BrowserWindows implements Windows {
  /** The tab opened, to close it at the end. */
  private opened: WindowProxy | null = null;

  /** `port` is that of `decker serve`, which also serves the presentation's files. */
  constructor(private readonly port: string) {}

  openAudience(session: SessionId, folder: string): void {
    this.opened = window.open(audienceAddress(session, folder), "decker-talk-audience");
  }

  closeAudience(): void {
    this.opened?.close();
    this.opened = null;
  }

  fileAddress(session: SessionId, _folder: string, source: string): string | null {
    return mediaAddress(this.port, session, source);
  }
}
