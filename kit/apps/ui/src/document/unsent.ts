// What fields hold back. The source editor and the speaker notes wait for a pause in the typing
// before they send their text; whatever reads the document as the person sees it (saving, a
// version, a search) has them send it first.

/** The fields of a window that may hold something back. */
export class Unsent {
  private readonly fields = new Set<{ send: () => void; holds: () => boolean }>();

  /**
   * Says how to have a field send what it holds, and whether it holds something now. Gives what to call
   * when the field goes away.
   */
  hold(send: () => void, holds: () => boolean): () => void {
    const field = { send, holds };
    this.fields.add(field);
    return () => void this.fields.delete(field);
  }

  /** Whether a field holds something: the session does not know yet that there is something to save. */
  get any(): boolean {
    return [...this.fields].some((field) => field.holds());
  }

  /** Has every field send what it holds. */
  send(): void {
    for (const field of this.fields) field.send();
  }
}
