// What an open document and an open presentation have in common, as a window sees them.
//
// Both live on the Rust side, in a session. This class is the window's end of what a file is,
// whatever it holds: is it saved, did someone else change it, what would undo take back, why was
// the last thing refused; and the calls that mean the same for both. `OpenDocument`
// (`document/open.svelte.ts`) and `OpenPresentation` (`slides/open.svelte.ts`) add what they show.
//
// The fields marked `$state` are Svelte "runes": a component that reads one is drawn
// again when it changes. That is why this file is called `.svelte.ts`.

import { CallFailed, type Backend } from "../backend/backend";
import { browserKeyboard } from "../commands/keyboard";
import { messageOf } from "../diagnosis/lines";
import { InOrder } from "../document/order";
import type { MacroEvent } from "../wire/MacroEvent";
import type { PdfChecked } from "../document/pdf";
import { Unsent } from "../document/unsent";
import { VersionCalls } from "../document/versions";
import { askLibraries, showLibrary } from "../library/open.svelte";
import { nameOf } from "../settings/settings";
import type { Call } from "../wire/Call";
import type { Citable } from "../wire/Citable";
import type { Diagnostic } from "../wire/Diagnostic";
import type { EntrySummary } from "../wire/EntrySummary";
import type { Event } from "../wire/Event";
import type { DrawingsAsked } from "../wire/DrawingsAsked";
import type { Edition } from "../wire/Edition";
import type { NotCopied } from "../wire/NotCopied";
import type { ExportFormat } from "../wire/ExportFormat";
import type { KeptPicture } from "../wire/KeptPicture";
import type { LibraryKind } from "../wire/LibraryKind";
import type { Now } from "../wire/Now";
import type { Offer } from "../wire/Offer";
import type { Outside } from "../wire/Outside";
import type { PictureInfo } from "../wire/PictureInfo";
import type { PictureThere } from "../wire/PictureThere";
import type { Text } from "../wire/Text";
import type { TextsHere } from "../wire/TextsHere";
import type { PdfChoices } from "../wire/PdfChoices";
import type { Push } from "../wire/Push";
import type { Reply } from "../wire/Reply";
import type { SessionId } from "../wire/SessionId";
import type { SourceForm } from "../wire/SourceForm";
import type { SourceView } from "../wire/SourceView";
import type { Spelled } from "../wire/Spelled";
import { say } from "../words/words";

/**
 * Makes a call that opens a session, or attaches to one, and gives its answer to `made`, with
 * what was pushed meanwhile. The first pages may come before the answer is handled: pushes are
 * kept from the call on, and those of the session are read once its number is known
 * (`OpenFile.hear`). `made` is called at once, so that none falls between the two.
 */
export async function openSession<T>(
  backend: Backend,
  call: Call,
  made: (reply: Reply, early: Push[]) => T | Promise<T>,
): Promise<T> {
  const early: Push[] = [];
  const stopEarly = backend.listen((push) => early.push(push));
  const reply = await backend.call(call);
  stopEarly();
  return made(reply, early);
}

/**
 * Reads a file of another format as a new document or presentation at `path`. Gives what was not
 * understood; throws `CallFailed` with the reason when the file cannot be read, or when there is
 * something at `path` already.
 */
export async function importInto(backend: Backend, source: string, path: string): Promise<Diagnostic[]> {
  const reply = await backend.call({ type: "Import", value: { source, path } });
  if (reply.type === "Failed") throw new CallFailed(reply.value);
  return reply.type === "Imported" ? reply.value : [];
}

/** An open document or presentation. */
export abstract class OpenFile {
  /** The name of the person: it signs tracked changes, comments and versions. */
  author = "";
  /** Where it is: another place after "Save as". */
  path = $state("");
  /** The folder its files are in: its own for a folder, the working folder for a `.dkw` or `.dks` file. */
  folder = "";

  /** Whether the session holds changes that it has not written in the folder. */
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
  /** The number of its state: it grows with every change. */
  revision = $state(0);
  /** What there is to say about it, the most serious first. */
  diagnostics = $state.raw<Diagnostic[]>([]);
  /** Why the last thing asked was refused, until the next thing asked. */
  refused = $state<string | null>(null);
  /** What was just done that does not show on the pages, as a sentence; `null` when nothing is to say. */
  told = $state<string | null>(null);
  /** Whether unsaved work of an earlier run waits for the person to decide. */
  recovery = $state(false);
  /** What happened to the file outside decker, until the person has seen it. */
  outside = $state<Outside>("Nothing");
  /** Whether someone else changed the file since it was opened here, with unsaved work here: saving does not write it. */
  fileChanged = $state(false);
  /** Whether its own Typst code takes long: the person is asked whether to go on waiting. */
  takesLong = $state(false);
  /** The files of the chapters that question is about; none when it is about the whole. */
  chaptersChanged = $state<string[]>([]);
  /** The files of the chapters that were read again since someone else changed them, until the person has seen it. */
  chaptersRead = $state<string[]>([]);

  /** Whether a field holds something that was not sent: there is a change to take back before the session knows of it. */
  holding = $state(false);

  /** What its fields hold back until a pause in the typing. */
  readonly unsent = new Unsent((holds) => {
    // Known at once, so that "Save" is offered before what is typed is sent.
    if (holds) this.modified = true;
    this.holding = holds;
    void this.backend.call({ type: "FieldHolds", value: { session: this.session, holds } });
  });
  /**
   * How many times it was read again from its files here: a version restored, a file read again. The
   * fields of the panels are made anew each time. A field changes only when the value it is given does,
   * and on a slow machine the window may never hear of what was typed a moment before: the value is then
   * the same before and after, and the field would keep what was typed.
   */
  readings = $state(0);

  /** Its versions. */
  readonly versions: VersionCalls;
  /** Keeps commands behind the keys pressed before them: the app's commands run through it. */
  readonly order = new InOrder(() => this.catchUp(), browserKeyboard(() => this.backend.pasted()));

  /** Stops listening to the pushes. */
  protected stop: () => void = () => {};
  /** Those waiting for the next description of the selection: see `nextShown`. */
  private shownWaiters: (() => void)[] = [];

  constructor(
    protected readonly backend: Backend,
    /** The number of the session. */
    readonly session: SessionId,
    path: string,
  ) {
    this.path = path;
    this.versions = new VersionCalls(backend, this);
  }

  /** Its name: that of its file or its folder. */
  get name(): string {
    return nameOf(this.path);
  }

  /** Takes in what is selected, of an answer to "where do things stand". */
  protected abstract takeShown(now: Now): void;

  /** Signs what is signed from now on with a name. */
  setAuthor(author: string): void {
    this.author = author;
    void this.backend.call({ type: "SetAuthor", value: { session: this.session, author } });
  }

  /** What a change waits for before it can be sent, a font to be copied: a command that comes next waits for it too. */
  protected underway: Promise<unknown> | null = null;

  /** Asks the session where things stand now, ahead of the pages. */
  private async catchUp(): Promise<void> {
    // The answer would else be that there is nothing to save, just after a key in the source.
    this.flush();
    if (this.underway) await this.underway;
    const reply = await this.backend.call({ type: "Now", value: { session: this.session } });
    if (reply.type !== "Now") return;
    this.takeShown(reply.value);
    this.heard(reply.value.modified);
    this.undoName = reply.value.undo;
    this.redoName = reply.value.redo;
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

  /** Wakes those waiting for a description of the selection: one came. */
  protected described(): void {
    this.shownWaiters.splice(0).forEach((wake) => wake());
  }

  /**
   * Has what was typed and not sent yet sent now: before anything that reads the
   * document as the person sees it (saving, a version).
   */
  flush(): void {
    this.unsent.send();
  }

  /** The words a PDF gives to a formula nobody described; `null` for one that Typst refuses. */
  async sayFormula(formula: string): Promise<string | null> {
    const reply = await this.backend.call({ type: "SayFormula", value: { session: this.session, formula } });
    return reply.type === "FormulaSaid" ? reply.value : null;
  }

  /** What a PDF made with these choices would have as metadata, and what its standard finds wrong. */
  async checkPdf(choices: PdfChoices): Promise<PdfChecked | null> {
    this.flush();
    const reply = await this.backend.call({ type: "PdfCheck", value: { session: this.session, choices } });
    return reply.type === "PdfCheck" ? reply.value : null;
  }

  /** The macro that runs on it, by its name, and whether it asks the person something; `null` when none does. */
  macro = $state.raw<{ name: string; asks: boolean } | null>(null);
  /** Whether the person asked to save while a macro runs: it is done when the macro ends. */
  saveWaits = $state(false);

  /** Saves, now or when the macro that runs has ended: what it did so far may still be taken back. */
  save(): void {
    if (this.macro) this.saveWaits = true;
    else void this.saveNow();
  }

  /** Follows the macro that runs. Once it has ended, whichever way, what the person asked to save is saved. */
  private followMacro(event: MacroEvent): void {
    if (event.type === "Started") this.macro = { name: event.value.name, asks: false };
    else if (event.type === "Asks" && this.macro) this.macro = { ...this.macro, asks: true };
    else if (event.type === "Output" && this.macro?.asks) this.macro = { ...this.macro, asks: false };
    else if (event.type === "Finished") {
      this.macro = null;
      const waits = this.saveWaits;
      this.saveWaits = false;
      if (waits) void this.saveNow();
    }
  }

  /** Saves, and gives whether the file holds the work now. */
  saveNow(): Promise<boolean> {
    this.flush();
    // Said to be saved only once the file is: it can be full, held by another program, or changed by someone.
    this.unwritten = this.modified || this.fileChanged;
    return new Promise((resolve) => {
      const saved = () => {
        this.unwritten = false;
        resolve(true);
      };
      const failed = () => {
        // The question about the version of someone else says it already, and what to do.
        if (this.fileChanged) this.refused = null;
        resolve(false);
      };
      this.ask({ type: "Save", value: { session: this.session } }, saved, failed);
    });
  }

  /**
   * Makes changes (`changes` says whether there are any) the person did not make themselves, such as the choices of an export. A file that was saved is
   * saved again with them: it would else say "Not saved" of work nobody did. One with unsaved work stays unsaved.
   */
  async quietly(changes: () => boolean): Promise<void> {
    const saved = !(await this.isUnsaved()) && !this.fileChanged;
    if (changes() && saved) await this.saveNow();
  }

  /** What is open inside it, in a session of its own (a drawing), `null` when nothing is; set by its window. */
  inside = $state.raw<() => OpenFile | null>(() => null);
  /** Saves and closes what is open inside it. Gives whether it could: it stays open otherwise. Set by its window. */
  settle: () => Promise<boolean> = async () => true;

  /** Whether it has changes that are not saved, or what is open inside it has. */
  get unsaved(): boolean {
    return this.modified || (this.inside()?.modified ?? false);
  }

  /** Whether it holds work that is not in its file, what was typed a moment ago included. Nothing is written. */
  async isUnsaved(): Promise<boolean> {
    if (await this.inside()?.isUnsaved()) return true;
    await this.catchUp();
    return this.modified;
  }

  /** Saves what is open inside it, then itself. Gives whether the files hold the work now. */
  async saveWhole(): Promise<boolean> {
    return (await this.settle()) && this.saveNow();
  }

  /** The person's answer when its own Typst code takes long: go on waiting for it, or stop it. */
  answerLong(wait: boolean): void {
    this.takesLong = false;
    this.ask({ type: "AnswerLong", value: { session: this.session, wait } });
  }

  /** Closes the session. Unsaved work is kept by the Rust side in a recovery copy. */
  abstract close(): Promise<void>;

  /** Drops what is not saved, with its recovery copy: it is closed next, and is not asked about again. */
  async dropChanges(): Promise<void> {
    await this.inside()?.dropChanges();
    await this.backend.call({ type: "Reload", value: { session: this.session } });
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
   * Keeps a copy, as it is now, at `path`, and goes on with it: a file when it ends as one
   * (`.dkw`, `.dks`), otherwise a folder, which must not exist yet or be empty. The versions
   * go with it. What is selected and what can be undone stay as they are.
   * Throws `CallFailed` with the reason when it cannot.
   */
  async saveAs(path: string): Promise<void> {
    this.flush();
    const reply = await this.backend.call({ type: "SaveAs", value: { session: this.session, path, go_on: true } });
    if (reply.type !== "Path") throw new CallFailed(reply.type === "Failed" ? reply.value : "unexpected answer");
    this.path = path;
    this.folder = reply.value;
    // What was still to be answered was about the file it came from.
    this.recovery = this.fileChanged = this.unwritten = false;
    this.outside = "Nothing";
    this.chaptersRead = [];
    this.refused = null;
  }

  /**
   * Reads it again from its file, dropping what was not saved. When the question is about some
   * chapters, only they are read again, and what is not saved in the others stays.
   */
  reload(): void {
    this.outside = "Nothing";
    this.chaptersRead = [];
    const type = this.fileChanged && this.chaptersChanged.length > 0 ? "ReloadChapters" : "Reload";
    this.ask({ type, value: { session: this.session } }, () => {
      this.fileChanged = this.unwritten = false;
      this.readings += 1;
    });
  }

  /** Takes the recovered work, or drops it. */
  recover(take: boolean): void {
    this.recovery = false;
    this.ask({ type: "Recover", value: { session: this.session, take } });
  }

  /**
   * One of its sources, with where everything is in it; `null` when there is none yet (the
   * Typst source waits for the first pages).
   */
  async sourceView(form: SourceForm): Promise<SourceView | null> {
    const reply = await this.backend.call({ type: "SourceView", value: { session: this.session, form, ...(this.seen === null ? {} : { edition: this.seen }) } });
    return reply.type === "SourceView" ? reply.value : null;
  }

  /** The edition the window shows; `null` while it shows everything. */
  get seen(): string | null {
    return null;
  }

  /** Says what a copy has not of what was selected, because the edition seen leaves it out. */
  protected sayLeftOut(left: NotCopied, slides = false): void {
    if (left.parts > 0) this.told = say(slides ? "copy.leftOutSlides" : "copy.leftOut", { count: left.parts });
    else if (left.is_dimmed) this.told = say("copy.dimmed");
  }

  /** Puts a text on the clipboard, and says so. */
  async copyText(text: string): Promise<void> {
    if (await this.onClipboard(this.backend.copy(text))) this.told = say("source.copied");
  }

  /**
   * Waits for something to be on the clipboard. The system can refuse, when another program holds the clipboard: the
   * window then says that nothing was copied. Gives whether it is there: what is cut goes away only then.
   */
  protected onClipboard(written: Promise<void>): Promise<boolean> {
    return written.then(
      () => true,
      () => {
        this.refused = say("copy.failed");
        return false;
      },
    );
  }

  /**
   * Makes it what this source describes: what the source editor does with what was typed in
   * it. A source that cannot be read is refused, and everything stays as it was.
   */
  setSource(text: string): void {
    this.ask({ type: "SetSource", value: { session: this.session, text } });
  }

  /** Where there are entries to cite, as the last answer to `complete` said. */
  citable = $state<Citable>("Entries");

  /**
   * What can complete a name being typed after `@` (labels, entries, acronyms), or in
   * a formula (notations).
   */
  async complete(typed: string, formula = false): Promise<Offer[]> {
    const reply = await this.backend.call({ type: "Complete", value: { session: this.session, typed, formula } });
    if (reply.type !== "Offers") return [];
    this.citable = reply.value.citable;
    return reply.value.offers;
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

  /**
   * Shows the window of the person's library, to cite here: the one that is open, in
   * whatever app, or a new one. Why it could not be is said where refusals are.
   */
  async showLibrary(kind: LibraryKind): Promise<void> {
    try {
      await showLibrary(this.backend, kind, this.session);
    } catch (error) {
      this.refused = say("manager.notShown", { why: messageOf(error) });
    }
  }

  /**
   * Takes a picture in (it is copied into the folder unless it is there already) and gives the
   * path a figure or an element names it by.
   */
  async addPicture(path: string): Promise<string> {
    const reply = await this.backend.call({ type: "AddPicture", value: { session: this.session, path } });
    if (reply.type === "Path") return reply.value;
    throw new CallFailed(reply.type === "Failed" ? reply.value : "no path");
  }

  /** What the file of a picture says of whose it is and of what it shows; `null` when it says nothing. */
  async pictureSays(file: string): Promise<PictureInfo | null> {
    const reply = await this.backend.call({ type: "PictureSays", value: { session: this.session, file } });
    return reply.type === "PictureSays" ? reply.value : null;
  }

  /**
   * Copies a picture of this file into the person's library, with its caption and its credit. `texts` are those of the figure
   * or of the slide: a caption printed there goes along when the picture has none. `replace` puts them in the
   * place of what the library says otherwise. Without a library, the window that makes one is shown: gives `null`.
   */
  async sendPicture(file: string, texts: TextsHere, replace: boolean): Promise<KeptPicture | null> {
    const reply = await askLibraries(this.backend, { type: "SendPicture", value: { session: this.session, file, texts, clash: replace ? "Replace" : "Ask" } });
    if (reply?.type === "PictureKept") return reply.value;
    await showLibrary(this.backend, "Pictures", this.session);
    return null;
  }

  /** What the person's library says of a picture of this file; `null` when they have none, or it is not in it. */
  async pictureThere(file: string, caption: Text): Promise<PictureThere | null> {
    const reply = await askLibraries(this.backend, { type: "PictureThere", value: { session: this.session, file, caption } });
    return reply?.type === "PictureThere" ? reply.value : null;
  }

  /**
   * Takes in a picture given as bytes (base64): one pasted from the clipboard has no file of
   * its own. Gives the path it is named by; `refused` says why it could not be, wherever the
   * picture came from (a drop, a paste).
   */
  async addPictureData(name: string, data: string): Promise<string> {
    const reply = await this.backend.call({ type: "AddPictureData", value: { session: this.session, name, data } });
    if (reply.type === "Path") return reply.value;
    this.refused = reply.type === "Failed" ? reply.value : "no path";
    throw new CallFailed(this.refused);
  }

  /** The editions it can be exported in, the one used by itself first; empty when there is nothing to choose. */
  editions(_format: ExportFormat): Promise<Edition[]> {
    return Promise.resolve([]);
  }

  /**
   * Writes it in another format: at a folder for a format made of several files (a Typst
   * project), at a file otherwise. Gives what could not be written as it is here (nothing,
   * most often). Throws `CallFailed` with the reason. `ask` is called when the document has drawings in
   * LaTeX code that nobody agreed to typeset yet, and gives the answer; null exports nothing, and gives null.
   * `chapterOnly`, in the window of a chapter, writes this chapter and not the whole document. `edition` is the one
   * written, null for the first.
   */
  async exportAs(
    format: ExportFormat,
    path: string,
    ask: (files: string[]) => Promise<DrawingsAsked | null>,
    chapterOnly = false,
    edition: string | null = null,
  ): Promise<Diagnostic[] | null> {
    this.flush();
    const written = (drawings: DrawingsAsked) =>
      this.backend.call({ type: "Export", value: { session: this.session, format, path, drawings, chapter_only: chapterOnly, ...(edition === null ? {} : { edition }) } });
    let reply = await written("Ask");
    if (reply.type === "DrawingsNeedConsent") {
      const answer = await ask(reply.value);
      if (answer === null) return null;
      reply = await written(answer);
    }
    if (reply.type === "Failed") throw new CallFailed(reply.value);
    return reply.type === "Exported" ? reply.value : [];
  }

  /**
   * Makes a call whose result comes as pushes. Why it was refused, or could not be made at all,
   * is kept for the window: the status bar says it (the log has it already, see diagnosis/calls.ts).
   */
  protected ask(call: Call, done?: () => void, failed?: () => void): void {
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

  /** Listens to what the session says, from what it said while it was being opened (see `openSession`). */
  protected hear(early: Push[]): void {
    const hear = (push: Push) => {
      if (push.session === this.session) this.receive(push.event);
    };
    early.forEach(hear);
    this.stop = this.backend.listen(hear);
  }

  /**
   * Takes in whether the session has something to save. What a field still holds is to be saved too, and the
   * session has not heard of it.
   */
  protected heard(modified: boolean): void {
    this.modified = modified || this.unsent.any;
  }

  /** Takes in what the session says; what is of one kind of file only, its class takes first. */
  protected receive(event: Event): void {
    switch (event.type) {
      case "Refused":
        this.refused = event.value;
        break;
      case "Saved":
        this.heard(false);
        break;
      case "Macro":
        this.followMacro(event.value);
        break;
      case "Outside":
        this.outside = event.value;
        // The fields showed what was read before.
        if (event.value === "Reloaded" || event.value === "Chapters") this.readings += 1;
        break;
      case "ChaptersRead":
        this.chaptersRead = [...new Set([...this.chaptersRead, ...event.value])];
        break;
      case "MadeAgain":
        this.told = say("outside.madeAgain", { path: event.value });
        break;
      case "TakesLong":
        this.takesLong = event.value;
        break;
      case "LeftBehind":
        this.told = say("outside.leftBehind", { files: event.value.join(", ") });
        break;
      case "FileChanged":
        this.fileChanged = true;
        this.chaptersChanged = event.value;
        this.unwritten = true;
        // What a save just said of it: the question says it, and what to do.
        this.refused = null;
        break;
      default:
        // The pages and the caret that follow say all there is to say of the others.
        break;
    }
  }
}
