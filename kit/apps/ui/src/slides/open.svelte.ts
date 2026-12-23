// An open presentation, as a window sees it: the twin of `OpenDocument` for slides.
//
// The presentation lives on the Rust side, in a session. This class is the window's
// end of it: it sends selections and editing commands, and keeps what the session
// answers for the components to draw:
//
// - the order of the slides and their pages, kept by slide (`SlideDelta`);
// - the slide shown, what is selected and the frames of its elements, and the caret in
//   a text (`SlideShown`);
// - the presentation itself, whole (`SlidesModel`), asked again each time the revision
//   moves, for the panels and the sorter;
// - remarks, whether it is saved, what undo and redo would do.
//
// The fields marked `$state` are Svelte "runes": a component that reads one is drawn
// again when it changes. That is why this file is called `.svelte.ts`.

import type { EntrySummary } from "../wire/EntrySummary";
import type { Spelled } from "../wire/Spelled";
import type { Query } from "../wire/Query";
import type { SlideSpan } from "../wire/SlideSpan";
import { VersionCalls } from "../document/versions";
import { Unsent } from "../document/unsent";
import type { Backend } from "../backend/backend";
import { naturalSize } from "./crop";
import { CallFailed } from "../backend/backend";
import { messageOf } from "../diagnosis/lines";
import { InOrder } from "../document/order";
import { readLatex } from "../document/latex";
import { looksLikeWorks, textOf } from "../document/plain";
import { nameOf } from "../settings/settings";
import { showLibrary } from "../library/open.svelte";
import type { MasterKind } from "../wire/MasterKind";
import type { Call } from "../wire/Call";
import type { Clipboard } from "../wire/Clipboard";
import type { Container } from "../wire/Container";
import type { Diagnostic } from "../wire/Diagnostic";
import type { Element } from "../wire/Element";
import type { ElementFrame } from "../wire/ElementFrame";
import type { ExportFormat } from "../wire/ExportFormat";
import type { ElementId } from "../wire/ElementId";
import type { Event } from "../wire/Event";
import type { Offer } from "../wire/Offer";
import type { Outside } from "../wire/Outside";
import type { PageView } from "../wire/PageView";
import type { Presentation } from "../wire/Presentation";
import type { Push } from "../wire/Push";
import type { SessionId } from "../wire/SessionId";
import type { Size } from "../wire/Size";
import type { SlideCommand } from "../wire/SlideCommand";
import type { SlideDelta } from "../wire/SlideDelta";
import type { SlideId } from "../wire/SlideId";
import type { SlideLayers } from "../wire/SlideLayers";
import type { SlidesPdf } from "../wire/SlidesPdf";
import type { SlideSelection } from "../wire/SlideSelection";
import type { SlideInput } from "../wire/SlideInput";
import type { SlideShown } from "../wire/SlideShown";
import type { TextShown } from "../wire/TextShown";
import { say } from "../words/words";
import { findElement, findSlide } from "./model";
import { mergeSlidePages } from "./pages";
import { placePicture } from "./pictures";
import { clicksOf } from "./present";
import { designOf, onSlide, sameContainer } from "./selection";
import { SlideSpell } from "./spell.svelte";
import type { SlideSource } from "./source";

/**
 * What decker last copied: the copy as the session gave it, and the same as plain
 * text. The clipboard of the system only holds the text: when it still holds this
 * text, a paste takes the copy (with its elements and styles), not the text.
 */
let copied: { clipboard: Clipboard; plain: string } | null = null;

/** The size of a slide when nothing says otherwise: 16:9, as a new presentation has. */
const USUAL_SIZE: Size = { width: 960, height: 540 };

export class OpenPresentation implements SlideSource {
  /** The slides, in order. */
  slides = $state.raw<SlideId[]>([]);
  /** The page of each slide, once it has arrived. */
  pages = $state.raw<Map<SlideId, PageView>>(new Map());
  /** The page of the layout or the theme being edited, as the session last sent it. */
  designPage = $state.raw<PageView | null>(null);
  /** What is selected and the frames of the slide shown, as the session last said. */
  shown = $state.raw<SlideShown | null>(null);
  /** The presentation, whole, as it was at the revision `modelRevision`. */
  model = $state.raw<Presentation | null>(null);
  /** The revision the model is of. */
  modelRevision = $state(-1);
  /** What there is to say about the presentation, the most serious first. */
  diagnostics = $state.raw<Diagnostic[]>([]);
  /** Whether the session holds changes that it has not written in the folder of the presentation. */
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
  /** The number of the state of the presentation: it grows with every change. */
  revision = $state(0);
  /** Why the last thing asked was refused, until the next thing asked. */
  refused = $state<string | null>(null);
  /** What the last thing asked did, when nothing on the slide shows it; until the person closes it. */
  told = $state<string | null>(null);
  /** Whether unsaved work of an earlier run waits for the person to decide. */
  recovery = $state(false);
  /** What happened to the file outside decker, until the person has seen it. */
  outside = $state<Outside>("Nothing");

  /**
   * The slide viewed at a click of its builds on the canvas, and that click; `null` when it
   * is shown with everything on it. See `viewedClick`.
   */
  private viewed = $state<{ slide: SlideId; click: number } | null>(null);

  /** The name of the person: it signs what is signed. */
  author = "";

  /** Called each time the session says it saved: a drawing's document then shows it again. */
  onsaved: (() => void) | null = null;

  /** What its fields hold back until a pause in the typing. */
  readonly unsent = new Unsent();
  /** Stops listening to the pushes. */
  private stop: () => void = () => {};
  /** Whether the model is being asked for now. */
  private pulling = false;
  /**
   * How many selections were asked for and not yet answered. While one is on its way,
   * what the session says of an earlier one is out of date: a text left with Escape
   * must not open again because the answer to typing in it comes after.
   */
  private selecting = 0;

  /** Spelling: the misspelt words and the calls about them. */
  readonly spell: SlideSpell;
  /** Its versions. */
  readonly versions: VersionCalls;
  /** Those waiting for the next description of the selection: see `nextShown`. */
  private shownWaiting: (() => void)[] = [];
  /** The folder the files of the presentation are in: its own for a folder, the working folder for a `.dks` file. */
  folder = "";
  /** Whether someone else changed the file since it was opened here, with unsaved work here: saving does not write it. */
  fileChanged = $state(false);

  private constructor(
    private backend: Backend,
    /** The number of the session. */
    readonly session: SessionId,
    /** Where the presentation is. */
    readonly path: string,
  ) {
    this.spell = new SlideSpell(backend, session);
    this.versions = new VersionCalls(backend, this);
  }

  /**
   * Resolves when the session next describes the selection (after a click or a key), or
   * after `patience` milliseconds if it does not: for a menu that opens where a click put
   * the caret.
   */
  nextShown(patience = 400): Promise<void> {
    return new Promise((resolve) => {
      const done = () => {
        clearTimeout(timer);
        resolve();
      };
      const timer = setTimeout(done, patience);
      this.shownWaiting.push(done);
    });
  }

  /**
   * Opens the presentation at a path (its folder, or its `presentation.toml`).
   * Throws `CallFailed` with the reason when it cannot be opened, or when what is
   * there is a document and not a presentation. `copied` is the open presentation this one
   * was just saved from, if it was: see `showsMeanwhile`.
   */
  static async open(
    backend: Backend,
    path: string,
    author: string,
    notPresentation: string,
    copied: OpenPresentation | null = null,
  ): Promise<OpenPresentation> {
    return OpenPresentation.opening(backend, { type: "Open", value: { path, author } }, path, author, notPresentation, copied);
  }

  /**
   * Opens a drawing of an open document (a presentation of one slide in its folder,
   * named as its figure names it) in a session of its own, to edit it on the canvas.
   */
  static async openDrawing(backend: Backend, document: SessionId, source: string, author: string): Promise<OpenPresentation> {
    const call: Call = { type: "OpenDrawing", value: { session: document, source, author } };
    return OpenPresentation.opening(backend, call, source, author, source);
  }

  /** Makes a call that opens a presentation, and listens to its session. */
  private static async opening(
    backend: Backend,
    call: Call,
    path: string,
    author: string,
    notPresentation: string,
    copied: OpenPresentation | null = null,
  ): Promise<OpenPresentation> {
    // The first pages may be pushed before the answer to "open" is handled: pushes are
    // kept from now, and those of this session are read once its number is known.
    const early: Push[] = [];
    const stopEarly = backend.listen((push) => early.push(push));
    const reply = await backend.call(call);
    stopEarly();
    if (reply.type !== "Opened") throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
    if (reply.value.kind !== "Presentation") {
      await backend.call({ type: "Close", value: { session: reply.value.session } });
      throw new CallFailed(notPresentation);
    }
    const open = new OpenPresentation(backend, reply.value.session, path);
    open.recovery = reply.value.recovery;
    open.folder = reply.value.folder;
    open.author = author;
    if (copied) open.showsMeanwhile(copied);
    open.spell.start();
    const hear = (push: Push) => {
      if (push.session === open.session) open.receive(push.event);
    };
    early.forEach(hear);
    open.stop = backend.listen(hear);
    void open.pull();
    return open;
  }

  /**
   * Shows what another presentation shows until the session of this one sends its own slides: this
   * one is a copy of it, and nobody is to see their work gone, even for a moment. Nothing is
   * selected in it, so that no key reaches an element by the number it had in the other.
   */
  private showsMeanwhile(other: OpenPresentation): void {
    this.slides = other.slides;
    this.pages = other.pages;
    this.model = other.model;
    this.shown = other.shown && { ...other.shown, revision: 0, selection: { type: "Nothing" }, text: null };
  }

  /** Makes a new presentation in a folder, with a title and a theme of that name. */
  static async create(backend: Backend, path: string, title: string, theme: string): Promise<void> {
    const reply = await backend.call({ type: "CreatePresentation", value: { path, title, theme } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }

  /**
   * Reads a PowerPoint file as a new presentation in the folder `path`. Gives what was
   * not understood; throws `CallFailed` with the reason when it cannot be read.
   */
  static async importFrom(backend: Backend, source: string, path: string): Promise<Diagnostic[]> {
    const reply = await backend.call({ type: "Import", value: { source, path } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "Imported" ? reply.value : [];
  }

  /** The name of the presentation: its folder's name. */
  get name(): string {
    return nameOf(this.path);
  }

  /** The slide shown on the canvas; `null` when none is. */
  get slide(): SlideId | null {
    return this.shown?.slide ?? null;
  }

  /** The rank of the slide shown among the slides; `null` when none is. */
  get rank(): number | null {
    const at = this.slides.findIndex((id) => id === this.slide);
    return at < 0 ? null : at;
  }

  /** The layout or the theme being edited on the canvas; `null` while a slide is shown. */
  get design(): Container | null {
    return designOf(this.selection);
  }

  /** The page of the slide shown, or of the layout or the theme being edited. */
  get page(): PageView | undefined {
    if (this.design !== null) return this.designPage ?? undefined;
    const slide = this.slide;
    return slide === null ? undefined : this.pages.get(slide);
  }

  /** The frames of the elements of the slide shown, back to front. */
  get frames(): ElementFrame[] {
    return this.shown?.frames ?? [];
  }

  /** What is selected. */
  get selection(): SlideSelection | null {
    return this.shown?.selection ?? null;
  }

  /** The caret and the selected letters of a text being typed, as the session last said. */
  get text(): TextShown | null {
    return this.shown?.text ?? null;
  }

  /** The size of the slides, in points. */
  get size(): Size {
    return this.model?.settings.size ?? USUAL_SIZE;
  }

  /** An element as the presentation last sent has it. */
  element(id: ElementId): Element | null {
    return findElement(this.model, id);
  }

  /** Signs what is signed from now on with a name. */
  setAuthor(author: string): void {
    this.author = author;
    void this.backend.call({ type: "SetAuthor", value: { session: this.session, author } });
  }

  /**
   * Selects something else. Elements of the slide shown, and slides, are chosen at once
   * (a key pressed right after acts on them); what the session says of it follows, with
   * the slide it shows.
   */
  select(selection: SlideSelection): void {
    this.order.send(() => this.selectNow(selection));
  }

  /** Selects, in its turn (see `order`). */
  private selectNow(selection: SlideSelection): void {
    const shown = this.shown;
    if (shown && selection.type === "Elements" && selection.value.container.type === "Slide") {
      if (selection.value.container.value === shown.slide) this.shown = { ...shown, selection };
    } else if (shown && selection.type === "Elements" && sameContainer(selection.value.container, this.design)) {
      this.shown = { ...shown, selection };
    } else if (shown && selection.type === "Slides") {
      this.shown = { ...shown, selection };
    }
    this.selecting += 1;
    this.ask({ type: "SlidesSelect", value: { session: this.session, selection } }, () => {
      // A selection refused is not answered with a `SlideShown`.
      this.selecting = Math.max(0, this.selecting - 1);
    });
  }

  /**
   * The click the slide shown is viewed at on the canvas; `null` when it is shown with
   * everything on it, as when another slide or a layout is shown. It may be one more than
   * its builds have, to make something move at a new click, but no more.
   */
  get viewedClick(): number | null {
    if (!this.viewed || this.viewed.slide !== this.slide || this.clicks === 0) return null;
    return Math.min(this.viewed.click, this.clicks + 1);
  }

  /** Views the slide shown at a click of its builds, or with everything on it (`null`). */
  viewClick(click: number | null): void {
    this.viewed = click === null || this.slide === null ? null : { slide: this.slide, click };
  }

  /** How many clicks the builds of the slide shown take; 0 while a layout is edited. */
  get clicks(): number {
    const slide = this.design === null ? findSlide(this.model, this.slide) : null;
    return slide ? clicksOf(slide) : 0;
  }

  /** Views the click after (1) or before (-1); before the first is the slide with everything on it. */
  stepClick(by: 1 | -1): void {
    const next = (this.viewedClick ?? -1) + by;
    this.viewClick(next < 0 || this.clicks === 0 ? null : Math.min(next, Math.max(this.clicks, this.viewedClick ?? 0)));
  }

  /** Shows a slide, with nothing on it chosen. */
  show(slide: SlideId): void {
    this.select(onSlide(slide));
  }

  /** Shows the slide after (1) or before (-1), if there is one. */
  turn(by: 1 | -1): void {
    const slides = this.model?.slides ?? [];
    const next = slides[slides.findIndex((slide) => slide.id === this.slide) + by];
    if (next && this.design === null && this.slide !== null) this.show(next.id);
  }

  /** Keeps commands behind the keys pressed before them: the app's commands run through it. */
  readonly order = new InOrder(() => this.catchUp());

  /** Asks the session where things stand now, ahead of the slides. */
  private async catchUp(): Promise<void> {
    // The answer would else be that there is nothing to save, just after a key in the source.
    this.flush();
    const reply = await this.backend.call({ type: "Now", value: { session: this.session } });
    if (reply.type !== "Now") return;
    const { slides, modified, undo, redo } = reply.value;
    if (slides) this.shown = slides;
    this.modified = modified;
    this.undoName = undo;
    this.redoName = redo;
  }

  /** Runs an editing command on what is selected. */
  run(command: SlideCommand): void {
    this.order.send(() => this.ask({ type: "SlidesRun", value: { session: this.session, command } }));
  }

  /**
   * Sends a key or a click in the text being typed. Each is answered by a `SlideShown`,
   * as a selection is, so it is counted with the selections on their way.
   */
  input(input: SlideInput): void {
    this.order.send(() => {
      this.selecting += 1;
      this.ask({ type: "SlidesInput", value: { session: this.session, input } }, () => {
        this.selecting = Math.max(0, this.selecting - 1);
      });
    });
  }

  /**
   * What can complete a name being typed after `@` (works, acronyms), or in a formula
   * (notations): the same as in a document.
   */
  async complete(typed: string, formula = false): Promise<Offer[]> {
    const reply = await this.backend.call({ type: "Complete", value: { session: this.session, typed, formula } });
    return reply.type === "Offers" ? reply.value : [];
  }

  /** What the person wrote about these entries: those that have a summary. */
  async summaries(keys: string[]): Promise<EntrySummary[]> {
    const reply = await this.backend.call({ type: "Summaries", value: { session: this.session, keys } });
    return reply.type === "Summaries" ? reply.value : [];
  }

  /** Draws symbols as they print, each an SVG; `null` for one that cannot be drawn. */
  async drawSymbols(symbols: Spelled[]): Promise<(string | null)[]> {
    const reply = await this.backend.call({ type: "DrawSymbols", value: { symbols } });
    return reply.type === "Drawn" ? reply.value : symbols.map(() => null);
  }

  /** Reads a formula written in LaTeX as Typst math; `null` when it cannot. */
  async readLatex(latex: string): Promise<string | null> {
    return (await readLatex(this.backend, latex))?.source ?? null;
  }

  undo(): void {
    this.flush();
    this.order.send(() => this.ask({ type: "SlidesUndo", value: { session: this.session } }));
  }

  redo(): void {
    this.order.send(() => this.ask({ type: "SlidesRedo", value: { session: this.session } }));
  }

  save(): void {
    this.flush();
    // Said to be saved only once the file is: it can be full, held by another program, or changed by someone.
    this.unwritten = this.modified || this.fileChanged;
    this.ask({ type: "Save", value: { session: this.session } }, undefined, () => (this.unwritten = false));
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
   * Keeps a copy of the presentation, as it is now, at `path`: a `.dks` file when it ends so,
   * otherwise a folder, which must not exist yet or be empty. The versions go with it. Throws
   * `CallFailed` with the reason when it cannot.
   */
  async saveAs(path: string): Promise<void> {
    this.flush();
    const reply = await this.backend.call({ type: "SaveAs", value: { session: this.session, path } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }

  /** Has what was typed and not sent yet sent now. */
  flush(): void {
    this.unsent.send();
  }

  /** Every place where some words are, in the slides and their notes. */
  async find(query: Query): Promise<SlideSpan[]> {
    const reply = await this.backend.call({ type: "Find", value: { session: this.session, query } });
    return reply.type === "FoundInSlides" ? reply.value : [];
  }

  /** Reads the presentation again from its file, dropping what was not saved. */
  reload(): void {
    this.outside = "Nothing";
    this.ask({ type: "Reload", value: { session: this.session } }, undefined, () => (this.fileChanged = this.unwritten = false));
  }

  /** Takes the recovered work as the presentation, or drops it. */
  recover(take: boolean): void {
    this.recovery = false;
    this.ask({ type: "Recover", value: { session: this.session, take } });
  }

  /** Puts what is selected on the clipboard. Gives whether there was something. */
  async copy(): Promise<boolean> {
    this.flush();
    const reply = await this.backend.call({ type: "SlidesCopy", value: { session: this.session } });
    if (reply.type !== "SlidesCopied") return false;
    copied = reply.value;
    await this.backend.copy(reply.value.plain);
    return true;
  }

  /** Copies what is selected, then removes it. */
  async cut(): Promise<void> {
    if (await this.copy()) this.run({ type: "Cut" });
  }

  /**
   * Pastes. What decker copied comes back as it was (slides, elements, styled text);
   * text copied in another program is typed where the caret is, or put in a new text
   * box on the slide.
   */
  async paste(): Promise<void> {
    const text = await this.backend.pasted();
    // A clipboard with no text may hold a picture: it goes in the middle of the slide.
    const picture = text === "" ? await this.backend.pastedPicture?.() : null;
    if (looksLikeWorks(text)) {
      await this.importWorks(text);
    } else if (picture) {
      // A refusal is kept in `refused` by `addPictureData`.
      await placePicture(this, picture, "", null).catch(() => {});
    } else if (copied && text === copied.plain) {
      this.run({ type: "Paste", value: copied.clipboard });
    } else if (text !== "" && this.selection?.type === "Text") {
      this.run({ type: "Insert", value: textOf(text.replace(/\s*\n\s*/g, " ")) });
    } else if (text !== "") {
      const paragraphs = text.split("\n").map((line) => ({ text: textOf(line), align: "Left" as const, bullet: null, size: null, font: null }));
      const body = { paragraphs, align: "Top" as const, shrink: false };
      const kind = { type: "Text" as const, value: { placeholder: null, body, fill: null, stroke: null } };
      this.run({ type: "InsertElement", value: { what: { type: "Kind", value: kind }, rect: null } });
    }
  }

  /**
   * Adds the works of a text (BibTeX or CSL-JSON) to the presentation: they can then be
   * cited after `@`. Says what was done in `told`, or why not in `refused`.
   */
  async importWorks(text: string): Promise<void> {
    const reply = await this.backend.call({ type: "ChangeWorks", value: { session: this.session, file: null, change: { type: "Import", value: { text } } } });
    if (reply.type === "Failed") this.refused = reply.value;
    else if (reply.type === "WorksChanged") {
      const { added = [], duplicates = [] } = reply.value.import ?? {};
      this.told = say("works.imported", { added: added.length, there: duplicates.length });
    }
  }

  /**
   * Shows the window of the person's library, to cite in this presentation: the one that is open, in
   * whatever app, or a new one. Why it could not be is said where refusals are.
   */
  async showLibrary(kind: MasterKind): Promise<void> {
    try {
      await showLibrary(this.backend, kind, this.session);
    } catch (error) {
      this.refused = say("manager.notShown", { why: error instanceof Error ? error.message : String(error) });
    }
  }

  /**
   * Makes a picture part of the presentation (it is copied into its folder unless it is
   * there already) and gives the path an element names it by.
   */
  async addPicture(path: string): Promise<string> {
    const reply = await this.backend.call({ type: "AddPicture", value: { session: this.session, path } });
    if (reply.type === "Path") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no path");
  }

  /** Makes a picture given as bytes (base64) part of the presentation: see `AddPictureData`. */
  async addPictureData(name: string, data: string): Promise<string> {
    const reply = await this.backend.call({ type: "AddPictureData", value: { session: this.session, name, data } });
    if (reply.type === "Path") return reply.value;
    // The window shows why, wherever the picture came from (a drop, a paste).
    this.refused = reply.type === "Failed" ? reply.value : "no path";
    throw new CallFailed(this.refused);
  }

  /** Writes a PDF: of the handout, of the talk, or of every slide. Resolves when it is written. */
  async exportPdf(path: string, of: SlidesPdf): Promise<void> {
    this.flush();
    const reply = await this.backend.call({ type: "SlidesExportPdf", value: { session: this.session, path, of } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
  }

  /** Writes the presentation in another format. Gives what could not be written as the presentation has it. */
  async exportAs(format: ExportFormat, path: string): Promise<Diagnostic[]> {
    this.flush();
    const reply = await this.backend.call({ type: "Export", value: { session: this.session, format, path } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "Exported" ? reply.value : [];
  }

  /** The page of a slide at a click, to present it; `null` when there is no such slide. */
  async present(slide: SlideId, click: number): Promise<PageView | null> {
    const reply = await this.backend.call({ type: "SlidesPresent", value: { session: this.session, slide, click } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "SlidesPage" && reply.value ? reply.value.page : null;
  }

  /** The layers of a slide with builds, to play them; `null` when it has none. */
  async layers(slide: SlideId): Promise<SlideLayers | null> {
    const reply = await this.backend.call({ type: "SlidesLayers", value: { session: this.session, slide } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "SlidesLayers" ? reply.value : null;
  }

  /** The natural size of a picture of the presentation (crop.ts). */
  pictureSize(source: string): Promise<Size | null> {
    return naturalSize(this.backend, this.session, source);
  }

  /** The presentation as its file, `presentation.toml`, as it would be saved now. */
  async source(): Promise<string> {
    const reply = await this.backend.call({ type: "Source", value: { session: this.session } });
    return reply.type === "Source" ? reply.value : "";
  }

  /** Makes the presentation the one this text of `presentation.toml` describes. */
  setSource(text: string): void {
    this.ask({ type: "SetSource", value: { session: this.session, text } });
  }

  /**
   * What to do to show the place of a remark (the slide it is about, and its element),
   * `null` when it has no place on a slide.
   */
  reach(remark: Diagnostic): (() => void) | null {
    const place = remark.place;
    if (place.type !== "Slide") return null;
    const { slide, element } = place.value;
    const container = { type: "Slide" as const, value: slide };
    return () => this.select({ type: "Elements", value: { container, elements: element === null ? [] : [element] } });
  }

  /** Closes the session. Unsaved work is kept by the Rust side in a recovery copy. */
  async close(): Promise<void> {
    this.flush();
    this.stop();
    await this.backend.call({ type: "Close", value: { session: this.session } });
  }

  /**
   * Makes a call whose result comes as pushes. Why it was refused, or could not be made at all,
   * is kept for the window: the status bar says it (the log has it already, see diagnosis/calls.ts).
   */
  private ask(call: Call, failed?: () => void, done?: () => void): void {
    this.refused = null;
    const refuse = (reason: string) => {
      this.refused = reason;
      failed?.();
    };
    this.backend.call(call).then(
      (reply) => {
        if (reply.type === "Failed") refuse(reply.value);
        else done?.();
      },
      (error: unknown) => refuse(say("call.failed", { reason: messageOf(error) })),
    );
  }

  /**
   * Asks for the presentation, whole, until the one received is of the latest
   * revision. One question at a time: changes made while it is asked are covered by
   * the next.
   */
  private async pull(): Promise<void> {
    if (this.pulling) return;
    this.pulling = true;
    try {
      while (this.modelRevision !== this.revision) {
        const asked = this.revision;
        const reply = await this.backend.call({ type: "SlidesModel", value: { session: this.session } });
        if (reply.type !== "SlidesModel") break;
        this.model = reply.value;
        this.modelRevision = asked;
      }
    } finally {
      this.pulling = false;
    }
  }

  /** Takes in a delta: the slides, their pages, the selection and the rest. */
  private takeDelta(delta: SlideDelta): void {
    // A delta older than what is shown is out of date.
    if (delta.revision < this.revision) return;
    this.slides = delta.slides;
    this.pages = mergeSlidePages(this.pages, delta);
    if (delta.design) this.designPage = delta.design;
    // While a selection is on its way, the one shown is kept (with the new frames).
    const kept = this.shown;
    const keep = this.selecting > 0 && kept !== null && delta.shown !== null && kept.slide === delta.shown.slide;
    this.shown = keep && delta.shown ? { ...delta.shown, selection: kept.selection, text: kept.text } : delta.shown;
    this.diagnostics = delta.diagnostics;
    this.modified = delta.modified;
    this.undoName = delta.undo;
    this.redoName = delta.redo;
    this.revision = delta.revision;
    this.spell.receive(delta.misspelt);
    void this.pull();
  }

  /** Takes in what the session says. */
  private receive(event: Event): void {
    switch (event.type) {
      case "SlideDelta":
        this.takeDelta(event.value);
        break;
      case "SlideShown":
        // Each selection asked for is answered by one `SlideShown`; only the answer to
        // the last one is shown.
        this.selecting = Math.max(0, this.selecting - 1);
        if (this.selecting === 0 && event.value.revision >= this.revision) this.shown = event.value;
        this.shownWaiting.splice(0).forEach((done) => done());
        break;
      case "Refused":
        this.refused = event.value;
        break;
      case "Saved":
        this.modified = false;
        this.onsaved?.();
        break;
      case "Outside":
        this.outside = event.value;
        break;
      case "MadeAgain":
        this.told = say("outside.madeAgain", { path: event.value });
        break;
      case "FileChanged":
        this.fileChanged = true;
        this.unwritten = true;
        break;
      default:
        // The events of documents (`Delta`, `Shown`, `Done`) are not sent for slides.
        break;
    }
  }
}
