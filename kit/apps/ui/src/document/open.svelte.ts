// An open document, as a window sees it.
//
// The document itself lives on the Rust side, in a *session*. This class is the
// window's end of it: it sends what the person does (keys, clicks, commands) and keeps
// what the session answers (pages, the caret, remarks) for the components to draw.
//
// The fields marked `$state` are Svelte "runes": a component that reads one is drawn
// again when it changes. That is why this file is called `.svelte.ts`.

import { InOrder } from "./order";
import type { Backend } from "../backend/backend";
import { CallFailed } from "../backend/backend";
import { messageOf } from "../diagnosis/lines";
import { say } from "../words/words";
import { showLibrary } from "../library/open.svelte";
import type { MasterKind } from "../wire/MasterKind";
import type { Access } from "../wire/Access";
import type { VersionId } from "../wire/VersionId";
import type { Block } from "../wire/Block";
import type { Call } from "../wire/Call";
import type { Command } from "../wire/Command";
import type { Counts } from "../wire/Counts";
import type { Delta } from "../wire/Delta";
import type { Diagnostic } from "../wire/Diagnostic";
import type { Event } from "../wire/Event";
import type { Input } from "../wire/Input";
import type { Outside } from "../wire/Outside";
import type { EchoDelta } from "../wire/EchoDelta";
import type { EchoPage } from "../wire/EchoPage";
import type { Push } from "../wire/Push";
import type { SessionId } from "../wire/SessionId";
import type { Shown } from "../wire/Shown";
import type { WindowRequest } from "../wire/WindowRequest";
import { nameOf } from "../settings/settings";
import { base64Of, pictureName } from "../slides/pictures";
import { planPaste, type PasteMode } from "./clipboard";
import { readLatex } from "./latex";
import { DocumentCalls } from "./calls";
import { mergePages, type HeldPage } from "./pages";
import { cellOf } from "./tables";
import { DocumentSpell } from "./spell.svelte";

/**
 * What decker last put on the clipboard. The clipboard of the system only says "text":
 * comparing with this tells source copied from a document here from text copied in
 * another program.
 */
let copied: string | null = null;

/** The most works that a paste cites at once: more is a bibliography, not a citation. */
const MOST_CITED = 5;

/** How long the pages may be taking shape before the status bar says so, in milliseconds. */
const SLOW = 1500;

/** The locale of the system (`fr-CA`), which a new document takes its language and paper from. */
function systemLocale(): string {
  return typeof navigator === "undefined" ? "" : (navigator.language ?? "");
}

export class OpenDocument extends DocumentCalls {
  /** The pages. `undefined` where a page has not arrived yet. */
  pages = $state.raw<(HeldPage | undefined)[]>([]);
  /** What was just typed, over the pages of a long document that is not typeset again yet (see `sheet.ts`). */
  patches = $state.raw<ReadonlyMap<number, EchoPage>>(new Map());
  /** Whether a long document is taking more than a moment to be laid out: its pages are not all there or right. */
  laying = $state(false);
  /** What was just done that does not show on the pages, as a sentence; `null` when nothing is to say. */
  told = $state<string | null>(null);
  /** The selection as the session last described it: caret, boxes, style. */
  shown = $state.raw<Shown | null>(null);
  /** What there is to say about the document, the most serious first. */
  diagnostics = $state.raw<Diagnostic[]>([]);
  /** How long the document is; `null` until it is known, which is not the same as empty. */
  counts = $state.raw<Counts | null>(null);
  /** Whether the session holds changes that it has not written in the folder of the document. */
  private changed = $state(false);
  /** Whether a save is on its way, or failed: the session wrote the folder, the file does not hold the work yet. */
  private unwritten = $state(false);

  /** Whether it has changes that are not saved. */
  get modified(): boolean {
    return this.changed || this.unwritten;
  }
  set modified(modified: boolean) {
    this.changed = modified;
  }

  /** The names of what undo and redo would do, `null` when there is nothing. */
  undoName = $state<string | null>(null);
  redoName = $state<string | null>(null);
  /** The number of the state of the document: it grows with every change. */
  revision = $state(0);
  /** Grows when the person's library changed elsewhere: a manager that shows it asks again. */
  libraryRevision = $state(0);
  /** Why the last thing asked was refused, until the next thing asked. */
  refused = $state<string | null>(null);
  /** Whether unsaved work of an earlier run waits for the person to decide. */
  recovery = $state(false);
  /** What happened to the file outside decker, until the person has seen it. */
  outside = $state<Outside>("Nothing");
  /** The folder the files of the document are in: its own for a folder, the working folder for a `.dkw` file. */
  folder = "";
  /** Whether someone else changed the file since it was opened here, with unsaved work here: saving does not write it. */
  fileChanged = $state(false);

  /**
   * Whether this is a Typst project: it is edited as source only, the pages are
   * there to look at.
   */
  sourceOnly = false;
  /** Sends what a pane holds back, when one does: see `holdsUnsent`. */
  private unsent: (() => void) | null = null;

  /** The timer that says the pages take long: see `SLOW`. */
  private slow: ReturnType<typeof setTimeout> | null = null;

  /** Stops listening to the pushes. */
  private stop: () => void = () => {};

  /** Misspelt words, suggestions and the person's answers to them. */
  readonly spell: DocumentSpell;

  /** Those waiting for the next description of the selection: see `nextShown`. */
  private shownWaiters: (() => void)[] = [];

  /** Whether the session was closed (by the window that opened it): see `follow`. */
  closed = $state(false);

  /** Who wants to hear what another window asks of this one: see `onWindowRequest`. */
  private requestListeners = new Set<(request: WindowRequest) => void>();

  private constructor(
    backend: Backend,
    session: SessionId,
    /** Where the document is. */
    readonly path: string,
    /**
     * Whether this window opened the session. A window that only follows it (a manager in a
     * window of its own) does not close it, and does not keep the pages.
     */
    private readonly owner = true,
  ) {
    super(backend, session);
    this.spell = new DocumentSpell(backend, session);
  }

  /**
   * Opens the document at a path. `author` signs tracked changes and comments.
   * Throws `CallFailed` with the reason when it cannot be opened, and with `notDocument`
   * when the path is a presentation: its session is closed again.
   *
   * `copied` is the open document this one was just saved from ("Save as"): its pages show until
   * the session of the copy sends its own, so that nobody sees their work gone, even for a moment.
   */
  static async open(
    backend: Backend,
    path: string,
    author: string,
    notDocument: string,
    copied: OpenDocument | null = null,
  ): Promise<OpenDocument> {
    // The first pages may be pushed before the answer to "open" is handled: pushes
    // are kept from now, and those of this session are read once its number is known.
    const early: Push[] = [];
    const stopEarly = backend.listen((push) => early.push(push));
    const reply = await backend.call({ type: "Open", value: { path, author } });
    stopEarly();
    if (reply.type !== "Opened") {
      throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
    }
    if (reply.value.kind === "Presentation" || reply.value.kind === "Pdf") {
      await backend.call({ type: "Close", value: { session: reply.value.session } });
      throw new CallFailed(notDocument);
    }
    const open = new OpenDocument(backend, reply.value.session, path);
    open.recovery = reply.value.recovery;
    open.folder = reply.value.folder;
    open.sourceOnly = reply.value.source_only;
    open.author = author;
    if (copied) {
      open.pages = copied.pages;
      open.patches = copied.patches;
      open.counts = copied.counts;
    }
    open.spell.start();
    const hear = (push: Push) => {
      if (push.session === open.session) open.receive(push.event);
    };
    early.forEach(hear);
    open.stop = backend.listen(hear);
    // Until the window has measured what it shows: enough for the tallest.
    open.look(0, 2);
    return open;
  }

  /**
   * Attaches to a session another window of the app opened, to show a part of it in a window
   * of its own (a manager). The session is the same: what this window asks, it does, and what
   * it does shows in every window. Throws `CallFailed` when no such session is open.
   */
  static async follow(backend: Backend, session: SessionId): Promise<OpenDocument> {
    // Pushes are kept from now, as in `open`: one sent while the answer is on its way is not lost.
    const early: Push[] = [];
    const stopEarly = backend.listen((push) => early.push(push));
    const reply = await backend.call({ type: "Follow", value: { session } });
    stopEarly();
    if (reply.type !== "Followed") throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
    const follower = new OpenDocument(backend, session, reply.value.path, false);
    const hear = (push: Push) => {
      if (push.session === session) follower.receive(push.event);
    };
    early.forEach(hear);
    follower.stop = backend.listen(hear);
    return follower;
  }

  /**
   * Makes a new document in a folder, with a title. Throws `CallFailed` with the
   * reason when it cannot (there is a document in the folder already).
   */
  static async create(backend: Backend, path: string, title: string): Promise<void> {
    const reply = await backend.call({ type: "Create", value: { path, title, locale: systemLocale() } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }

  /**
   * Makes a folder a copy of a shared document, with its history: how a co-author
   * starts. Gives "NeedsKey" when the shared place asks who is there; throws
   * `CallFailed` with the reason when the copy cannot be made.
   */
  static async join(backend: Backend, place: string, path: string, key: Access): Promise<"Done" | "NeedsKey"> {
    const reply = await backend.call({ type: "Join", value: { place, path, key } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "NeedsKey" ? "NeedsKey" : "Done";
  }

  /**
   * Reads a file of another format (LaTeX, pandoc Markdown, Typst, Word) as a new
   * document in the folder `path`. Gives what was not understood; throws `CallFailed`
   * with the reason when the file cannot be read or the folder holds a document.
   */
  static async importFrom(backend: Backend, source: string, path: string): Promise<Diagnostic[]> {
    const reply = await backend.call({ type: "Import", value: { source, path } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "Imported" ? reply.value : [];
  }

  /** The name of the document: its folder's name. */
  get name(): string {
    return nameOf(this.path);
  }

  /** Signs the tracked changes and the comments made from now on with a name. */
  setAuthor(author: string): void {
    this.author = author;
    void this.backend.call({ type: "SetAuthor", value: { session: this.session, author } });
  }

  /** Keeps commands behind the keys pressed before them: the app's commands run through it. */
  readonly order = new InOrder(() => this.catchUp());

  /** Asks the session where things stand now, ahead of the pages. */
  private async catchUp(): Promise<void> {
    const reply = await this.backend.call({ type: "Now", value: { session: this.session } });
    if (reply.type !== "Now") return;
    const { shown, modified, undo, redo } = reply.value;
    if (shown) this.shown = shown;
    this.modified = modified;
    this.undoName = undo;
    this.redoName = redo;
  }

  /** Passes on what the person did: a key, typed text, a click. */
  input(input: Input): void {
    this.order.send(() => this.ask({ type: "Input", value: { session: this.session, input } }));
  }

  /** Says which pages are on the screen, first and last: only their pictures are sent. */
  look(first: number, last: number): void {
    const pages = { first: Math.max(0, first), last: Math.max(0, last) };
    // Nothing the person asked: a failure is in the log, not in the window.
    void this.backend.call({ type: "Look", value: { session: this.session, ...pages } }).catch(() => {});
  }

  /**
   * Waits until the session next describes the selection (after a click, for instance), or
   * for `patience` milliseconds when it does not: a click that changes nothing is not
   * answered.
   */
  nextShown(patience = 400): Promise<void> {
    return new Promise((resolve) => {
      const timer = setTimeout(resolve, patience);
      this.shownWaiters.push(() => {
        clearTimeout(timer);
        resolve();
      });
    });
  }

  /** Runs an editing command: what a panel or a menu does. */
  run(command: Command): void {
    this.order.send(() => {
      const selection = this.shown?.selection;
      const before = selection?.type === "Text" ? selection.value.focus : null;
      this.ask({ type: "Run", value: { session: this.session, command, before } });
    });
  }

  save(): void {
    this.flush();
    // Said to be saved only once the file is: it can be full, held by another program, or changed by someone.
    this.unwritten = this.modified || this.fileChanged;
    this.ask({ type: "Save", value: { session: this.session } }, () => (this.unwritten = false));
  }

  /**
   * Saves over the file even though someone else changed it since it was opened here: what
   * the person chose when asked. Throws `CallFailed` with the reason when it cannot.
   */
  async saveOver(): Promise<void> {
    this.flush();
    const reply = await this.backend.call({ type: "SaveOver", value: { session: this.session } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    this.fileChanged = false;
    this.unwritten = false;
  }

  /**
   * Keeps a copy of the document, as it is now, at `path`: a `.dkw` file when it ends so,
   * otherwise a folder, which must not exist yet or be empty. The versions go with it.
   * Throws `CallFailed` with the reason when it cannot.
   */
  async saveAs(path: string): Promise<void> {
    this.flush();
    const reply = await this.backend.call({ type: "SaveAs", value: { session: this.session, path } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }

  /**
   * Says how to send what a pane holds back: the source editor waits for a pause in
   * the typing before it sends its text. `null` when the pane goes away.
   */
  holdsUnsent(send: (() => void) | null): void {
    this.unsent = send;
  }

  /**
   * Has what was typed and not sent yet sent now: before anything that reads the
   * document as the person sees it (saving, a version).
   */
  override flush(): void {
    this.unsent?.();
  }

  /** Reads the document again from its file, dropping what was not saved. */
  reload(): void {
    this.outside = "Nothing";
    this.ask({ type: "Reload", value: { session: this.session } }, () => (this.fileChanged = this.unwritten = false));
  }

  /** Takes the recovered work as the document, or drops it. */
  recover(take: boolean): void {
    this.recovery = false;
    this.ask({ type: "Recover", value: { session: this.session, take } });
  }

  /**
   * Puts the selection on the clipboard: as source for decker, with its HTML beside it for
   * other programs. Gives whether there was something to copy.
   */
  async copy(): Promise<boolean> {
    const reply = await this.backend.call({ type: "CopyRich", value: { session: this.session } });
    if (reply.type !== "CopiedRich" || reply.value === null) return false;
    copied = reply.value.source;
    if (this.backend.copyRich) await this.backend.copyRich(reply.value.source, reply.value.html);
    else await this.backend.copy(reply.value.source);
    return true;
  }

  /** Copies the selection, then removes it. */
  async cut(): Promise<void> {
    if (await this.copy()) this.input({ type: "Key", value: { key: "Delete", extend: false, word: false } });
  }

  /**
   * Pastes the clipboard. What decker put there comes back as source (formulas, styles,
   * blocks as they were); the HTML of another program (Word, a browser) is read as blocks;
   * its text is pasted as plain characters; a picture becomes a figure. `plain` pastes the
   * text with no styles, `source` reads the text as Markdown. See `planPaste`.
   */
  async paste(mode: PasteMode = "auto"): Promise<void> {
    const clip = this.backend.pastedRich
      ? await this.backend.pastedRich()
      : { text: await this.backend.pasted(), html: "", picture: null };
    const plan = planPaste(clip, copied, mode, cellOf(this.shown?.selection) !== null);
    if (plan.type === "input") this.input(plan.input);
    else if (plan.type === "html") this.ask({ type: "PasteHtml", value: { session: this.session, html: plan.html } });
    else if (plan.type === "picture") await this.pastePicture(plan.picture).catch(() => {});
    else if (plan.type === "works") await this.importWorks(plan.text, true);
    else if (plan.type === "latex") await this.pasteLatex(plan.text);
  }

  /** Puts a formula written in LaTeX at the caret: in the line, or as an equation when it is displayed. */
  private async pasteLatex(latex: string): Promise<void> {
    const formula = await this.readLatex(latex);
    if (!formula) return;
    const { source, numbered } = formula;
    if (formula.display) this.input({ type: "PutBlock", value: { type: "Equation", value: { source, numbered } } });
    else this.input({ type: "Put", value: [{ kind: { type: "Math", value: { source } }, revision: null, comments: [] }] });
  }

  /**
   * Adds the works of a bibliography file to the document, and says how many. `cite` also cites
   * them at the caret: a record copied from a journal's page and pasted in a sentence.
   */
  async importWorks(text: string, cite = false): Promise<void> {
    try {
      const report = (await this.changeWorks({ type: "Import", value: { text } })).import;
      const [added, there] = [report?.added ?? [], report?.duplicates ?? []];
      this.told = say("works.imported", { added: added.length, there: there.length });
      const keys = [...added, ...there.map((one) => one.of)];
      if (!cite || keys.length === 0 || keys.length > MOST_CITED) return;
      const items = keys.map((key) => ({ key, prefix: "", locator: "" }));
      this.input({ type: "Put", value: [{ kind: { type: "Citation", value: { items, form: "Parenthetical" } }, revision: null, comments: [] }] });
    } catch (error) {
      this.refused = messageOf(error);
    }
  }

  /**
   * Makes a picture of the clipboard, or a file dropped (`name`), part of the document (its file goes into the
   * document's folder, as a dropped picture's does) and puts a figure with it where the
   * caret is. Throws `CallFailed` when the picture cannot be stored; `refused` says why.
   */
  async pastePicture(picture: Blob, name = ""): Promise<void> {
    const bytes = new Uint8Array(await picture.arrayBuffer());
    const source = await this.addPictureData(pictureName(name, picture.type), base64Of(bytes));
    const pictures = [{ source, caption: [], label: null, alt: "", crop: null }];
    this.input({ type: "PutBlock", value: { type: "Figure", value: { pictures, caption: [], width: null } } });
  }

  /**
   * Makes a picture given as bytes (base64) part of the document: one pasted from the
   * clipboard has no file of its own. Gives the path a figure names it by.
   */
  async addPictureData(name: string, data: string): Promise<string> {
    const reply = await this.backend.call({ type: "AddPictureData", value: { session: this.session, name, data } });
    if (reply.type === "Path") return reply.value;
    this.refused = reply.type === "Failed" ? reply.value : "no path";
    throw new CallFailed(this.refused);
  }

  /**
   * Shows the window of the person's library, to cite in this document: the one that is open, in
   * whatever app, or a new one. Why it could not be is said where refusals are.
   */
  async showLibrary(kind: MasterKind): Promise<void> {
    try {
      await showLibrary(this.backend, kind, this.session);
    } catch (error) {
      this.refused = say("manager.notShown", { why: messageOf(error) });
    }
  }

  /**
   * Shows what changed since a version, as tracked changes in the document. One undo
   * takes the marks away.
   */
  async compareWith(version: VersionId): Promise<void> {
    this.refused = null;
    const reply = await this.backend.call({ type: "CompareVersion", value: { session: this.session, version } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }

  /** Has the pages typeset again: a drawing of the document was saved. */
  refresh(): void {
    this.ask({ type: "Refresh", value: { session: this.session } });
  }

  /**
   * Makes the document the one this source describes: what the source editor does
   * with what was typed in it. A source that cannot be read is refused, and the
   * document stays as it was.
   */
  setSource(text: string): void {
    this.ask({ type: "SetSource", value: { session: this.session, text } });
  }

  /**
   * What to do to show the place of a remark (its block, or its stretch of text);
   * `null` when it has no place in the document.
   */
  reach(remark: Diagnostic): (() => void) | null {
    const place = remark.place;
    if (place.type === "Block") return () => this.input({ type: "Select", value: { type: "Block", value: place.value } });
    if (place.type !== "Text") return null;
    const { block, part, start, end } = place.value;
    const value = { anchor: { block, part, offset: start }, focus: { block, part, offset: end } };
    return () => this.input({ type: "Select", value: { type: "Text", value } });
  }

  /**
   * Asks the other windows of this document for something (show the selection, put a panel
   * back). The session passes it on, after the edits sent before it.
   */
  tell(request: WindowRequest): void {
    this.ask({ type: "Tell", value: { session: this.session, request } });
  }

  /** Calls a function with each request another window makes of this one. Gives the way to stop. */
  onWindowRequest(listener: (request: WindowRequest) => void): () => void {
    this.requestListeners.add(listener);
    return () => this.requestListeners.delete(listener);
  }

  /**
   * Closes the session (unsaved work is kept by the Rust side in a recovery copy); a window
   * that only follows it just stops listening.
   */
  async close(): Promise<void> {
    this.stop();
    this.laidOut();
    if (this.owner) await this.backend.call({ type: "Close", value: { session: this.session } });
  }

  /**
   * Makes a call whose result comes as pushes. Why it was refused, or could not be made at all,
   * is kept for the window: the status bar says it (the log has it already, see diagnosis/calls.ts).
   */
  private ask(call: Call, done?: () => void): void {
    this.refused = null;
    this.backend.call(call).then(
      (reply) => {
        if (reply.type === "Failed") this.refused = reply.value;
        else done?.();
      },
      (error: unknown) => (this.refused = say("call.failed", { reason: messageOf(error) })),
    );
  }

  /** Takes in the pages of a delta or an echo, with what to draw over them. */
  private takePages(delta: Delta | EchoDelta, patches: EchoPage[]): void {
    // A manager in a window of its own has no use for the pages.
    if (this.owner) {
      this.pages = mergePages(this.pages, delta);
      this.patches = new Map(patches.map((patch) => [patch.index, patch]));
    }
    this.modified = delta.modified;
    this.undoName = delta.undo;
    this.redoName = delta.redo;
    this.revision = delta.revision;
  }

  /** The pages are all there and right. */
  private laidOut(): void {
    if (this.slow !== null) clearTimeout(this.slow);
    this.slow = null;
    this.laying = false;
  }

  /** Takes in what the session says. */
  private receive(event: Event): void {
    switch (event.type) {
      case "Delta": {
        const delta = event.value;
        // A manager in a window of its own has no use for the pages.
        this.takePages(delta, []);
        this.laidOut();
        this.diagnostics = delta.diagnostics;
        this.counts = delta.counts;
        if (this.owner) this.spell.receive(delta.misspelt);
        break;
      }
      case "Echo":
        this.takePages(event.value, event.value.patches);
        // Most often the whole follows at once, and there is nothing to say.
        this.slow ??= setTimeout(() => (this.laying = true), SLOW);
        break;
      case "Pages":
        if (this.owner) {
          this.pages = mergePages(this.pages, { page_count: this.pages.length, pages: event.value, blank: [] });
        }
        break;
      case "Shown":
        this.shown = event.value;
        this.shownWaiters.splice(0).forEach((wake) => wake());
        break;
      case "Refused":
        this.refused = event.value;
        break;
      case "Saved":
        this.modified = false;
        break;
      case "Outside":
        this.outside = event.value;
        break;
      case "Window":
        this.requestListeners.forEach((listen) => listen(event.value));
        break;
      case "Closed":
        this.closed = true;
        break;
      case "Library":
        this.libraryRevision += 1;
        break;
      case "MadeAgain":
        this.told = say("outside.madeAgain", { path: event.value });
        break;
      case "FileChanged":
        this.fileChanged = true;
        this.unwritten = true;
        break;
      case "Done":
        // The pages and the caret that follow say all there is to say.
        break;
    }
  }
}
