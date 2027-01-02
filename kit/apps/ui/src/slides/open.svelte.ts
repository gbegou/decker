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
// - problems, whether it is saved, what undo and redo would do.
//
// The fields marked `$state` are Svelte "runes": a component that reads one is drawn
// again when it changes. That is why this file is called `.svelte.ts`.

import type { Query } from "../wire/Query";
import type { SlideSpan } from "../wire/SlideSpan";
import type { Backend } from "../backend/backend";
import { colorsUnder, type ThemeColors } from "./colors";
import { naturalSize } from "./crop";
import { CallFailed } from "../backend/backend";
import { readLatex } from "../document/latex";
import { localeOfNew } from "../words/language.svelte";
import { AS_THE_DOCUMENT_SAYS } from "../document/pdf";
import { looksLikeBibliography, textOf } from "../document/plain";
import type { Call } from "../wire/Call";
import type { Clipboard } from "../wire/Clipboard";
import type { Container } from "../wire/Container";
import type { Diagnostic } from "../wire/Diagnostic";
import type { Element } from "../wire/Element";
import type { ElementFrame } from "../wire/ElementFrame";
import type { ElementId } from "../wire/ElementId";
import type { ElementsOn } from "../wire/ElementsOn";
import type { Event } from "../wire/Event";
import type { ExportFormat } from "../wire/ExportFormat";
import type { PageView } from "../wire/PageView";
import type { SlidesModel } from "../wire/SlidesModel";
import type { SessionId } from "../wire/SessionId";
import type { Size } from "../wire/Size";
import type { SlideCommand } from "../wire/SlideCommand";
import type { SlideDelta } from "../wire/SlideDelta";
import type { SlideId } from "../wire/SlideId";
import type { SlideLayers } from "../wire/SlideLayers";
import type { SlidesPages } from "../wire/SlidesPages";
import type { SlideSelection } from "../wire/SlideSelection";
import type { SlideInput } from "../wire/SlideInput";
import type { SlideShown } from "../wire/SlideShown";
import type { Edition } from "../wire/Edition";
import type { Text } from "../wire/Text";
import type { TextShown } from "../wire/TextShown";
import type { Push } from "../wire/Push";
import type { UsePlace } from "../wire/UsePlace";
import { say } from "../words/words";
import { findElement, findSlide } from "./model";
import { FittedPages } from "./fittedPages.svelte";
import { mergeSlidePages } from "./pages";
import { placePicture } from "./pictures";
import { EVERYTHING, newEdition, TALK } from "../document/editions.svelte";
import { editionsOf, slidesIn, usualEdition } from "./editions";
import { clicksOf } from "./present";
import { designOf, onSlide, sameContainer } from "./selection";
import { type Sent, stillSent, withSent } from "./sentChanges";
import { SlideFinds } from "./found.svelte";
import { LayoutPictures } from "./layoutPictures.svelte";
import { SlideSpell } from "./spell.svelte";
import type { SlideSource } from "./source";
import { openSession } from "../session/openFile.svelte";
import { SharedFile } from "../session/shared.svelte";
import type { Now } from "../wire/Now";

/**
 * What decker last copied: the copy as the session gave it, and the same as plain
 * text. The clipboard of the system only holds the text: when it still holds this
 * text, a paste takes the copy (with its elements and styles), not the text.
 */
let copied: { clipboard: Clipboard; plain: string } | null = null;

/** The size of a slide when nothing says otherwise: 16:9, as a new presentation has. */
const USUAL_SIZE: Size = { width: 960, height: 540 };

export class OpenPresentation extends SharedFile implements SlideSource {
  /** The slides, in order. */
  slides = $state.raw<SlideId[]>([]);
  /** The page of each slide, once it has arrived. */
  pages = $state.raw<Map<SlideId, PageView>>(new Map());
  /** Those of the canvas, their pictures as large as it shows them: by slide, or by the name of a layout. */
  private readonly fitted = new FittedPages<SlideId | string>((of, width) => this.pageFor(typeof of === "string" ? null : of, width));
  /** The page of the layout or the theme being edited, as the session last sent it. */
  designPage = $state.raw<PageView | null>(null);
  /** What is selected and the frames of the slide shown, as the session last said. */
  shown = $state.raw<SlideShown | null>(null);
  /** The presentation, whole, as it was at the revision `modelRevision`. */
  model = $state.raw<SlidesModel | null>(null);
  /** The revision the model is of. */
  modelRevision = $state(-1);
  /**
   * The slide viewed at a click of its builds on the canvas, and that click; `null` when it
   * is shown with everything on it. See `viewedClick`.
   */
  private viewed = $state<{ slide: SlideId; click: number } | null>(null);

  /** The edition the slides are seen in, by its id: what it leaves out is pale. `null` while nothing is. */
  edition = $state<string | null>(null);
  /** The edition presented; `null` for the talk. */
  presented = $state<string | null>(null);

  /** Called each time the session says it saved: a drawing's document then shows it again. */
  onsaved: (() => void) | null = null;

  /** How many times the model was asked for. */
  private asks = 0;
  /** How many times it had been asked for when someone else's version was read. */
  private asksAtReading = $state(-1);
  /** Which of these times gave the model held: one asked for after a change was sent has it. */
  modelAsk = $state.raw(0);
  /** What the panels changed that the model received does not have yet: it is laid over it. */
  private sentChanges: Sent[] = [];
  /** Whether the model is being asked for now. */
  private pulling = false;
  /**
   * How many selections were asked for and not yet answered. While one is on its way,
   * what the session says of an earlier one is out of date: a text left with Escape
   * must not open again because the answer to typing in it comes after.
   */
  private selecting = 0;

  /** Spelling: the misspelled words and the calls about them. */
  readonly spell: SlideSpell;
  /** The marks under what the find bar found. */
  readonly found: SlideFinds;
  /** What each layout and theme looks like, for the lists they are chosen in. */
  readonly layoutPictures: LayoutPictures;

  private constructor(
    backend: Backend,
    session: SessionId,
    path: string,
    /** Whether this window opened the session. One that follows it does not close it, nor keep its slides. */
    private readonly owner = true,
  ) {
    super(backend, session, path);
    this.spell = new SlideSpell(backend, session);
    this.found = new SlideFinds(backend, session);
    this.layoutPictures = new LayoutPictures(backend, session);
  }

  /**
   * Opens the presentation at a path (its folder, or its `presentation.toml`).
   * Throws `CallFailed` with the reason when it cannot be opened, or when what is
   * there is a document and not a presentation.
   */
  static async open(
    backend: Backend,
    path: string,
    author: string,
    notPresentation: string,
  ): Promise<OpenPresentation> {
    return OpenPresentation.opening(backend, { type: "Open", value: { path, author } }, path, author, notPresentation);
  }

  /**
   * Opens a drawing of an open document (a presentation of one slide in its folder,
   * named as its figure names it) in a session of its own, to edit it on the canvas.
   */
  static async openDrawing(backend: Backend, document: SessionId, source: string, author: string): Promise<OpenPresentation> {
    const call: Call = { type: "OpenDrawing", value: { session: document, source, author } };
    return OpenPresentation.opening(backend, call, source, author, source);
  }

  /** A presentation another window opened, heard here too: see `follow` in `session/follow.ts`. */
  static following(backend: Backend, session: SessionId, path: string, early: Push[]): OpenPresentation {
    const follower = new OpenPresentation(backend, session, path, false);
    follower.hear(early);
    return follower;
  }

  /** Makes a call that opens a presentation, and listens to its session. */
  private static async opening(
    backend: Backend,
    call: Call,
    path: string,
    author: string,
    notPresentation: string,
  ): Promise<OpenPresentation> {
    return openSession(backend, call, async (reply, early) => {
      if (reply.type !== "Opened") throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
      if (reply.value.kind !== "Presentation") {
        await backend.call({ type: "Close", value: { session: reply.value.session } });
        throw new CallFailed(notPresentation);
      }
      const open = new OpenPresentation(backend, reply.value.session, path);
      open.recovery = reply.value.recovery;
      open.folder = reply.value.folder;
      open.author = author;
      open.spell.start();
      open.hear(early);
      void open.pull();
      return open;
    });
  }

  /** Makes a new presentation in a folder, with a title and a theme of that name. */
  static async create(backend: Backend, path: string, title: string, theme: string): Promise<void> {
    const reply = await backend.call({ type: "CreatePresentation", value: { path, title, theme, locale: localeOfNew() } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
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

  /** That page, its pictures as large as a canvas `width` pixels wide shows them. */
  pageAt(width: number): PageView | undefined {
    const [page, design] = [this.page, this.design];
    return page && this.fitted.of(design ? `${design.type}:${design.value}` : (this.slide ?? 0), page, width);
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

  /** The colors of the theme where the person works: on the slide shown, or the layout or theme edited. */
  get colors(): ThemeColors {
    const slide = this.design === null ? findSlide(this.model, this.slide)?.attrs : null;
    const design = this.design?.type === "Layout" || this.design?.type === "Theme" ? this.design.value : null;
    return colorsUnder(this.model, slide?.layout ?? design, slide?.background);
  }

  /** Whether the presentation names sections; it does until it is read. */
  get hasSections(): boolean {
    return this.model?.slides.some((slide) => slide.attrs.section !== null || slide.attrs.subsection !== null) ?? true;
  }

  /** Whether a picture has a credit; one has until the presentation is read. */
  get hasCredits(): boolean {
    return this.model?.meta.pictures.some(({ credit }) => credit.author + credit.license + credit.link !== "") ?? true;
  }

  /** The size of the slides, in points. */
  get size(): Size {
    return this.model?.settings.size ?? USUAL_SIZE;
  }

  /** An element as the presentation last sent has it. */
  element(id: ElementId): Element | null {
    return findElement(this.model, id);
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
    this.ask({ type: "SlidesSelect", value: { session: this.session, selection } }, undefined, () => {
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

  protected override takeShown({ slides }: Now): void {
    if (slides) this.shown = slides;
  }

  /**
   * Runs an editing command on what is selected. Delete and the arrows are keys pressed on the
   * slide: when a command opened a field meanwhile they were meant for it, and must not delete here.
   * `sent` is called when it is sent, with how many times the model had been asked for by then: a model
   * asked for later has what the command did.
   */
  run(command: SlideCommand, sent?: (asks: number) => void): void {
    const laid = this.shownAtOnce(command);
    const go = () => {
      this.ask({ type: "SlidesRun", value: { session: this.session, command } });
      if (laid) laid.asks = this.asks;
      sent?.(this.asks);
    };
    if (command.type === "Delete" || command.type === "Nudge") this.order.send(go);
    else this.order.change(go);
  }

  /** Lays what a panel changed over the model held, until one that has it comes; `null` for any other command. */
  private shownAtOnce(command: SlideCommand): Sent | null {
    const sent: Sent = { command, selection: this.shown?.selection ?? null, asks: null };
    const laid = this.model && withSent(this.model, sent);
    if (!laid) return null;
    this.model = laid;
    this.sentChanges.push(sent);
    return sent;
  }

  /** Asks for the model again when a change was refused: what was laid over it is not there. */
  private dropSent(): void {
    if (this.sentChanges.length === 0) return;
    this.sentChanges = [];
    this.modelRevision = -1;
    void this.pull();
  }

  /**
   * Sends a key or a click in the text being typed. Each is answered by a `SlideShown`,
   * as a selection is, so it is counted with the selections on their way.
   */
  input(input: SlideInput): void {
    this.order.send(() => {
      this.selecting += 1;
      this.ask({ type: "SlidesInput", value: { session: this.session, input } }, undefined, () => {
        this.selecting = Math.max(0, this.selecting - 1);
      });
    });
  }

  putInline(content: Text): void {
    this.input({ type: "Put", value: content });
  }

  goToUse(at: UsePlace): void {
    if (at.type === "Slides") this.select(at.value);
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

  /** Every place where some words are, in the slides and their notes. */
  async find(query: Query): Promise<SlideSpan[]> {
    const reply = await this.backend.call({ type: "Find", value: { session: this.session, query } });
    return reply.type === "FoundInSlides" ? reply.value : [];
  }

  /**
   * Puts what is selected on the clipboard, without the slides that the edition seen has not; `whole` for all of them.
   * Gives whether there was something.
   */
  async copy(whole = false): Promise<boolean> {
    this.flush();
    const reply = await this.backend.call({ type: "SlidesCopy", value: { session: this.session, ...(whole || !this.seen ? {} : { edition: this.seen }) } });
    if (reply.type !== "SlidesCopied") return false;
    copied = reply.value;
    const isThere = await this.onClipboard(this.backend.copy(reply.value.plain));
    if (isThere) this.sayLeftOut(reply.value.left, true);
    return isThere;
  }

  /** Copies all that is selected, then removes it. */
  async cut(): Promise<void> {
    if (await this.copy(true)) this.run({ type: "Cut" });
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
    if (looksLikeBibliography(text)) {
      await this.importBibEntries(text);
    } else if (picture) {
      // A refusal is kept in `refused` by `addPictureData`.
      await placePicture(this, picture, "", null).catch(() => {});
    } else if (copied && text === copied.plain) {
      this.run({ type: "Paste", value: copied.clipboard });
    } else if (text !== "" && this.selection?.type === "Text") {
      this.run({ type: "Insert", value: textOf(text.replace(/\s*\n\s*/g, " ")) });
    } else if (text !== "") {
      const paragraphs = text.split("\n").map((line) => ({ text: textOf(line), align: null, bullet: null, numbers: null, start: null, mark: null, rtl: null, space_before: null, space_after: null, line_spacing: null, size: null, font: null, click: null }));
      const body = { paragraphs, align: null, shrink: false, no_wrap: false, not_bold: false };
      const kind = { type: "Text" as const, value: { placeholder: null, body, fill: null, stroke: null } };
      this.run({ type: "InsertElement", value: { what: { type: "Kind", value: kind }, rect: null } });
    }
  }

  /**
   * Adds the entries of a text (BibTeX or CSL-JSON) to the presentation: they can then be
   * cited after `@`. Says what was done in `told`, or why not in `refused`.
   */
  async importBibEntries(text: string): Promise<void> {
    const reply = await this.backend.call({ type: "ChangeBibEntries", value: { session: this.session, file: null, change: { type: "Import", value: { text } } } });
    if (reply.type === "Failed") this.refused = reply.value;
    else if (reply.type === "BibEntriesChanged") {
      const { added = [], duplicates = [] } = reply.value.import ?? {};
      this.told = say("entries.imported", { added: added.length, there: duplicates.length });
    }
  }

  /** Writes a PDF: of the edition among the choices, with such pages. Gives what to say of the slides left out. */
  async exportPdf(path: string, pages: SlidesPages, choices = AS_THE_DOCUMENT_SAYS): Promise<Diagnostic[]> {
    this.flush();
    const reply = await this.backend.call({ type: "SlidesExportPdf", value: { session: this.session, path, pages, choices } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "Exported" ? reply.value : [];
  }

  /** Presents an edition in every window; `null` for the talk. */
  async presentEdition(edition: string | null): Promise<void> {
    const reply = await this.backend.call({ type: "SlidesPresentEdition", value: { session: this.session, edition } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    this.presented = edition;
    // The same slides have other numbers: slides made anew have their pictures asked again.
    if (this.model) this.model = { ...this.model, slides: this.model.slides.map((slide) => ({ ...slide })) };
  }

  /** The edition seen in the editor, `null` when it shows them all or when the one chosen is gone. */
  override get seen(): string | null {
    const isThere = editionsOf(this.model).some((one) => one.id === this.edition);
    return isThere && this.edition !== EVERYTHING ? this.edition : null;
  }

  /** The editions an export can be of, first the one this format has when nobody chooses. */
  override editions(format: ExportFormat): Promise<Edition[]> {
    const usual = usualEdition(format);
    return Promise.resolve([...editionsOf(this.model)].sort((one, other) => Number(other.id === usual) - Number(one.id === usual)));
  }

  /**
   * Waits until the session has what was done before. The pictures of slides are asked aside of the
   * other calls (backend/aside.ts), and would otherwise miss a change still on its way.
   */
  private async caughtUp(): Promise<void> {
    await this.backend.call({ type: "Now", value: { session: this.session } });
  }

  /** The page of a slide at a click, to present it; `null` when there is no such slide. */
  async present(slide: SlideId, click: number, width?: number): Promise<PageView | null> {
    await this.caughtUp();
    const reply = await this.backend.call({ type: "SlidesPresent", value: { session: this.session, slide, click, width } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "SlidesPage" && reply.value ? reply.value.page : null;
  }

  /**
   * The page of a slide as it is now, for a view `width` pixels wide; `null` for the layout or the
   * theme being edited.
   */
  async pageFor(slide: SlideId | null, width: number): Promise<PageView | null> {
    const reply = await this.backend.call({ type: "SlidesFitted", value: { session: this.session, slide, width } });
    if (reply.type === "LayoutPage") return reply.value;
    return reply.type === "SlidesPage" && reply.value ? reply.value.page : null;
  }

  /** The layers of a slide with builds, to play them; `null` when it has none. */
  async layers(slide: SlideId, width?: number): Promise<SlideLayers | null> {
    await this.caughtUp();
    const reply = await this.backend.call({ type: "SlidesLayers", value: { session: this.session, slide, width } });
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "SlidesLayers" ? reply.value : null;
  }

  /** The natural size of a picture of the presentation (crop.ts). */
  pictureSize(source: string): Promise<Size | null> {
    return naturalSize(this.backend, this.session, source);
  }

  /**
   * What to do to show the place of a problem (the slide it is about, and its element),
   * `null` when it has no place on a slide.
   */
  reach(problem: Diagnostic): (() => void) | null {
    const place = problem.place;
    if (place.type === "Elements") return () => this.goNext(place.value);
    if (place.type !== "Slide") return null;
    return () => this.go(place.value.slide, place.value.element);
  }

  /** Selects the elements a problem is about: those of its first slide, then those of the next at each call. */
  private goNext(on: ElementsOn[]): void {
    const selection = this.shown?.selection;
    const chosen = selection?.type === "Elements" ? selection.value.elements : [];
    const here = on.findIndex((one) => one.slide === this.slide && one.elements.every((id) => chosen.includes(id)));
    const next = on[(here + 1) % on.length];
    if (next) this.select({ type: "Elements", value: { container: { type: "Slide", value: next.slide }, elements: next.elements } });
  }

  /** Shows a slide, with one of its elements selected. */
  go(slide: SlideId | null, element: ElementId | null): void {
    if (slide === null) return;
    const container = { type: "Slide" as const, value: slide };
    this.select({ type: "Elements", value: { container, elements: element === null ? [] : [element] } });
  }

  /**
   * Whether someone else's version was read and is still on its way here: the slides held are those of before,
   * and what would be typed in one of them could go to another.
   */
  get isArriving(): boolean {
    return this.modelAsk <= this.asksAtReading;
  }

  /**
   * Closes the session (unsaved work is kept by the Rust side in a recovery copy); a window that
   * only follows it just stops listening.
   */
  async close(): Promise<void> {
    this.flush();
    this.stop();
    this.layoutPictures.clear();
    if (this.owner) await this.backend.call({ type: "Close", value: { session: this.session } });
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
        const ask = ++this.asks;
        const reply = await this.backend.call({ type: "SlidesModel", value: { session: this.session } });
        if (reply.type !== "SlidesModel") break;
        ({ model: this.model, sent: this.sentChanges } = stillSent(reply.value, this.sentChanges, ask));
        this.modelAsk = ask;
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
    if (!this.owner) {
      // A manager in a window of its own has no use for the slides.
      this.revision = delta.revision;
      return;
    }
    this.slides = delta.slides;
    this.pages = mergeSlidePages(this.pages, delta);
    if (delta.design) this.designPage = delta.design;
    // While a selection is on its way, the one shown is kept (with the new frames).
    const kept = this.shown;
    const keep = this.selecting > 0 && kept !== null && delta.shown !== null && kept.slide === delta.shown.slide;
    this.shown = keep && delta.shown ? { ...delta.shown, selection: kept.selection, text: kept.text } : delta.shown;
    this.diagnostics = delta.diagnostics;
    this.heard(delta.modified);
    this.undoName = delta.undo;
    this.redoName = delta.redo;
    this.revision = delta.revision;
    this.spell.receive(delta.misspelt);
    void this.pull();
  }

  /** Takes in what the session says. */
  protected override receive(event: Event): void {
    switch (event.type) {
      case "SlideDelta":
        this.takeDelta(event.value);
        break;
      case "SlideShown":
        // Each selection asked for is answered by one `SlideShown`; only the answer to
        // the last one is shown.
        this.selecting = Math.max(0, this.selecting - 1);
        if (this.selecting === 0 && event.value.revision >= this.revision) this.shown = event.value;
        this.described();
        break;
      case "Outside":
        if (event.value === "Reloaded") this.asksAtReading = this.asks;
        super.receive(event);
        break;
      case "Saved":
        super.receive(event);
        this.onsaved?.();
        break;
      case "Refused":
        this.dropSent();
        super.receive(event);
        break;
      default:
        super.receive(event);
    }
  }
}
