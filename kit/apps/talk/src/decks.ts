// What decker Talk presents, made from what was asked: a file or folder to open, or a session
// to follow (the presenter's, for the audience's window; decker Stage's, to present what it
// edits).
//
// A PDF becomes a `PdfDeck`, a decker presentation a `PresentationDeck` (ui/src/talk). Which is
// which is known by the file's name when opening, and by what the host says (`Followed.kind`)
// when following.

import type { Backend } from "$ui/backend/backend";
import { CallFailed } from "$ui/backend/backend";
import { FollowedPresentation } from "$ui/slides/follow.svelte";
import { OpenPresentation } from "$ui/slides/open.svelte";
import type { Deck } from "$ui/talk/deck";
import { PdfDeck } from "$ui/talk/pdfDeck.svelte";
import { PresentationDeck } from "$ui/talk/presentationDeck.svelte";
import type { Followed } from "$ui/wire/Followed";
import type { SessionId } from "$ui/wire/SessionId";

/** Whether a path names a PDF. */
export function isPdf(path: string): boolean {
  return /\.pdf$/i.test(path);
}

/** The folder a file is in; a folder is its own. */
export function folderOf(path: string): string {
  if (!/\.(pdf|dks)$/i.test(path)) return path;
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return cut > 0 ? path.slice(0, cut) : path;
}

/** Opens a presentation or a PDF to present it. Throws with why when it cannot be. */
export async function openDeck(backend: Backend, path: string, author: string, notPresentation: string): Promise<Deck> {
  if (isPdf(path)) return PdfDeck.open(backend, path);
  const presentation = await OpenPresentation.open(backend, path, author, notPresentation);
  return new PresentationDeck(presentation, path, presentation.folder, () => presentation.close());
}

/** The deck of a session another window or program holds, from what `Follow` answered. */
export async function deckOfFollowed(backend: Backend, session: SessionId, followed: Followed): Promise<Deck> {
  if (followed.kind === "Pdf") return PdfDeck.follow(backend, session, followed.path);
  const presentation = await FollowedPresentation.of(backend, session, followed.edition);
  return new PresentationDeck(presentation, followed.path, folderOf(followed.path), async () => presentation.leave());
}

/**
 * Follows a session another program holds (decker Stage's), to present it: attaches to it
 * (`Follow`, so that its changes are heard) and makes its deck.
 */
export async function followDeck(backend: Backend, session: SessionId): Promise<Deck> {
  const reply = await backend.call({ type: "Follow", value: { session } });
  if (reply.type !== "Followed") throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
  return deckOfFollowed(backend, session, reply.value);
}
