// The drawings of a document, edited in place: a drawing is a slide of its own, kept in the
// document's folder and shown by a figure. It is opened in a session of its own, on the canvas
// (Drawing.svelte), which takes the place of the pages until it is closed.

import type { Backend } from "$ui/backend/backend";
import { drawingFigure } from "$ui/document/drawing";
import type { OpenDocument } from "$ui/document/open.svelte";
import type { FileWork } from "$ui/session/fileWork.svelte";
import { OpenPresentation } from "$ui/slides/open.svelte";

/** How long after a double click the figure it selected still opens, in milliseconds: the session says what is selected a little later. */
const DOUBLE_CLICK = 1500;

/** The drawing of a document that is being edited, if one is. */
export class Drawings {
  /** The drawing on the canvas, in place of the pages; `null` when none is. */
  open = $state<OpenPresentation | null>(null);
  /** When a double click was made on the pages, for a figure selected by it. */
  private doubleClicked = 0;

  constructor(
    private readonly backend: Backend,
    private readonly document: OpenDocument,
    private readonly work: FileWork,
    /** Gives the keyboard back to the pages. */
    private readonly back: () => void,
  ) {}

  /** Makes a new drawing, adds a figure with it, and opens it on the canvas. */
  async insert(): Promise<void> {
    await this.work.attempt(async () => {
      const source = await this.document.addDrawing();
      this.document.input({ type: "PutBlock", value: drawingFigure(source) });
      await this.edit(source);
    });
  }

  /** Opens a drawing of the document on the canvas, in a session of its own. */
  async edit(source: string): Promise<void> {
    if (this.open) return;
    await this.work.attempt(async () => {
      const { session, author } = this.document;
      const opened = await OpenPresentation.openDrawing(this.backend, session, source, author);
      // Each save of the drawing shows on the pages.
      opened.onsaved = () => this.document.refresh();
      this.open = opened;
    });
  }

  /**
   * Saves the drawing, closes its session and goes back to the text. Gives whether it could be
   * saved: it stays on the canvas otherwise, which says why.
   */
  async close(): Promise<boolean> {
    const closing = this.open;
    if (!closing) return true;
    if (!(await closing.saveNow())) return false;
    // Asked twice in a row, it is closed once.
    if (this.open !== closing) return true;
    this.open = null;
    await closing.close();
    this.document.refresh();
    this.back();
    return true;
  }

  /** A double click on the pages: the drawing selected by it is opened, now or once the session has said which. */
  doubleClick(source: string | null): void {
    if (source !== null && this.onFigure()) void this.edit(source);
    else this.doubleClicked = Date.now();
  }

  /** The selection is on this drawing, or on none: a double click on it (not in its caption) opens it. */
  selected(source: string | null): void {
    if (source === null || !this.onFigure() || Date.now() - this.doubleClicked >= DOUBLE_CLICK) return;
    this.doubleClicked = 0;
    void this.edit(source);
  }

  /** Whether the figure is selected whole: a click on its picture, not in its caption. */
  private onFigure(): boolean {
    return this.document.shown?.selection.type === "Block";
  }
}
