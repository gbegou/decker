<!--
  The window of an open document: toolbar, outline, pages, problems, status bar.

  The parts come from the shared front end (kit/apps/ui); this file only says which
  ones decker Write shows and where.
-->
<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { figureOf } from "$ui/document/figures";
  import type { Received } from "$ui/wire/Received";
  import type { ShownComparison } from "$ui/document/comparison";
  import { DOCUMENT_FIELDS } from "$ui/commands/otherWords";
  import { followFonts } from "$ui/document/fonts.svelte";
  import { enterPane, leavesPane, movePane, WayBack } from "$ui/commands/panes";
  import { propertiesOf } from "$ui/document/properties";
  import { onMac } from "$ui/commands/shortcut";
  import type { OpenDocument } from "$ui/document/open.svelte";
  import { settingPlaces } from "$ui/document/settings";
  import { documentFinder } from "$ui/document/finder";
  import ChapterBar from "$ui/parts/ChapterBar.svelte";
  import Comparison from "$ui/parts/Comparison.svelte";
  import ContinueLine from "$ui/parts/ContinueLine.svelte";
  import DocumentPanel from "$ui/parts/DocumentPanel.svelte";
  import FindBar from "$ui/parts/FindBar.svelte";
  import FormatBar from "$ui/parts/FormatBar.svelte";
  import Inspector from "$ui/parts/Inspector.svelte";
  import Menus from "$ui/parts/Menus.svelte";
  import Outline from "$ui/parts/Outline.svelte";
  import Pages from "$ui/parts/Pages.svelte";
  import { diagnosis } from "$ui/diagnosis/diagnosis.svelte";
  import { documentLines } from "$ui/diagnosis/page";
  import Problems from "$ui/parts/Problems.svelte";
  import { Assistants } from "$ui/assistants/assistants.svelte";
  import AssistantBar from "$ui/parts/assistants/AssistantBar.svelte";
  import { Macros } from "$ui/macros/macros.svelte";
  import MacroLayer from "$ui/parts/macros/MacroLayer.svelte";
  import MacroPanel from "$ui/parts/macros/MacroPanel.svelte";
  import Review from "$ui/parts/Review.svelte";
  import Versions from "$ui/parts/Versions.svelte";
  import ShapePicker from "$ui/parts/ShapePicker.svelte";
  import SourcePanel from "$ui/parts/SourcePanel.svelte";
  import { thingOfDocument } from "$ui/document/sourcePlaces";
  import WriteStatus from "$ui/parts/WriteStatus.svelte";
  import Toolbar from "$ui/parts/Toolbar.svelte";
  import { passageOf } from "$ui/document/review";
  import { documentCounts } from "$ui/document/pages";
  import type { Review as Reviewed } from "$ui/wire/Review";
  import type { Span } from "$ui/wire/Span";
  import type { LabelMark } from "$ui/wire/LabelMark";
  import type { TitlePart } from "$ui/wire/TitlePart";
  import type { InlineKind } from "$ui/wire/InlineKind";
  import type { Input } from "$ui/wire/Input";
  import { NEW_FORMULA, textWith } from "$ui/document/atoms";
  import { say } from "$ui/words/words";
  import { drawingOf, figureCandidate } from "$ui/document/drawing";
  import { RAW, selectedWords } from "$ui/document/insert";
  import { DETACHABLE } from "$ui/panels/panels";
  import { Panels } from "$ui/panels/panels.svelte";
  import { componentOf } from "$ui/panels/registry";
  import type { CommandId } from "$ui/commands/registry";
  import type { DocumentWindows } from "$ui/panels/documents";
  import type { PanelWindows } from "$ui/panels/windows";
  import BankPicker from "$ui/parts/BankPicker.svelte";
  import { BankPicking } from "$ui/document/bank.svelte";
  import Boxes from "./Boxes.svelte";
  import { commandsOf, OF_THE_FILE, type Window } from "./commands";
  import { continueWhereLeft, gotoBlock, gotoChange, gotoMisspelt } from "./goto";
  import { FileWork } from "$ui/session/fileWork.svelte";
  import ChapterBox from "$ui/parts/ChapterBox.svelte";
  import type { ExportFormat } from "$ui/wire/ExportFormat";
  import EditionBox from "$ui/parts/EditionBox.svelte";
  import ReplaceBox from "$ui/parts/ReplaceBox.svelte";
  import DrawingsBox from "$ui/parts/DrawingsBox.svelte";
  import FileNews from "$ui/parts/FileNews.svelte";
  import SidePanel from "$ui/parts/SidePanel.svelte";
  import Told from "$ui/parts/Told.svelte";
  import { told } from "$ui/parts/merged";
  import Drawing from "./Drawing.svelte";
  import { Drawings } from "./drawings.svelte";
  import { chapterMenus, documentMenus, PROJECT_MENUS } from "./menus";

  interface Props {
    backend: Backend;
    document: OpenDocument;
    /** Opens, finds and closes the windows of the panels that have one of their own. */
    windows: PanelWindows;
    /** Opens and finds the windows of the chapters, and that of the whole document. */
    documents: DocumentWindows;
    /** Asks which document and opens it instead of this one. */
    onopen: () => void;
    /** Asks where and makes a new document, or an exam, or one from a template, opened instead of this one. */
    oncreate: (exam: boolean, template?: string) => void;
    /** Opens the document in a folder instead of this one. */
    onopenat: (path: string) => void;
    /** Closes the file and shows the start screen. */
    onclose: () => void;
    /** Whether the file has all that is seen here, once the person was asked to save it. */
    onsaved: () => Promise<boolean>;
    /** Notes that this file goes on at another path: it was saved there. */
    onmoved: (path: string) => void;
    /** Asks for a file of another format and opens it as a new document. */
    onimport: () => void;
    /** Opens the box where the person sets their name. */
    onsettings: () => void;
  }
  let { backend, document, windows, documents, onopen, oncreate, onopenat, onclose, onsaved, onmoved, onimport, onsettings }: Props = $props();

  /** The pages component, to give it the keyboard back after a click elsewhere. */
  let pages: Pages | undefined = $state();
  /** The page in the middle of the window (from 0): the status bar says which. */
  let reading = $state(0);
  /** The list of the kinds of paragraph, in the toolbar. */
  let shapes: ShapePicker | undefined = $state();
  /** The panel of what is selected, to give it the keyboard after an insertion. */
  let inspector: Inspector | undefined = $state();
  /** The panel of the whole document, to give the keyboard to a field of the title block. */
  let whole: DocumentPanel | undefined = $state();

  /** The tracked changes and the comments, as the session last listed them. */
  let review: Reviewed | null = $state(null);
  /** The passage a comment is being written on, while one is. */
  let commenting: Span | null = $state(null);

  /** Where the menu of a place on the pages is open, `null` when it is closed. */
  let pageMenu: { x: number; y: number } | null = $state(null);
  /** Where the list of languages opens when the status bar asked; `null`: near the top. */
  let languagePlace: { x: number; y: number } | null = $state(null);

  /** What this window does with other files: a copy, exports. */
  // svelte-ignore state_referenced_locally
  const work = new FileWork(backend, document, { open: (path) => onopenat(path), moved: (path) => onmoved(path), settle: closeDrawing });
  /** Exports in another format; the window of a chapter asks first whether the whole document is meant. */
  function exportAs(format: ExportFormat, name: (of: string) => string): void {
    const names = { chapter: document.partName, whole: document.name };
    void (document.chapter ? work.exportPart(format, names, name) : work.exportAs(format, name(names.whole)));
  }
  /** Ends the drawing that is open: a copy of the document is made with what it holds. */
  function closeDrawing(): Promise<boolean> {
    return drawings.close();
  }
  // svelte-ignore state_referenced_locally
  document.settle = closeDrawing;
  // svelte-ignore state_referenced_locally
  document.inside = () => drawings.open;
  /** The macros of this document: the list, the run in progress, its output. */
  // svelte-ignore state_referenced_locally
  const macros = new Macros(backend, document.session);
  $effect(() => followFonts(backend, document.session));
  // svelte-ignore state_referenced_locally
  const assistants = new Assistants(backend, document.session);

  /**
   * Where the managers are, beside the pages or in windows of their own; what those windows ask
   * of this one (put me back, show the selection) comes through the session.
   */
  // svelte-ignore state_referenced_locally
  const panels = new Panels(document, windows, localStorage);
  // svelte-ignore state_referenced_locally
  const hearWindows = document.onWindowRequest((request) => {
    // A manager cited, inserted or went somewhere: this window shows the place and takes the keyboard.
    if (request.type !== "Reveal") return;
    pages?.reveal();
    windows.raiseSelf();
  });
  onDestroy(() => {
    hearWindows();
    panels.dispose();
  });
  /** Whether any panel that can have a window shows beside the pages. */
  const docked = $derived(DETACHABLE.some((panel) => panels.isDocked(panel.id)));

  /** What the person set in this window. `$state` makes the toolbar follow it. */
  let view: Window = $state({
    macros,
    zoom: null,
    fits: 1,
    outline: true,
    problems: false,
    source: false,
    sought: 0,
    palette: false,
    help: false,
    saveAs: () => void work.saveAs(),
    saveAsFolder: () => void work.saveAs(true),
    openFolder: () => void work.openFolder(),
    close: () => onclose(),
    // svelte-ignore state_referenced_locally
    quit: backend.quit ? () => backend.quit && document.order.until(backend.quit()) : null,
    find: false,
    inspector: false,
    insertFormula: () => insert({ type: "Put", value: textWith(NEW_FORMULA) }, true),
    insertCitation: () => pages?.name(),
    addBibEntries: () => bibFileField?.click(),
    insertEquation: () =>
      insert({ type: "PutBlock", value: { type: "Equation", value: { source: "x", numbered: true, alt: "", aligned: false, lettered: false } } }, false),
    language: null,
    whole: false,
    review: false,
    panels,
    versions: false,
    tracking: false,
    changes: 0,
    comment: () => {
      commenting = passageOf(document.shown?.selection);
      if (commenting) view.review = true;
    },
    gotoChange: (forward) => void gotoChange(document, forward).then(() => pages?.reveal()),
    chooseShape: () => shapes?.open(),
    insertCode: () =>
      insert({ type: "PutBlock", value: { type: "Code", value: { source: "", language: "", caption: [] } } }, false),
    insertFigure: () => void insertFigure(),
    insertDrawing: () => void drawings.insert(),
    editDrawing: () => {
      if (view.drawing) void drawings.edit(view.drawing);
    },
    drawing: null,
    openMain: () => void openMain(),
    openChapter: (file) => void openChapter(file),
    open: () => onopen(),
    create: () => oncreate(false),
    createExam: () => oncreate(true),
    insertQuestions: () => void bank.open(),
    importFile: () => onimport(),
    settings: () => onsettings(),
    pdf: false,
    editions: false,
    onlyIn: () => {
      view.inspector = true;
      document.order.until(tick().then(() => inspector?.focusOnly()));
    },
    exportPdf: () => (view.pdf = true),
    mergeWord: () => void mergeWord(),
    exportTypst: () => exportAs("TypstProject", (name) => `${name}-typst`),
    exportLatex: () => exportAs("Latex", (name) => `${name}-latex`),
    exportWord: () => exportAs("Word", (name) => `${name}.docx`),
    exportPandoc: () => void work.exportAs("Pandoc", `${document.name}-pandoc`),
    format: null,
    openAddress: (address) => void work.openAddress(address),
    insertRaw: () => insert({ type: "PutBlock", value: RAW }, false),
    insertIndexEntry: () => document.order.until(insertIndexEntry()),
    entered: (pane) => void tick().then(() => enterPane(pane)),
    openDocument: (word) => document.order.until(openDocument(word)),
    movePane: (forward) => movePane(forward, () => pages?.focus()),
    propertiesKey: new WayBack("inspector", () => pages?.focus()),
    toggleProperties: () => {
      if (view.propertiesKey.isSettled()) return;
      view.inspector = true;
      // In ordinary text there is nothing to set: the keyboard stays where one types.
      if (propertiesOf(document.shown)) void tick().then(() => enterPane("inspector"));
    },
    gotoMisspelt: (forward) => {
      const menu = { closeMenu: () => (pageMenu = null), reveal: () => pages?.reveal(), menuAtCaret: () => pages?.menuAtCaret() };
      document.order.until(gotoMisspelt(document, menu, forward));
    },
  });
  // The editor is made anew for another document (see App.svelte), so the document
  // of the first drawing is the document for good.
  // svelte-ignore state_referenced_locally
  const commands = commandsOf(document, view);
  // While a comparison shows, the document is out of sight: nothing may change it.
  const inComparison: readonly CommandId[] = OF_THE_FILE;
  commands.add(
    ...commands.all().map((command) => ({
      ...command,
      enabled: () => (comparison === null || inComparison.includes(command.id)) && command.enabled?.() !== false,
    })),
  );

  /** The file input that asks for a `.bib` file; the command clicks it. */
  let bibFileField: HTMLInputElement | undefined = $state();

  /** Adds the entries of the file chosen to the bibliography. */
  async function bibFileChosen(): Promise<void> {
    const file = bibFileField?.files?.[0];
    if (!bibFileField || !file) return;
    await document.importBibEntries(await file.text());
    // The same file can be chosen again.
    bibFileField.value = "";
    pages?.focus();
  }

  /** What the find bar searches. The title block is written in the panel of the whole document. */
  // svelte-ignore state_referenced_locally
  const finder = documentFinder(document, () => {
    view.whole = true;
    void tick().then(() => enterPane("whole"));
  });

  const fromTemplate = (template: string): void => oncreate(false, template);
  // The editor is made anew for another document: what kind it is does not change.
  // svelte-ignore state_referenced_locally
  const menus = document.sourceOnly ? PROJECT_MENUS : document.chapter ? chapterMenus(macros, fromTemplate) : documentMenus(macros, fromTemplate);

  /**
   * Puts something new in the document and opens its panel with the keyboard in it.
   * An atom of a line (`inLine`) is left selected by a step back with Shift, which is
   * what makes its panel show; a block is selected by the session itself.
   */
  function insert(input: Input, inLine: boolean): void {
    document.order.until(put(input, inLine));
  }

  /** Puts it in; settles when the keyboard is in its panel. */
  function put(input: Input, inLine: boolean): Promise<void> {
    const before = JSON.stringify(document.shown?.selection);
    document.input(input);
    if (inLine) document.input({ type: "Key", value: { key: "Left", extend: true, word: false } });
    view.inspector = true;
    return openPanel(before, inLine);
  }

  /**
   * Gives the keyboard to the panel of what was just inserted, once it is what is selected. The
   * panel may show an equation already: what is typed next would go in that one.
   */
  async function openPanel(before: string | undefined, inLine: boolean): Promise<void> {
    const arrived = () => JSON.stringify(document.shown?.selection) !== before && (!inLine || Boolean(document.shown?.atom));
    for (let tries = 0; tries < 3 && !arrived(); tries++) await document.nextShown();
    await tick();
    await inspector?.focusSoon();
  }

  /**
   * Marks the place after the selection for the index, under the selected words, and
   * opens the panel of the mark to change its entry.
   */
  async function insertIndexEntry(): Promise<void> {
    // Without words, the program puts "term" in the language of the document: the index prints it.
    const words = await selectedWords(document);
    const mark: InlineKind = { type: "IndexMark", value: { entry: [words] } };
    // What is typed meanwhile waits: these are part of the command.
    await document.order.part(() => {
      // The mark goes after the words, which stay: the selection becomes a caret at its end.
      if (words) document.input({ type: "Key", value: { key: "Right", extend: false, word: false } });
      return put({ type: "Put", value: textWith(mark) }, true);
    });
  }

  /** Opens the field of a label clicked in the margin, or of an entry of the index. */
  function openLabel(mark: LabelMark): void {
    const before = JSON.stringify(document.shown?.selection);
    document.input({ type: "Select", value: mark.selection });
    view.inspector = true;
    if (mark.selection.type === "Text") void openPanel(before, true);
    else if (mark.selection.type === "Block") {
      const block = mark.selection.value;
      void tick().then(() => inspector?.focusLabel(block, mark.panel));
    }
  }

  /** Opens the panel of the whole document at the field of what was clicked in the title block. */
  function writeTitle(part: TitlePart): void {
    view.whole = true;
    void tick().then(() => whole?.write(part));
  }

  /** Opens that panel at the field a word of the palette is about; settles when the field has the keyboard. */
  const openDocument = (word: string): Promise<void> => openSetting(DOCUMENT_FIELDS[word] ?? "Title");

  /** Opens that panel at a field, by the name `DocumentPanel` knows it by. */
  async function openSetting(path: string): Promise<void> {
    view.whole = true;
    await tick();
    // The window of a chapter has none of these fields.
    if (whole) await whole.write(path);
    else enterPane("whole");
  }

  /** Shortcuts work in the whole window, whichever part has the keyboard. */
  function keyDown(event: KeyboardEvent): void {
    // While a drawing is edited, the keys are its own; those it has no use for come back (`onkey`).
    if (drawings.open) return;
    if (comparison) {
      // The keys of the pages have nothing to act on.
      if (commands.press(event, onMac(), true, OF_THE_FILE)) event.preventDefault();
      return;
    }
    const target = event.target as HTMLElement;
    // The hidden field of the pages is the document itself; any other field (of a
    // panel, of the source editor) keeps the keys that mean something in a field.
    const inField = target.matches("input, textarea:not(.field), select, [contenteditable=true]");
    work.dismiss(event);
    if (commands.press(event, onMac(), inField) || macros.press(event, inField)) event.preventDefault();
    else if (leavesPane(event)) pages?.focus();
  }

  /** A key that means nothing to the drawing on the canvas: what is about the whole file is done. */
  function keyPastDrawing(event: KeyboardEvent): void {
    if (commands.press(event, onMac(), true, OF_THE_FILE)) event.preventDefault();
  }

  // The diagnostics describe this document while it is open.
  $effect(() => diagnosis()?.describing(() => documentLines(document)));

  /** Asks for a picture, makes it part of the document, and adds a figure with it. */
  async function insertFigure(): Promise<void> {
    const source = await choosePanel();
    if (source !== null) {
      document.input({ type: "PutBlock", value: figureOf(source) });
      view.inspector = true;
    }
    pages?.focus();
  }

  /** Asks for a picture and makes it part of the document; gives its path, `null` when none. */
  async function choosePanel(): Promise<string | null> {
    const path = await backend.choosePicture();
    if (!path) return null;
    let source: string | null = null;
    await work.attempt(async () => {
      source = await document.addPicture(path);
    });
    return source;
  }

  /** The questions being picked from another document. */
  // svelte-ignore state_referenced_locally
  const bank = new BankPicking(backend, document);
  /** The drawing of the document that is edited on the canvas, in place of the pages. */
  // svelte-ignore state_referenced_locally
  const drawings = new Drawings(backend, document, work, () => pages?.focus());

  // The drawing of the figure selected, asked for when a block is selected.
  $effect(() => {
    void document.revision;
    const candidate = figureCandidate(document.shown?.selection);
    if (candidate === null) {
      view.drawing = null;
      return;
    }
    void document.block(candidate).then((block) => {
      view.drawing = drawingOf(block);
      drawings.selected(view.drawing);
    });
  });

  /** What changed since a version, shown in the place of the pages. */
  let comparison: ShownComparison | null = $state.raw(null);
  $effect(() => {
    macros.held = comparison !== null;
  });
  onDestroy(() => void comparison?.pages.close());

  /** Goes back to the pages of the document. */
  async function closeComparison(): Promise<void> {
    const { pages: compared } = comparison ?? {};
    comparison = null;
    await compared?.close();
    await tick();
    pages?.focus();
  }

  /** Writes the pages of the comparison in a PDF. */
  function exportComparison(): void {
    const compared = comparison?.pages;
    if (!compared) return;
    void work.exportWith(say("comparison.file", { name: document.name }), async (path) => {
      await compared.exportPdf(path);
      return [];
    });
  }

  /** What to say of the changes that just came, received or merged from a Word file, until the person has seen it. */
  let merged = $state.raw<{ said: string[]; problems: string[] } | null>(null);

  /** Shows the changes received: a line over the pages says what to look at, the panel lists them. */
  function showReceived(received: Received): void {
    merged = { said: [say("sharing.received", { name: received.from ?? "" }), ...told(received)], problems: [] };
    if (received.to_review > 0 || received.differences > 0) view.review = true;
  }

  /** Shows the whole document, from a chapter that is open alone: its window, or this one. */
  async function openMain(): Promise<void> {
    const main = document.chapter?.main;
    if (!main) return;
    await work.attempt(async () => {
      if (!(await documents.show(main))) onopenat(main);
    });
  }

  /** Opens a chapter alone, from its file, which must hold what is seen here. */
  async function openChapter(file: string): Promise<void> {
    if (await onsaved()) await work.attempt(() => documents.open(document.pathOf(file)));
  }

  /** Asks for the Word file a co-author sent back and merges what they changed. */
  async function mergeWord(): Promise<void> {
    const path = await backend.chooseWordFile();
    if (!path) return;
    await work.attempt(async () => {
      const done = await document.mergeWord(path);
      const shared = (await document.versions.list())?.shared != null;
      const undecided = shared && done.to_review > 0 ? [say("merge.undecided")] : [];
      const said = [say("merge.done", { name: done.from, what: [...told(done), ...undecided].join(" ") })];
      merged = { said, problems: done.problems.map((problem) => problem.message) };
      // The panel that lists what is to be decided opens.
      if (done.to_review > 0 || done.differences > 0) view.review = true;
    });
  }

  /** What was selected last, to know when something else is. */
  let lastSelected = "";
  // The panel of what is selected opens by itself when a formula, a citation or a
  // whole block gets selected. Not again while the same one is: the person may have closed it, and every change of the
  // document, its layout included, says again what is selected.
  $effect(() => {
    const shown = document.shown;
    const selected = JSON.stringify(shown?.selection);
    if (selected === lastSelected) return;
    lastSelected = selected;
    if (shown?.atom || shown?.selection.type === "Block") view.inspector = true;
  });

  /** How many changes of the layout waited for a decision when that was last asked. */
  let proposed = 0;
  // What there is to review is asked again after every change of the document.
  $effect(() => {
    void document.revision;
    // A Typst project has no tracked changes.
    if (document.sourceOnly) return;
    void document.review().then((found) => {
      review = found;
      view.tracking = found?.tracking ?? false;
      // What nothing on the pages says: a layout proposed, and a choice between two versions of something outside the text.
      const layouts = (found?.layouts.length ?? 0) + (found?.differences.length ?? 0);
      view.changes = (found?.changes.length ?? 0) + layouts;
      // A layout that is proposed shows nowhere on the pages: the panel opens by itself.
      if (layouts > proposed) view.review = true;
      proposed = layouts;
    });
  });

  /** Whether the problems panel was open once: closed since, it stays so until it is asked for. */
  let problemsSeen = false;
  // It opens by itself the first time the document has an error. The status bar then says how many there are.
  $effect(() => {
    if (view.problems) problemsSeen = true;
    else if (!problemsSeen && document.diagnostics.some((problem) => problem.severity === "Error")) view.problems = true;
  });

  // The name of the document, with a dot when it is not saved, as the window's title.
  $effect(() => {
    window.document.title = `${document.modified ? "• " : ""}${document.title} — decker Write`;
  });

  /** Closes a panel with its button: the keyboard goes back to the text. */
  function shut(panel: () => void): void {
    panel();
    pages?.focus();
  }
</script>

<svelte:window onkeydown={keyDown} />

<div class="editor">
  <Menus {commands} {menus} onclose={() => pages?.focus()} />
  <MacroLayer {macros} />
  <AssistantBar {assistants} />
  {#if document.sourceOnly}
    <div class="bar">
      <Toolbar {commands} items={["zoomOut", "zoomIn"]} />
    </div>
  {:else}
    <div class="bar" inert={comparison !== null}>
      <Toolbar {commands} items={["undo", "redo", "|"]} />
      <ShapePicker bind:this={shapes} {document} onwent={() => pages?.focus()} />
      <Toolbar
        {commands}
        items={[
          "|", "bold", "italic", "underline", "strike", "code", "superscript", "subscript", "highlight", "link", "|",
          "bulletList", "numberList", "|",
          "insertFigure", "insertTable", "insertFormula", "insertEquation", "insertCitation", "openBibliography", "|",
          "addComment", "trackChanges", "|", "zoomOut", "zoomIn",
        ]}
      />
    </div>
  {/if}

  {#if view.find && !comparison}
    <FindBar
      {finder}
      onclose={() => {
        view.find = false;
        pages?.focus();
      }}
    />
  {/if}

  {#if view.format && !comparison}
    <FormatBar
      style={document.shown?.style}
      onchange={(value) => document.input({ type: "Style", value })}
      mode={view.format}
      onopen={(address) => void work.openAddress(address)}
      onclose={() => {
        view.format = null;
        pages?.focus();
      }}
    />
  {/if}

  <input bind:this={bibFileField} type="file" accept=".bib,.json" hidden data-bib-file onchange={() => void bibFileChosen()} />
  {#if merged}
    <Told
      text={merged.said.join(" ")}
      problems={merged.problems}
      label={say("merge.problems")}
      onclose={() => (merged = null)}
    />
  {/if}
  {#if document.chapter}<ChapterBar file={document.chapter.file} onmain={() => void openMain()} />{/if}
  <FileNews file={document} {work} copies={!document.chapter} />
  <DrawingsBox {work} />
  <ChapterBox {work} />
  <EditionBox {work} />
  <ReplaceBox {work} />

  {#if drawings.open}
    <div class="middle"><Drawing {backend} drawing={drawings.open} onkey={keyPastDrawing} onclose={() => void drawings.close()} /></div>
  {:else if comparison}
    <div class="middle"><Comparison {comparison} onexport={exportComparison} onclose={() => void closeComparison()} /></div>
  {:else}
  <div class="middle">
    {#if view.outline && !document.sourceOnly}
      <aside data-pane="outline"><Outline {document} onwent={(block) => pages?.goToTop(block)} onalone={openChapter} /></aside>
    {/if}
    {#if view.source || document.sourceOnly}
      <section class="source" data-pane="source"><SourcePanel {document} forms={!document.sourceOnly} followed={thingOfDocument(document.shown?.selection)} sought={view.sought} ongo={(thing) => void gotoBlock(document, thing.block)} /></section>
    {/if}
    <!-- A double click on a figure that is a drawing opens it; the pages take the keys. -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="text">
      <ContinueLine {document} ongo={() => void continueWhereLeft(document).then(() => pages?.reveal())} />
      <main data-pane="text" ondblclick={() => drawings.doubleClick(view.drawing)}><Pages bind:this={pages} {document} zoom={view.zoom ?? view.fits} bind:fits={view.fits} bind:reading readonly={document.sourceOnly || macros.busy} oncontext={(x, y) => (pageMenu = { x, y })} ontitle={writeTitle} onlabel={openLabel} /></main>
    </div>
    {#if document.sourceOnly}
      <!-- A Typst project has no panels but what Typst says about it. -->
      {#if view.problems}
        <aside class="right side-panels"><SidePanel name="problems" onclose={() => shut(() => (view.problems = false))}><Problems {document} /></SidePanel></aside>
      {/if}
    {:else if view.inspector || view.problems || view.review || view.whole || view.versions || docked || macros.panel}
      <aside class="right side-panels">
        {#if view.inspector}
          <SidePanel name="inspector" onclose={() => shut(() => (view.inspector = false))}>
            <Inspector bind:this={inspector} {document} onwent={() => pages?.focus()} ondrawing={(source) => void drawings.edit(source)} onaddpicture={choosePanel} />
          </SidePanel>
        {/if}
        {#if view.whole}
          <SidePanel name="whole" onclose={() => shut(() => (view.whole = false))}>{#if document.chapter}<p class="of-main">{say("chapter.panel")}</p>{:else}<DocumentPanel bind:this={whole} {document} />{/if}</SidePanel>
        {/if}
        {#if view.review}
          <SidePanel name="review" onclose={() => shut(() => (view.review = false))}>
            <Review {document} {backend} {review} bind:commenting onwent={() => pages?.focus()} />
          </SidePanel>
        {/if}
        <!-- The panels that can have a window of their own, when the person keeps them here. -->
        {#each DETACHABLE as panel (panel.id)}
          {@const Panel = componentOf(panel.id, document)}
          {#if panels.isDocked(panel.id) && Panel}
            <SidePanel name={panel.id} onclose={() => shut(() => panels.show(panel.id))}>
              <Panel {document} newRequest={panels.creating[panel.id] ?? 0} onwent={() => pages?.focus()} onplace={() => panels.detach(panel.id)} />
            </SidePanel>
          {/if}
        {/each}
        {#if macros.panel}
          <SidePanel name="macros" onclose={() => shut(() => (macros.panel = false))}><MacroPanel {macros} /></SidePanel>
        {/if}
        {#if view.versions}
          <SidePanel name="versions" onclose={() => shut(() => (view.versions = false))}><Versions of={document} {document} onsign={onsettings} onreceived={showReceived} oncompared={(found) => (comparison = found)} /></SidePanel>
        {/if}
        {#if view.problems}
          <SidePanel name="problems" onclose={() => shut(() => (view.problems = false))}><Problems {document} onwent={() => pages?.focus()} /></SidePanel>
        {/if}
      </aside>
    {/if}
  </div>
  {/if}

  <WriteStatus {document} {macros} tracking={view.tracking} changes={view.changes} onreview={() => (view.review = true)} onproblems={view.problems ? null : () => (view.problems = true)} inspector={view.inspector} onproperties={() => view.toggleProperties()} onchoose={(x, y) => {
      languagePlace = { x, y };
      view.language = "selection";
    }} counts={documentCounts(
      document.pages.length,
      document.counts?.words ?? null,
      document.shown?.selected?.words ?? null,
      document.shown?.section?.words ?? null,
      document.laying,
      { rank: reading, label: document.pages[reading]?.label ?? null },
    )} zoom={view.zoom ?? view.fits} />

  <Boxes {document} {commands} bind:view {work} menus={document.chapter ? chapterMenus(macros) : documentMenus(macros)} {macros} settings={document.chapter ? [] : settingPlaces((path) => document.order.until(openSetting(path)))} bind:pageMenu bind:languagePlace onback={() => pages?.focus()} />
  <BankPicker picking={bank} onclose={() => pages?.focus()} />
</div>

<style>
  .editor {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  .bar {
    display: flex;
    align-items: center;
    padding: 3px 8px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
  }
  .middle {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .text {
    position: relative;
    display: flex;
    flex: 1;
    min-width: 0;
  }
  main {
    flex: 1;
    min-width: 0;
  }
  .source {
    flex: 1;
    min-width: 0;
    border-right: 1px solid var(--line);
  }
  .of-main {
    /* The button that closes the panel is at the right. */
    padding: 6px 44px 12px 12px;
    color: var(--ink-soft);
  }
  aside {
    width: 220px;
    flex: none;
    border-right: 1px solid var(--line);
  }
  aside.right {
    width: 296px;
    border-right: 0;
    border-left: 1px solid var(--line);
  }
</style>
