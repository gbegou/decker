// A PDF made elsewhere (a Beamer talk, a PowerPoint export), presented by decker Talk.
//
// The host reads the PDF and draws a page as SVG when asked (`PdfPage`), as it draws a
// slide; it also gives the sizes and links of the pages and the speaker's notes from the
// file beside it (`PdfTalk`, `talk.notes.md`). A page is a slide here: its moment is
// `{ slide: rank, click: 0 }` (see deck.ts).
//
// A Beamer talk made with `show notes on second screen` has pages twice as wide: the slide on
// the left, the notes on the right. When the pages are that wide the deck starts with
// `part = "Left"`: the audience sees the left half, the presenter reads the right half as
// the notes. The presenter can turn it off (and on for a PDF that was not guessed).

import type { Backend } from "../backend/backend";
import { CallFailed } from "../backend/backend";
import { nameOf } from "../settings/settings";
import type { Moment } from "../slides/present";
import type { PageView } from "../wire/PageView";
import type { PagePart } from "../wire/PagePart";
import type { PdfTalk } from "../wire/PdfTalk";
import type { InkPlace } from "../wire/InkPlace";
import type { SessionId } from "../wire/SessionId";
import type { Showing } from "../wire/Showing";
import type { Size } from "../wire/Size";
import type { SlideId } from "../wire/SlideId";
import { pageMoments, type Deck, type DeckLink, type DeckNotes } from "./deck";

/**
 * How much wider than high a page must be to be taken for a slide with its notes beside it.
 * A slide is at most 16:9 (1.78) and seldom wider than 2:1; a Beamer page with notes is
 * 8:3 (2.67) or 32:9 (3.56).
 */
export const NOTES_BESIDE = 2.3;

/** Whether pages of this size are a slide with its notes on the right half. */
export function notesBeside(size: Size): boolean {
  return size.height > 0 && size.width / size.height >= NOTES_BESIDE;
}

export class PdfDeck implements Deck {
  readonly kind = "pdf";
  /** The pages, notes and links, once they have come. */
  talk = $state.raw<PdfTalk | null>(null);
  /** The part of each page the audience sees: the left half when the right half is notes. */
  part = $state<PagePart>("Whole");
  /**
   * The note being written: its page and its words, and why it could not be kept the last time; `null` when none is.
   * The view of the notes comes and goes (V, one screen), and the words stay.
   */
  draft = $state<{ page: number; text: string; refused: string | null } | null>(null);
  /** The notes of the pages, kept here as the presenter edits them. */
  private written = $state.raw<(string | null)[]>([]);
  /** The pictures asked so far, by page, part and width, as promises. */
  private pictures = new Map<string, Promise<PageView | null>>();
  /** The pictures that have come, for the strip (drawn again when one comes). */
  private come = $state.raw<Map<string, PageView>>(new Map());

  private constructor(
    private backend: Backend,
    readonly session: SessionId,
    /** The PDF file. */
    readonly path: string,
    /** Whether this window opened it (and closes it at the end), or follows another's. */
    private owned: boolean,
  ) {}

  /** Opens a PDF to present it. Throws `CallFailed` with why when it cannot be read. */
  static async open(backend: Backend, path: string): Promise<PdfDeck> {
    const reply = await backend.call({ type: "Open", value: { path, author: "" } });
    if (reply.type !== "Opened") throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
    const deck = new PdfDeck(backend, reply.value.session, path, true);
    await deck.load();
    deck.part = notesBeside(deck.pageSize(0)) ? "Left" : "Whole";
    return deck;
  }

  /** The deck of a PDF another window opened (the audience's window). */
  static async follow(backend: Backend, session: SessionId, path: string): Promise<PdfDeck> {
    const deck = new PdfDeck(backend, session, path, false);
    await deck.load();
    return deck;
  }

  /** Asks the pages and notes. */
  private async load(): Promise<void> {
    const reply = await this.backend.call({ type: "PdfTalk", value: { session: this.session } });
    if (reply.type !== "PdfTalk") throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
    this.talk = reply.value;
    this.written = reply.value.notes;
  }

  get name(): string {
    return nameOf(this.path).replace(/\.pdf$/i, "");
  }

  get folder(): string {
    return this.path.replace(/[\\/][^\\/]*$/, "");
  }

  get ready(): boolean {
    return this.talk !== null;
  }

  /** The size of a page, whole, in points. */
  private pageSize(page: number): Size {
    const known = this.talk?.layout.pages[page];
    return known ? { width: known.width, height: known.height } : { width: 960, height: 540 };
  }

  get size(): Size {
    const whole = this.pageSize(0);
    return this.part === "Whole" ? whole : { width: whole.width / 2, height: whole.height };
  }

  /** Every page, once. Derived, so that the list is made once and not at each reading. */
  readonly moments: Moment[] = $derived(pageMoments(this.talk?.layout.pages.length ?? 0));

  /** The picture of a page (or the part asked), for a view `width` pixels wide, asked once and kept. */
  picture(page: number, part: PagePart, width: number): Promise<PageView | null> {
    const key = `${page}:${part}:${width}`;
    const known = this.pictures.get(key);
    if (known) return known;
    const asked = this.backend
      .call({ type: "PdfPage", value: { session: this.session, page, part, width } })
      .then((reply) => (reply.type === "PdfPage" ? reply.value : null));
    this.pictures.set(key, asked);
    void asked.then((view) => {
      if (view) this.come = new Map(this.come).set(key, view);
    });
    return asked;
  }

  /** A page of a PDF has no builds. */
  layers(): Promise<null> {
    return Promise.resolve(null);
  }

  present(slide: SlideId, _click: number, width: number): Promise<PageView | null> {
    const asked = this.picture(slide, this.part, width);
    // The pages before and after the one shown too, so that they are there when the talk comes to them:
    // drawing one can take a while.
    const beside = [slide + 1, slide - 1].filter((page) => page >= 0 && page < this.moments.length);
    void asked.then(() => beside.forEach((page) => void this.picture(page, this.part, width)));
    return asked;
  }

  slide(): null {
    return null;
  }

  thumbnail(id: SlideId, width: number): PageView | undefined {
    const key = `${id}:${this.part}:${width}`;
    if (!this.pictures.has(key)) void this.picture(id, this.part, width);
    return this.come.get(key);
  }

  notes(id: SlideId | null): DeckNotes {
    if (id === null) return { kind: "none" };
    if (this.part === "Left") return { kind: "page", page: id };
    return { kind: "markdown", text: this.written[id] ?? "", editable: this.owned };
  }

  links(id: SlideId | null): DeckLink[] {
    if (id === null) return [];
    const links = this.talk?.layout.pages[id]?.links ?? [];
    if (this.part === "Whole") return links;
    // On the left half, the links of that half, with their places in it.
    return links.filter((link) => link.x < 0.5).map((link) => ({ ...link, x: link.x * 2, width: Math.min(link.width * 2, 1 - link.x * 2) }));
  }

  showing(moment: Moment): Showing {
    return { type: "Page", value: { page: moment.slide, part: this.part } };
  }

  place(moment: Moment): InkPlace {
    return { type: "Page", value: moment.slide };
  }

  /** Begins to write the note of a page, from what it says. */
  beginNote(page: number): void {
    this.draft = { page, text: this.written[page] ?? "", refused: null };
  }

  /**
   * Keeps the note being written, and ends it. When it cannot be written beside the PDF, the words stay in `draft`,
   * with why: they show again on their page.
   */
  async keepNote(): Promise<void> {
    const draft = this.draft;
    if (!draft) return;
    try {
      await this.setNote(draft.page, draft.text);
      if (this.draft === draft) this.draft = null;
    } catch (error) {
      draft.refused = error instanceof Error ? error.message : String(error);
    }
  }

  /** Writes the note of a page into the file beside the PDF. Throws `CallFailed` when it cannot be written. */
  async setNote(page: number, text: string): Promise<void> {
    const reply = await this.backend.call({ type: "PdfSetNote", value: { session: this.session, page, text } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    const notes = [...this.written];
    notes[page] = text.trim() === "" ? null : text;
    this.written = notes;
  }

  async close(): Promise<void> {
    // The end of the talk keeps the note as it is.
    await this.keepNote();
    if (this.owned) await this.backend.call({ type: "Close", value: { session: this.session } });
  }
}
