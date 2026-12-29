// A second window on a session another window of the app opened: a panel in a window of its own.

import { CallFailed, type Backend } from "../backend/backend";
import { OpenDocument } from "../document/open.svelte";
import { OpenPresentation } from "../slides/open.svelte";
import type { SessionId } from "../wire/SessionId";
import { openSession } from "./openFile.svelte";

/**
 * Attaches to a session another window opened, to show a part of it here. The session is the
 * same: what this window asks, it does, and what it does shows in every window. Throws
 * `CallFailed` when no such session is open.
 */
export async function follow(backend: Backend, session: SessionId): Promise<OpenDocument | OpenPresentation> {
  return openSession<OpenDocument | OpenPresentation>(backend, { type: "Follow", value: { session } }, (reply, early) => {
    if (reply.type !== "Followed") throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
    const { kind, path } = reply.value;
    const attach = kind === "Presentation" ? OpenPresentation.following : OpenDocument.following;
    return attach(backend, session, path, early);
  });
}
