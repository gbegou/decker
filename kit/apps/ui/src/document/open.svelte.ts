// An open document, as a window sees it.
//
// The document itself lives on the Rust side, in a *session*. This class is the
// window's end of it: it sends what the person does (keys, clicks, commands) and keeps
// what the session answers (pages, the caret, problems) for the components to draw.
//
// The fields marked `$state` are Svelte "runes": a component that reads one is drawn
// again when it changes. That is why this file is called `.svelte.ts`.

import type { Backend } from "../backend/backend";
import { CallFailed } from "../backend/backend";
import { messageOf } from "../diagnosis/lines";
import { nameOf } from "../settings/settings";
import { localeOfNew } from "../words/language.svelte";
import { say } from "../words/words";
import { figureOf } from "./figures";
import type { Access } from "../wire/Access";
import type { Call } from "../wire/Call";
import type { Version } from "../wire/Version";
import type { Block } from "../wire/Block";
import type { BlockId } from "../wire/BlockId";
import type { ChaptersKept } from "../wire/ChaptersKept";
import type { Command } from "../wire/Command";
import type { Edition } from "../wire/Edition";
import type { Counts } from "../wire/Counts";
import type { Delta } from "../wire/Delta";
import type { Diagnostic } from "../wire/Diagnostic";
import type { Event } from "../wire/Event";
import type { Input } from "../wire/Input";
import type { EchoDelta } from "../wire/EchoDelta";
import type { EchoPage } from "../wire/EchoPage";
import type { SessionId } from "../wire/SessionId";
import type { Now } from "../wire/Now";
import type { OpenedChapter } from "../wire/OpenedChapter";
import type { Shown } from "../wire/Shown";
import type { Push } from "../wire/Push";
import type { Text } from "../wire/Text";
import type { UsePlace } from "../wire/UsePlace";
import { base64Of, pictureName } from "../slides/pictures";
import { pictureScale } from "../slides/width";
import { picturesIn, planPaste, type PasteMode } from "./clipboard";
import { readLatex } from "./latex";
import { openSession } from "../session/openFile.svelte";
import { DocumentCalls } from "./calls";
import { EditionView } from "./editions.svelte";
import { LabelMarks } from "./labelMarks.svelte";
import { mergePages, PIXELS_PER_POINT, type HeldPage } from "./pages";
import { cellOf } from "./tables";
import type { ShownComparison } from "./comparison";
import { signed } from "./versions";
import { loadComputerFonts, loadFonts } from "./fonts.svelte";
import { FoundMarks } from "./found.svelte";
import { DocumentSpell } from "./spell.svelte";

/**
 * What decker last put on the clipboard. The clipboard of the system only says "text":
 * comparing with this tells source copied from a document here from text copied in
 * another program.
 */
let copied: string | null = null;

/** The most entries that a paste cites at once: more is a bibliography, not a citation. */
const MOST_CITED = 5;

/** How long the pages may be taking shape before the status bar says so, in milliseconds. */
const SLOW = 1500;

export class OpenDocument extends DocumentCalls {
  /** The pages. `undefined` where a page has not arrived yet. */
  pages = $state.raw<(HeldPage | undefined)[]>([]);
  /** What was just typed, over the pages of a long document that is not typeset again yet (see `sheet.ts`). */
  patches = $state.raw<ReadonlyMap<number, EchoPage>>(new Map());
  /** Whether a long document is taking more than a moment to be laid out: its pages are not all there or right. */
  laying = $state(false);
  /** The selection as the session last described it: caret, boxes, style. */
  shown = $state.raw<Shown | null>(null);
  /** How long the document is; `null` until it is known, which is not the same as empty. */
  counts = $state.raw<Counts | null>(null);
  /** Whether the numbers of sections, formulas and figures wait until they are updated. */
  numbersOnDemand = $state(false);
  /** How many chapters there are, and how many are kept in files of their own. */
  chapters: ChaptersKept = $state({ all: 0, in_files: 0 });
  /** Whether they do, and the pages print some that are no longer right. */
  oldNumbers = $state(false);
  /**
   * Whether this is a Typst project: it is edited as source only, the pages are
   * there to look at.
   */
  sourceOnly = false;
  /** The chapter, when only one is open, in a file of its own; `null` for a whole document. */
  chapter: OpenedChapter | null = null;
  /** The timer that says the pages take long: see `SLOW`. */
  private slow: ReturnType<typeof setTimeout> | null = null;

  /** Misspelled words, suggestions and the person's answers to them. */
  readonly spell: DocumentSpell;
  /** The marks under what the find bar found. */
  readonly found: FoundMarks;
  /** The labels in the margin of the pages, while they show. */
  readonly labels: LabelMarks;
  /** The edition the pages are seen in. */
  readonly edition: EditionView;

  private constructor(
    backend: Backend,
    session: SessionId,
    path: string,
    /**
     * Whether this window opened the session. A window that only follows it (a manager in a
     * window of its own) does not close it, and does not keep the pages.
     */
    private readonly owner = true,
  ) {
    super(backend, session, path);
    this.spell = new DocumentSpell(backend, session);
    this.found = new FoundMarks(backend, session);
    this.labels = new LabelMarks(backend, session);
    this.edition = new EditionView(backend, session);
  }

  /**
   * Opens the document at a path. `author` signs tracked changes and comments.
   * Throws `CallFailed` with the reason when it cannot be opened, and with `notDocument`
   * when the path is a presentation: its session is closed again.
   */
  static async open(
    backend: Backend,
    path: string,
    author: string,
    notDocument: string,
  ): Promise<OpenDocument> {
    return openSession(backend, { type: "Open", value: { path, author } }, async (reply, early) => {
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
      open.chapter = reply.value.chapter;
      open.author = author;
      open.spell.start();
      open.hear(early);
      // Until the window has measured what it shows: enough for the tallest.
      open.look(0, 2);
      return open;
    });
  }

  /** A document another window opened, heard here too: see `follow` in `session/follow.ts`. */
  static following(backend: Backend, session: SessionId, path: string, early: Push[]): OpenDocument {
    const follower = new OpenDocument(backend, session, path, false);
    follower.hear(early);
    return follower;
  }

  /**
   * Makes a new document in a folder, with a title, or an exam with a first question. Throws `CallFailed` with the
   * reason when it cannot (there is a document in the folder already).
   */
  static async create(backend: Backend, path: string, title: string, exam = false, template: string | null = null): Promise<void> {
    const reply = await backend.call({ type: "Create", value: { path, title, locale: localeOfNew(), exam, template } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }

  /**
   * The name to propose for a copy of a shared document: that of the document. `null` when the
   * place asks who is there.
   */
  static async sharedName(backend: Backend, place: string, key: Access): Promise<string | null> {
    const reply = await backend.call({ type: "SharedName", value: { place, key } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "SharedName" ? reply.value : null;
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

  protected override takeShown({ shown }: Now): void {
    if (shown) this.shown = shown;
  }

  /** The name of a chapter open alone, for what is exported of it: `tank` for `chapters/tank.md`; else that of the document. */
  get partName(): string {
    const file = this.chapter?.file.split("/").pop();
    return file ? file.replace(/\.[^.]+$/, "") : this.name;
  }

  /** The name of the document, from a chapter too. */
  override get name(): string {
    return nameOf(this.chapter?.main ?? this.path);
  }

  /** What the title of the window says: the document, after the file of the chapter when one is open alone. */
  get title(): string {
    const file = this.chapter?.file.split("/").pop();
    return file ? `${file} — ${this.name}` : this.name;
  }

  /** What to open to have a chapter alone, from its file (`chapters/tank.md`): one inside a `.dkw` file has a path too. */
  pathOf(file: string): string {
    return `${/\.dkw$/i.test(this.path) ? this.path : this.folder}/${file}`;
  }

  /** Passes on what the person did: a key, typed text, a click. */
  input(input: Input): void {
    const send = () => this.ask({ type: "Input", value: { session: this.session, input } });
    // What a field of a panel says is never dropped, wherever a command still waited for takes the keyboard.
    if (input.type === "SetAtom" || input.type === "SetOnly") this.order.change(send);
    else this.order.send(send);
  }

  /** The edition the pages show, `null` while nothing is dimmed. */
  override get seen(): string | null {
    return this.edition.chosen;
  }

  override async editions(): Promise<Edition[]> {
    return (await this.editionsAndPoints()).editions;
  }

  /** The same, with the points each prints, added up, by its id. */
  async editionsAndPoints(): Promise<{ editions: Edition[]; points: Partial<Record<string, number>> }> {
    if (this.sourceOnly) return { editions: [], points: {} };
    const reply = await this.backend.call({ type: "Editions", value: { session: this.session } });
    return reply.type === "Editions" ? reply.value : { editions: [], points: {} };
  }

  /**
   * Says which pages are on the screen, first and last: only their pictures are sent. `scale`: for how many
   * pixels a point the photos and plots in them are made (`pictureScale`); as at 100 % when nothing says it.
   */
  look(first: number, last: number, scale = pictureScale(PIXELS_PER_POINT)): void {
    const pages = { first: Math.max(0, first), last: Math.max(0, last), scale };
    // Nothing the person asked: a failure is in the log, not in the window.
    void this.backend.call({ type: "Look", value: { session: this.session, ...pages } }).catch(() => {});
  }

  /** Runs an editing command: what a panel or a menu does. */
  run(command: Command): void {
    this.order.change(() => {
      const selection = this.shown?.selection;
      const before = selection?.type === "Text" ? selection.value.focus : null;
      this.ask({ type: "Run", value: { session: this.session, command, before } });
    });
  }

  /** Has the fonts for formulas of the computer offered with the others: the panel of the layout asks for it. */
  offerComputerFonts(): void {
    void loadComputerFonts(this.backend).catch(() => {});
  }

  /**
   * Copies a font for formulas of the computer into the document's `fonts` folder, then does `chosen`, which names it
   * in the layout. When it cannot be copied, `refused` says why and nothing is chosen.
   */
  takeFont(family: string, chosen: () => void): void {
    const copy = async (): Promise<void> => {
      const reply = await this.backend.call({ type: "AddComputerFont", value: { session: this.session, family } });
      if (reply.type !== "Path") throw new CallFailed(reply.type === "Failed" ? reply.value : "no path");
      this.order.part(chosen);
      void loadFonts(this.backend, this.session).catch(() => {});
    };
    this.underway = copy().catch((error: unknown) => (this.refused = say("fields.fontNotCopied", { font: family, why: messageOf(error) })));
  }

  /**
   * Puts the selection on the clipboard: as source for decker, with its HTML beside it for
   * other programs. What the edition seen dims is left out, but for `whole`. Gives whether there was something to copy.
   */
  async copy(whole = false): Promise<boolean> {
    const reply = await this.backend.call({ type: "CopyRich", value: { session: this.session, ...(whole || !this.seen ? {} : { edition: this.seen }) } });
    if (reply.type !== "CopiedRich" || reply.value === null) return false;
    copied = reply.value.source;
    const { source, html, left } = reply.value;
    const isThere = await this.onClipboard(this.backend.copyRich ? this.backend.copyRich(source, html) : this.backend.copy(source));
    if (isThere) this.sayLeftOut(left);
    return isThere;
  }

  /** Copies all of the selection, then removes it. */
  async cut(): Promise<void> {
    if (await this.copy(true)) this.input({ type: "Key", value: { key: "Delete", extend: false, word: false } });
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
    else if (plan.type === "html") {
      this.ask({ type: "PasteHtml", value: { session: this.session, html: plan.html } });
      const left = picturesIn(plan.html);
      if (left > 0) this.told = say("paste.picturesLeft", { count: left });
    }
    else if (plan.type === "picture") await this.pastePicture(plan.picture).catch(() => {});
    else if (plan.type === "entries") await this.importBibEntries(plan.text, true);
    else if (plan.type === "latex") await this.pasteLatex(plan.text);
  }

  /** Puts a formula written in LaTeX at the caret: in the line, or as an equation when it is displayed. */
  private async pasteLatex(latex: string): Promise<void> {
    const formula = await this.readLatex(latex);
    if (!formula) return;
    const { source, numbered } = formula;
    if (formula.display) this.input({ type: "PutBlock", value: { type: "Equation", value: { source, numbered, alt: "", aligned: false, lettered: false } } });
    else this.input({ type: "Put", value: [{ kind: { type: "Math", value: { source } }, revision: null, comments: [] }] });
  }

  /**
   * Adds the entries of a bibliography file to the document, and says how many. `cite` also cites
   * them at the caret: a record copied from a journal's page and pasted in a sentence.
   */
  async importBibEntries(text: string, cite = false): Promise<void> {
    try {
      const report = (await this.changeBibEntries({ type: "Import", value: { text } })).import;
      const [added, there] = [report?.added ?? [], report?.duplicates ?? []];
      this.told = say("entries.imported", { added: added.length, there: there.length });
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
    this.input({ type: "PutBlock", value: figureOf(source) });
  }

  /**
   * What changed since a version, and the pages that show it, to be closed when they were read. `null` when nothing
   * changed. The document stays as it is. Throws `CallFailed` with the reason when the version cannot be read.
   */
  async compareWith(version: Version): Promise<ShownComparison | null> {
    this.flush();
    // The comparison goes aside of the other calls, as it is long. One of them is waited for, so that what was
    // typed is in it.
    await this.versions.list();
    const call: Call = { type: "CompareVersion", value: { session: this.session, version: version.id } };
    return openSession(this.backend, call, (reply, early) => {
      if (reply.type !== "Compared") throw new CallFailed(reply.type === "Failed" ? reply.value : "no comparison");
      const { session, ...found } = reply.value;
      if (session === null) return null;
      const pages = new OpenDocument(this.backend, session, this.path);
      pages.hear(early);
      pages.look(0, 2);
      return { ...found, since: [version.note, signed(version)].filter((part) => part !== "").join(", "), pages };
    });
  }

  /** Has the pages typeset again: a drawing of the document was saved. */
  refresh(): void {
    this.ask({ type: "Refresh", value: { session: this.session } });
  }

  /**
   * Keeps chapters in files of their own (`true`), or in the main file: those whose headings are
   * given, or all of them. The files change when the document is saved.
   */
  keepChapters(inFiles: boolean, chapters: BlockId[] = []): void {
    this.run({ type: inFiles ? "KeepInFiles" : "KeepInMain", value: { chapters } });
  }

  /** Brings the numbers of sections, formulas and figures up to date, where they wait for that. */
  updateNumbers(): void {
    this.order.send(() => this.ask({ type: "UpdateNumbers", value: { session: this.session } }));
  }

  /**
   * What to do to show the place of a problem (its block, or its stretch of text);
   * `null` when it has no place in the document.
   */
  reach(problem: Diagnostic): (() => void) | null {
    const place = problem.place;
    if (place.type === "Block") return () => this.input({ type: "Select", value: { type: "Block", value: place.value } });
    if (place.type !== "Text") return null;
    const { block, part, start, end } = place.value;
    const value = { anchor: { block, part, offset: start }, focus: { block, part, offset: end } };
    return () => this.input({ type: "Select", value: { type: "Text", value } });
  }

  putInline(content: Text): void {
    this.input({ type: "Put", value: content });
  }

  goToUse(at: UsePlace): void {
    if (at.type === "Document") this.input({ type: "Select", value: { type: "Text", value: { anchor: at.value, focus: at.value } } });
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

  /** Takes in the pages of a delta or an echo, with what to draw over them. */
  private takePages(delta: Delta | EchoDelta, patches: EchoPage[]): void {
    // A manager in a window of its own has no use for the pages.
    if (this.owner) {
      this.pages = mergePages(this.pages, delta);
      this.patches = new Map(patches.map((patch) => [patch.index, patch]));
    }
    this.heard(delta.modified);
    this.numbersOnDemand = delta.numbers_on_demand;
    this.oldNumbers = delta.old_numbers;
    this.chapters = delta.chapters;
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
  protected override receive(event: Event): void {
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
        this.described();
        break;
      default:
        super.receive(event);
    }
  }
}
