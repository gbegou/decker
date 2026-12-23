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
import type { LatexFormula } from "../wire/LatexFormula";
import type { Layout } from "../wire/Layout";
import type { Metadata } from "../wire/Metadata";
import type { Query } from "../wire/Query";
import type { BibChange } from "../wire/BibChange";
import type { LibraryChange } from "../wire/LibraryChange";
import type { LibraryChanged } from "../wire/LibraryChanged";
import type { LibraryView } from "../wire/LibraryView";
import type { MasterKind } from "../wire/MasterKind";
import type { NotationLibraryChange } from "../wire/NotationLibraryChange";
import type { NotationLibraryView } from "../wire/NotationLibraryView";
import type { Review } from "../wire/Review";
import type { MacroReview } from "../wire/MacroReview";
import type { NotationChange } from "../wire/NotationChange";
import type { Notations } from "../wire/Notations";
import type { NotationsChanged } from "../wire/NotationsChanged";
import type { WorkChanged } from "../wire/WorkChanged";
import type { Works } from "../wire/Works";
import type { Access } from "../wire/Access";
import type { ExportFormat } from "../wire/ExportFormat";
import type { Received } from "../wire/Received";
import type { VersionId } from "../wire/VersionId";
import type { VersionList } from "../wire/VersionList";
import type { Spelled } from "../wire/Spelled";
import type { Span } from "../wire/Span";
import type { Block } from "../wire/Block";
import type { BlockId } from "../wire/BlockId";
import type { Call } from "../wire/Call";
import type { Command } from "../wire/Command";
import type { Counts } from "../wire/Counts";
import type { Diagnostic } from "../wire/Diagnostic";
import type { Event } from "../wire/Event";
import type { Input } from "../wire/Input";
import type { Offer } from "../wire/Offer";
import type { OutlineEntry } from "../wire/OutlineEntry";
import type { Outside } from "../wire/Outside";
import type { PageView } from "../wire/PageView";
import type { Push } from "../wire/Push";
import type { SessionId } from "../wire/SessionId";
import type { Shown } from "../wire/Shown";
import type { WindowRequest } from "../wire/WindowRequest";
import { nameOf } from "../settings/settings";
import { base64Of, pictureName } from "../slides/pictures";
import { planPaste, type PasteMode } from "./clipboard";
import { readLatex } from "./latex";
import { mergePages } from "./pages";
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

/** The locale of the system (`fr-CA`), which a new document takes its language and paper from. */
function systemLocale(): string {
  return typeof navigator === "undefined" ? "" : (navigator.language ?? "");
}

export class OpenDocument {
  /** The pages. `undefined` where a page has not arrived yet. */
  pages = $state.raw<(PageView | undefined)[]>([]);
  /** What was just done that does not show on the pages, as a sentence; `null` when nothing is to say. */
  told = $state<string | null>(null);
  /** The selection as the session last described it: caret, boxes, style. */
  shown = $state.raw<Shown | null>(null);
  /** What there is to say about the document, the most serious first. */
  diagnostics = $state.raw<Diagnostic[]>([]);
  /** How long the document is. */
  counts = $state.raw<Counts>({ words: 0, characters: 0 });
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
  /** Why the last thing asked was refused, until the next thing asked. */
  refused = $state<string | null>(null);
  /** Whether unsaved work of an earlier run waits for the person to decide. */
  recovery = $state(false);
  /** What happened to the file outside decker, until the person has seen it. */
  outside = $state<Outside>("Nothing");
  /** The folder the files of the document are in: its own for a folder, the working folder for a `.dkw` file. */
  folder = "";
  /** Whether the file was changed by someone else since it was opened here: saving did not write it. */
  fileChanged = $state(false);

  /**
   * Whether this is a Typst project: it is edited as source only, the pages are
   * there to look at.
   */
  sourceOnly = false;
  /** The name of the person: it signs tracked changes, comments and versions. */
  author = "";

  /** Sends what a pane holds back, when one does: see `holdsUnsent`. */
  private unsent: (() => void) | null = null;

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
    private backend: Backend,
    /** The number of the session. */
    readonly session: SessionId,
    /** Where the document is. */
    readonly path: string,
    /**
     * Whether this window opened the session. A window that only follows it (a manager in a
     * window of its own) does not close it, and does not keep the pages.
     */
    private readonly owner = true,
  ) {
    this.spell = new DocumentSpell(backend, session);
  }

  /**
   * Opens the document at a path. `author` signs tracked changes and comments.
   * Throws `CallFailed` with the reason when it cannot be opened, and with `notDocument`
   * when the path is a presentation: its session is closed again.
   */
  static async open(backend: Backend, path: string, author: string, notDocument: string): Promise<OpenDocument> {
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
    open.spell.start();
    const hear = (push: Push) => {
      if (push.session === open.session) open.receive(push.event);
    };
    early.forEach(hear);
    open.stop = backend.listen(hear);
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
  flush(): void {
    this.unsent?.();
  }

  /** Reads the document again from its file, dropping what was not saved. */
  reload(): void {
    this.outside = "Nothing";
    this.ask({ type: "Reload", value: { session: this.session } });
  }

  /** Takes the recovered work as the document, or drops it. */
  recover(take: boolean): void {
    this.recovery = false;
    this.ask({ type: "Recover", value: { session: this.session, take } });
  }

  /** Writes the pages as a PDF file. Resolves when the file is written. */
  async exportPdf(path: string): Promise<void> {
    this.flush();
    const reply = await this.backend.call({ type: "ExportPdf", value: { session: this.session, path } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }

  /**
   * Writes the document in another format: at a folder for a format made of several
   * files (a Typst project), at a file otherwise. Gives what could not be written as
   * the document has it (nothing, most often). Throws `CallFailed` with the reason.
   */
  async exportAs(format: ExportFormat, path: string): Promise<Diagnostic[]> {
    this.flush();
    const reply = await this.backend.call({ type: "Export", value: { session: this.session, format, path } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "Exported" ? reply.value : [];
  }

  /** The headings of the document, in order. */
  async outline(): Promise<OutlineEntry[]> {
    const reply = await this.backend.call({ type: "Outline", value: { session: this.session } });
    return reply.type === "Outline" ? reply.value : [];
  }

  /**
   * What can complete a name being typed after `@` (labels, works, acronyms), or in
   * a formula (notations).
   */
  async complete(typed: string, formula = false): Promise<Offer[]> {
    const reply = await this.backend.call({ type: "Complete", value: { session: this.session, typed, formula } });
    return reply.type === "Offers" ? reply.value : [];
  }

  /** Reads a formula written in LaTeX as Typst math. */
  readLatex(latex: string): Promise<LatexFormula | null> {
    return readLatex(this.backend, latex);
  }

  /** A block as it is now; `null` when the document has no such block any more. */
  async block(id: BlockId): Promise<Block | null> {
    const reply = await this.backend.call({ type: "Block", value: { session: this.session, block: id } });
    return reply.type === "Block" ? reply.value : null;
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

  /** Every place where some words are, in the order of the document. */
  async find(query: Query): Promise<Span[]> {
    const reply = await this.backend.call({ type: "Find", value: { session: this.session, query } });
    return reply.type === "Found" ? reply.value : [];
  }

  /** The title block and the layout of the document. */
  async whole(): Promise<{ meta: Metadata; layout: Layout } | null> {
    const reply = await this.backend.call({ type: "Whole", value: { session: this.session } });
    return reply.type === "Whole" ? reply.value : null;
  }

  /** The layouts a document can start from, the usual one first. */
  async bases(): Promise<Layout[]> {
    const reply = await this.backend.call({ type: "Bases" });
    return reply.type === "Bases" ? reply.value : [];
  }

  /** The tracked changes and the comments of the document. */
  async review(): Promise<Review | null> {
    const reply = await this.backend.call({ type: "Review", value: { session: this.session } });
    return reply.type === "Review" ? reply.value : null;
  }

  /** The works of the bibliography, with where each is cited. */
  async works(): Promise<Works | null> {
    const reply = await this.backend.call({ type: "Works", value: { session: this.session } });
    return reply.type === "Works" ? reply.value : null;
  }

  /**
   * Adds, changes, deletes, duplicates, renames or imports works (one step of undo). `file`
   * is the bibliography file; leave it out for the file the work is in, or the first.
   * Throws `CallFailed` with the reason when it cannot be done.
   */
  async changeWorks(change: BibChange, file: string | null = null): Promise<WorkChanged> {
    this.flush();
    const reply = await this.backend.call({
      type: "ChangeWorks",
      value: { session: this.session, file, change },
    });
    if (reply.type === "WorksChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The person's master library, as summaries; `reload` reads its file again. */
  async library(reload = false): Promise<LibraryView | null> {
    const reply = await this.backend.call({ type: "Library", value: { session: this.session, reload } });
    return reply.type === "Library" ? reply.value : null;
  }

  /**
   * Changes the library file or the setting that names it (not a step of undo). Throws
   * `CallFailed` with the reason when it cannot be done.
   */
  async changeLibrary(change: LibraryChange): Promise<LibraryChanged> {
    this.flush();
    const reply = await this.backend.call({ type: "ChangeLibrary", value: { session: this.session, change } });
    if (reply.type === "LibraryChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** Asks the person for a master file; `null` when they change their mind or this backend cannot ask. */
  async chooseLibrary(kind: MasterKind): Promise<string | null> {
    return (await this.backend.chooseLibrary?.(kind)) ?? null;
  }

  /**
   * Sets a master file (the `.bib` library or the notations file), or clears the setting
   * with `null`; the session reads it. Throws `CallFailed` with the reason.
   */
  async setLibrary(kind: MasterKind, path: string | null): Promise<void> {
    const reply = await this.backend.call({ type: "ChooseLibrary", value: { session: this.session, kind, path } });
    if (reply.type !== "LibraryChanged") throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The person's master notations file, as summaries; `reload` reads its file again. */
  async notationLibrary(reload = false): Promise<NotationLibraryView | null> {
    const reply = await this.backend.call({ type: "NotationLibrary", value: { session: this.session, reload } });
    return reply.type === "NotationLibrary" ? reply.value : null;
  }

  /**
   * Sends entries of the document to the master notations file (not a step of undo). Throws
   * `CallFailed` with the reason when it cannot be done.
   */
  async changeNotationLibrary(change: NotationLibraryChange): Promise<LibraryChanged> {
    this.flush();
    const reply = await this.backend.call({ type: "ChangeNotationLibrary", value: { session: this.session, change } });
    if (reply.type === "LibraryChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The notations and acronyms, with where each is used; `null` when they cannot be read. */
  async notations(): Promise<Notations | null> {
    const reply = await this.backend.call({ type: "Notations", value: { session: this.session } });
    return reply.type === "Notations" ? reply.value : null;
  }

  /**
   * Adds, changes, renames, deletes, duplicates, moves or imports notations (one step of
   * undo). A new name changes the formulas and the text that use the old one. Throws
   * `CallFailed` with the reason when it cannot be done.
   */
  async changeNotations(change: NotationChange): Promise<NotationsChanged> {
    this.flush();
    const reply = await this.backend.call({ type: "ChangeNotations", value: { session: this.session, change } });
    if (reply.type === "NotationsChanged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** Draws symbols as they print, each an SVG; `null` for one that cannot be drawn. */
  async drawSymbols(symbols: Spelled[]): Promise<(string | null)[]> {
    const reply = await this.backend.call({ type: "DrawSymbols", value: { symbols } });
    return reply.type === "Drawn" ? reply.value : symbols.map(() => null);
  }

  /** Reads the macros and acronyms of a LaTeX preamble: what accepting each would do. */
  async readPreamble(text: string): Promise<MacroReview[]> {
    const reply = await this.backend.call({ type: "ReadPreamble", value: { session: this.session, text } });
    if (reply.type === "PreambleRead") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no answer");
  }

  /** The versions of the document; `null` when they cannot be read. */
  async versions(): Promise<VersionList | null> {
    const reply = await this.backend.call({ type: "Versions", value: { session: this.session } });
    return reply.type === "Versions" ? reply.value : null;
  }

  /**
   * Saves the document, then keeps it as it is as a version, with a note. Gives the
   * list with the new version first. Throws `CallFailed` with the reason when no
   * version was made (nothing changed since the last one).
   */
  async saveVersion(note: string): Promise<VersionList> {
    this.flush();
    const signer = { name: this.author, email: "" };
    const reply = await this.backend.call({ type: "SaveVersion", value: { session: this.session, note, signer } });
    if (reply.type === "Versions") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no versions");
  }

  /**
   * Brings a version back as the document. The document as it is now is kept as a
   * version first, so nothing is lost. Gives the new list.
   */
  async restoreVersion(version: VersionId): Promise<VersionList> {
    this.flush();
    const signer = { name: this.author, email: "" };
    const value = { session: this.session, version, signer };
    const reply = await this.backend.call({ type: "RestoreVersion", value });
    if (reply.type === "Versions") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no versions");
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

  /** Says where the document is shared: an address on a git host, or a folder. */
  async shareWith(place: string): Promise<VersionList> {
    const reply = await this.backend.call({ type: "ShareWith", value: { session: this.session, place } });
    if (reply.type === "Versions") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no versions");
  }

  /**
   * Sends the versions of the document to the place it is shared with; what is not
   * in a version yet is saved as one first. Gives "NeedsKey" when the shared place
   * asks who is there.
   */
  async sendVersions(key: Access): Promise<VersionList | "NeedsKey"> {
    this.flush();
    const signer = { name: this.author, email: "" };
    const reply = await this.backend.call({ type: "Send", value: { session: this.session, key, signer } });
    if (reply.type === "Versions") return reply.value;
    if (reply.type === "NeedsKey") return "NeedsKey";
    throw new CallFailed(reply.type === "Failed" ? reply.value : "not sent");
  }

  /**
   * Receives what the co-authors sent: their changes show as tracked changes under
   * their name. Gives "NeedsKey" when the shared place asks who is there.
   */
  async receiveChanges(key: Access): Promise<Received | "NeedsKey"> {
    this.flush();
    const signer = { name: this.author, email: "" };
    const reply = await this.backend.call({ type: "Receive", value: { session: this.session, key, signer } });
    if (reply.type === "Received") return reply.value;
    if (reply.type === "NeedsKey") return "NeedsKey";
    throw new CallFailed(reply.type === "Failed" ? reply.value : "not received");
  }

  /**
   * Merges a Word file a co-author sent back: what they changed shows as tracked
   * changes under their name. Gives their name, how many places both changed, and what
   * was not understood in the file.
   */
  async mergeWord(path: string): Promise<{ from: string; conflicts: number; remarks: Diagnostic[] }> {
    this.flush();
    const reply = await this.backend.call({ type: "MergeWord", value: { session: this.session, path } });
    if (reply.type === "Merged") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "not merged");
  }

  /**
   * Makes a picture part of the document (it is copied into the document's folder
   * unless it is there already) and gives the path a figure names it by.
   */
  async addPicture(path: string): Promise<string> {
    const reply = await this.backend.call({ type: "AddPicture", value: { session: this.session, path } });
    if (reply.type === "Path") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no path");
  }

  /**
   * Makes a new, empty drawing in the document's folder and gives the path a figure
   * names it by (`figures/drawing-1.drawing`).
   */
  async addDrawing(): Promise<string> {
    const reply = await this.backend.call({ type: "AddDrawing", value: { session: this.session } });
    if (reply.type === "Path") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no path");
  }

  /** Has the pages typeset again: a drawing of the document was saved. */
  refresh(): void {
    this.ask({ type: "Refresh", value: { session: this.session } });
  }

  /** The document as source: its Markdown, as it would be saved now. */
  async source(): Promise<string> {
    const reply = await this.backend.call({ type: "Source", value: { session: this.session } });
    return reply.type === "Source" ? reply.value : "";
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

  /** Takes in what the session says. */
  private receive(event: Event): void {
    switch (event.type) {
      case "Delta": {
        const delta = event.value;
        // A manager in a window of its own has no use for the pages.
        if (this.owner) this.pages = mergePages(this.pages, delta);
        this.diagnostics = delta.diagnostics;
        this.counts = delta.counts;
        this.modified = delta.modified;
        this.undoName = delta.undo;
        this.redoName = delta.redo;
        this.revision = delta.revision;
        if (this.owner) this.spell.receive(delta.misspelt);
        break;
      }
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
