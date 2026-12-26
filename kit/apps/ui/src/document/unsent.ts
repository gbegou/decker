// What fields hold back. The source editor and the speaker notes wait for a pause in the typing
// before they send their text; whatever reads the document as the person sees it (saving, a
// version, a search) has them send it first.

/** The fields of a window that may hold something back. */
export class Unsent {
  private readonly fields = new Set<{ send: () => void; holds: () => boolean }>();
  /** What the session was told last. */
  private told = false;

  /**
   * `tell` tells the session whether a field holds something: it then waits before it reads again a file that
   * someone else changed, or what is held would go to another text than the one it was typed in.
   */
  constructor(private readonly tell: (holds: boolean) => void = () => {}) {}

  /** Tells the session, when what it was told is no longer so. A field calls it after a key, and after it sent. */
  noted(): void {
    if (this.any === this.told) return;
    this.told = this.any;
    this.tell(this.told);
  }

  /**
   * Says how to have a field send what it holds, and whether it holds something now. Gives what to call
   * when the field goes away.
   */
  hold(send: () => void, holds: () => boolean): () => void {
    const field = { send, holds };
    this.fields.add(field);
    return () => {
      this.fields.delete(field);
      this.noted();
    };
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
