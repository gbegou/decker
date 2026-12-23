// What fields hold back. The source editor and the speaker notes wait for a pause in the typing
// before they send their text; whatever reads the document as the person sees it (saving, a
// version, a search) has them send it first.

/** The fields of a window that may hold something back. */
export class Unsent {
  private readonly senders = new Set<() => void>();

  /** Says how to have a field send what it holds. Gives what to call when the field goes away. */
  hold(send: () => void): () => void {
    this.senders.add(send);
    return () => void this.senders.delete(send);
  }

  /** Has every field send what it holds. */
  send(): void {
    for (const send of this.senders) send();
  }
}
