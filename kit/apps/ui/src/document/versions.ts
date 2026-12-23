// What a window asks about the versions of what it has open, a document or a presentation: the
// list, a new one, one brought back.

import { CallFailed, type Backend } from "../backend/backend";
import type { Reply } from "../wire/Reply";
import type { SessionId } from "../wire/SessionId";
import type { VersionId } from "../wire/VersionId";
import type { VersionList } from "../wire/VersionList";

/** The document or the presentation the versions are of. */
export interface Versioned {
  /** The number of its session. */
  readonly session: SessionId;
  /** The name of the person: it signs the versions. */
  author: string;
  /** Has what was typed and not sent yet sent now. */
  flush(): void;
}

/** The calls about the versions of one open document or presentation. */
export class VersionCalls {
  constructor(
    private readonly backend: Backend,
    private readonly of: Versioned,
  ) {}

  /** The versions; `null` when they cannot be read. */
  async list(): Promise<VersionList | null> {
    const reply = await this.backend.call({ type: "Versions", value: { session: this.of.session } });
    return reply.type === "Versions" ? reply.value : null;
  }

  /**
   * Saves, then keeps everything as it is as a version, with a note. Gives the list with the
   * new version first. Throws `CallFailed` with the reason when no version was made (nothing
   * changed since the last one).
   */
  async save(note: string): Promise<VersionList> {
    this.of.flush();
    const value = { session: this.of.session, note, signer: this.signer };
    return listOf(await this.backend.call({ type: "SaveVersion", value }));
  }

  /**
   * Brings a version back. The state as it is now is kept as a version first, so nothing is
   * lost. Gives the new list; throws `CallFailed` with the reason when it cannot.
   */
  async restore(version: VersionId): Promise<VersionList> {
    this.of.flush();
    const value = { session: this.of.session, version, signer: this.signer };
    return listOf(await this.backend.call({ type: "RestoreVersion", value }));
  }

  /** Who signs. */
  private get signer(): { name: string; email: string } {
    return { name: this.of.author, email: "" };
  }
}

/** The list a reply holds, or the reason there is none, thrown. */
function listOf(reply: Reply): VersionList {
  if (reply.type === "Versions") return reply.value;
  throw new CallFailed(reply.type === "Failed" ? reply.value : "no versions");
}
