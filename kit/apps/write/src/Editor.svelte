<!--
  The window of an open document: toolbar, outline, pages, problems, status bar.

  The parts come from the shared front end (kit/apps/ui); this file only says which
  ones decker Write shows and where.
-->
<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { loadFonts } from "$ui/document/fonts.svelte";
  import { enterPane, leavesPane, movePane } from "$ui/commands/panes";
  import { onMac } from "$ui/commands/shortcut";
  import type { OpenDocument } from "$ui/document/open.svelte";
  import { documentFinder } from "$ui/document/finder";
  import DocumentPanel from "$ui/parts/DocumentPanel.svelte";
  import FindBar from "$ui/parts/FindBar.svelte";
  import FormatBar from "$ui/parts/FormatBar.svelte";
  import Inspector from "$ui/parts/Inspector.svelte";
  import Menus from "$ui/parts/Menus.svelte";
  import Outline from "$ui/parts/Outline.svelte";
  import Pages from "$ui/parts/Pages.svelte";
  import Help from "$ui/parts/Help.svelte";
  import { diagnosis } from "$ui/diagnosis/diagnosis.svelte";
  import { documentLines } from "$ui/diagnosis/page";
  import PdfDialog from "$ui/parts/PdfDialog.svelte";
  import { documentPdf } from "$ui/document/pdfSubject";
  import Palette from "$ui/parts/Palette.svelte";
  import Problems from "$ui/parts/Problems.svelte";
  import { Assistants } from "$ui/assistants/assistants.svelte";
  import AssistantBar from "$ui/parts/assistants/AssistantBar.svelte";
  import { Macros } from "$ui/macros/macros.svelte";
  import MacroLayer from "$ui/parts/macros/MacroLayer.svelte";
  import MacroPanel from "$ui/parts/macros/MacroPanel.svelte";
  import Review from "$ui/parts/Review.svelte";
  import Versions from "$ui/parts/Versions.svelte";
  import ShapePicker from "$ui/parts/ShapePicker.svelte";
  import Source from "$ui/parts/Source.svelte";
  import WriteStatus from "$ui/parts/WriteStatus.svelte";
  import PageMenu from "$ui/parts/PageMenu.svelte";
  import LanguageMenu from "$ui/parts/LanguageMenu.svelte";
  import Toolbar from "$ui/parts/Toolbar.svelte";
  import { languageChange, type LanguageTarget } from "$ui/document/languageChoice";
  import { passageOf } from "$ui/document/review";
  import { documentCounts } from "$ui/document/pages";
  import type { Review as Reviewed } from "$ui/wire/Review";
  import type { Span } from "$ui/wire/Span";
  import type { TitlePart } from "$ui/wire/TitlePart";
  import type { InlineKind } from "$ui/wire/InlineKind";
  import type { Input } from "$ui/wire/Input";
  import { NEW_FORMULA, textWith } from "$ui/document/atoms";
  import { say } from "$ui/words/words";
  import { drawingOf, figureCandidate } from "$ui/document/drawing";
  import { RAW, selectedWords } from "$ui/document/insert";
  import { DETACHABLE } from "$ui/panels/panels";
  import { Panels } from "$ui/panels/panels.svelte";
  import { PANEL_COMPONENTS } from "$ui/panels/registry";
  import type { PanelWindows } from "$ui/panels/windows";
  import { commandsOf, type Window } from "./commands";
  import { gotoMisspelt } from "./misspelt";
  import { FileWork } from "$ui/session/fileWork.svelte";
  import FileNews from "$ui/parts/FileNews.svelte";
  import Told from "$ui/parts/Told.svelte";
  import Drawing from "./Drawing.svelte";
  import { Drawings } from "./drawings.svelte";
  import { documentMenus, PROJECT_MENUS } from "./menus";

  interface Props {
    backend: Backend;
    document: OpenDocument;
    /** Opens, finds and closes the windows of the panels that have one of their own. */
    windows: PanelWindows;
    /** Asks which document and opens it instead of this one. */
    onopen: () => void;
    /** Asks where and makes a new document, opened instead of this one. */
    oncreate: () => void;
    /** Opens the document in a folder instead of this one. */
    onopenat: (path: string) => void;
    /** Notes that this file goes on at another path: it was saved there. */
    onmoved: (path: string) => void;
    /** Asks for a file of another format and opens it as a new document. */
    onimport: () => void;
    /** Opens the box where the person sets their name. */
    onsettings: () => void;
  }
  let { backend, document, windows, onopen, oncreate, onopenat, onmoved, onimport, onsettings }: Props = $props();

  /** The pages component, to give it the keyboard back after a click elsewhere. */
  let pages: Pages | undefined = $state();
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

  /** What choosing a language does for what the list was opened for: the selection or the paragraph. */
  function languagePicked(target: LanguageTarget): (tag: string | null) => void {
    return (tag) => {
      const change = languageChange(target, tag, document.shown?.selection);
      if (change === null) return;
      if ("input" in change) document.input(change.input);
      else document.run(change.command);
    };
  }

  /** What this window does with other files: a copy, exports. */
  // svelte-ignore state_referenced_locally
  const work = new FileWork(backend, document, { open: (path) => onopenat(path), moved: (path) => onmoved(path), settle: closeDrawing });
  /** Ends the drawing that is open: a copy of the document is made with what it holds. */
  function closeDrawing(): Promise<void> {
    return drawings.close();
  }
  /** The macros of this document: the list, the run in progress, its output. */
  // svelte-ignore state_referenced_locally
  const macros = new Macros(backend, document.session);
  // svelte-ignore state_referenced_locally
  void loadFonts(backend, document.session);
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
  const view: Window = $state({
    macros,
    zoom: null,
    fits: 1,
    outline: true,
    problems: false,
    source: false,
    palette: false,
    help: false,
    saveAs: () => void work.saveAs(),
    saveAsFolder: () => void work.saveAs(true),
    openFolder: () => void work.openFolder(),
    find: false,
    inspector: false,
    insertFormula: () => insert({ type: "Put", value: textWith(NEW_FORMULA) }, true),
    insertCitation: () => pages?.name(),
    addBibEntries: () => bibFileField?.click(),
    insertEquation: () =>
      insert({ type: "PutBlock", value: { type: "Equation", value: { source: "x", numbered: true, alt: "" } } }, false),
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
    insertCode: () =>
      insert({ type: "PutBlock", value: { type: "Code", value: { source: "", language: "", caption: [] } } }, false),
    insertFigure: () => void insertFigure(),
    insertDrawing: () => void drawings.insert(),
    editDrawing: () => {
      if (view.drawing) void drawings.edit(view.drawing);
    },
    drawing: null,
    open: () => onopen(),
    create: () => oncreate(),
    importFile: () => onimport(),
    settings: () => onsettings(),
    pdf: false,
    exportPdf: () => (view.pdf = true),
    mergeWord: () => void mergeWord(),
    exportTypst: () => void work.exportAs("TypstProject", `${document.name}-typst`),
    exportLatex: () => void work.exportAs("Latex", `${document.name}-latex`),
    exportWord: () => void work.exportAs("Word", `${document.name}.docx`),
    exportPandoc: () => void work.exportAs("Pandoc", `${document.name}-pandoc`),
    format: null,
    openAddress: (address) => void work.openAddress(address),
    insertRaw: () => insert({ type: "PutBlock", value: RAW }, false),
    insertIndexEntry: () => void insertIndexEntry(),
    entered: (pane) => void tick().then(() => enterPane(pane)),
    movePane: (forward) => movePane(forward, () => pages?.focus()),
    toggleProperties: () => {
      if (inspector?.hasFocus()) pages?.focus();
      else if (view.inspector) inspector?.focusFirst();
      else {
        view.inspector = true;
        void tick().then(() => inspector?.focusFirst());
      }
    },
    gotoMisspelt: (forward) => {
      const menu = { closeMenu: () => (pageMenu = null), reveal: () => pages?.reveal(), menuAtCaret: () => pages?.menuAtCaret() };
      void gotoMisspelt(document, menu, forward);
    },
  });
  // The editor is made anew for another document (see App.svelte), so the document
  // of the first drawing is the document for good.
  // svelte-ignore state_referenced_locally
  const commands = commandsOf(document, view);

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

  // The editor is made anew for another document: what kind it is does not change.
  // svelte-ignore state_referenced_locally
  const menus = document.sourceOnly ? PROJECT_MENUS : documentMenus(macros);

  /**
   * Puts something new in the document and opens its panel with the keyboard in it.
   * An atom of a line (`inLine`) is left selected by a step back with Shift, which is
   * what makes its panel show; a block is selected by the session itself.
   */
  function insert(input: Input, inLine: boolean): void {
    document.input(input);
    if (inLine) document.input({ type: "Key", value: { key: "Left", extend: true, word: false } });
    view.inspector = true;
    // The panel is drawn after this function returns: `tick` waits for it.
    void tick().then(() => inspector?.focusSoon());
  }

  /**
   * Marks the place after the selection for the index, under the selected words, and
   * opens the panel of the mark to change its entry.
   */
  async function insertIndexEntry(): Promise<void> {
    const words = await selectedWords(document);
    // The mark goes after the words, which stay: the selection becomes a caret at its end.
    if (words) document.input({ type: "Key", value: { key: "Right", extend: false, word: false } });
    const mark: InlineKind = { type: "IndexMark", value: { entry: [words || say("index.new")] } };
    insert({ type: "Put", value: textWith(mark) }, true);
  }

  /** Opens the panel of the whole document at the field of what was clicked in the title block. */
  function writeTitle(part: TitlePart): void {
    view.whole = true;
    void tick().then(() => whole?.write(part));
  }

  /** Shortcuts work in the whole window, whichever part has the keyboard. */
  function keyDown(event: KeyboardEvent): void {
    // While a drawing is edited, the keys are its own (see Drawing.svelte).
    if (drawings.open) return;
    const target = event.target as HTMLElement;
    // The hidden field of the pages is the document itself; any other field (of a
    // panel, of the source editor) keeps the keys that mean something in a field.
    const inField = target.matches("input, textarea:not(.field), select, [contenteditable=true]");
    work.dismiss(event);
    if (commands.press(event, onMac(), inField)) event.preventDefault();
    else if (leavesPane(event)) pages?.focus();
  }

  // The diagnostics describe this document while it is open.
  $effect(() => diagnosis()?.describing(() => documentLines(document)));

  /** Asks for a picture, makes it part of the document, and adds a figure with it. */
  async function insertFigure(): Promise<void> {
    const source = await choosePanel();
    if (source !== null) {
      const picture = { source, caption: [], label: null, alt: "", crop: null };
      document.input({ type: "PutBlock", value: { type: "Figure", value: { pictures: [picture], caption: [], width: null } } });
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

  /** What was just merged from a Word file, until the person has seen it. */
  let merged = $state<{ from: string; conflicts: number; problems: string[] } | null>(null);

  /** Asks for the Word file a co-author sent back and merges what they changed. */
  async function mergeWord(): Promise<void> {
    const path = await backend.chooseWordFile();
    if (!path) return;
    await work.attempt(async () => {
      const done = await document.mergeWord(path);
      merged = { from: done.from, conflicts: done.conflicts, problems: done.problems.map((problem) => problem.message) };
      // Their changes are there to accept or reject: the panel that lists them opens.
      view.review = true;
    });
  }

  // The panel of what is selected opens by itself when a formula, a citation or a
  // whole block gets selected.
  $effect(() => {
    if (document.shown?.atom || document.shown?.selection.type === "Block") view.inspector = true;
  });

  // What there is to review is asked again after every change of the document.
  $effect(() => {
    void document.revision;
    // A Typst project has no tracked changes.
    if (document.sourceOnly) return;
    void document.review().then((found) => {
      review = found;
      view.tracking = found?.tracking ?? false;
      view.changes = found?.changes.length ?? 0;
    });
  });

  // The problems panel opens by itself when the document has an error.
  $effect(() => {
    if (document.diagnostics.some((problem) => problem.severity === "Error")) view.problems = true;
  });

  // The name of the document, with a dot when it is not saved, as the window's title.
  $effect(() => {
    window.document.title = `${document.modified ? "• " : ""}${document.name} — decker Write`;
  });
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
    <div class="bar">
      <Toolbar {commands} items={["undo", "redo", "|"]} />
      <ShapePicker {document} onwent={() => pages?.focus()} />
      <Toolbar
        {commands}
        items={[
          "|", "bold", "italic", "underline", "strike", "code", "superscript", "subscript", "highlight", "link", "|",
          "insertFormula", "insertEquation", "openBibliography", "|", "zoomOut", "zoomIn",
        ]}
      />
    </div>
  {/if}

  {#if view.find}
    <FindBar
      {finder}
      onclose={() => {
        view.find = false;
        pages?.focus();
      }}
    />
  {/if}

  {#if view.format}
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
      text={[say("merge.done", { name: merged.from }), merged.conflicts > 0 ? say("sharing.conflicts", { count: merged.conflicts }) : ""].join(" ").trim()}
      problems={merged.problems}
      label={say("merge.problems")}
      onclose={() => (merged = null)}
    />
  {/if}
  <FileNews file={document} {work} />

  {#if drawings.open}
    <div class="middle"><Drawing {backend} drawing={drawings.open} onclose={() => void drawings.close()} /></div>
  {:else}
  <div class="middle">
    {#if view.outline && !document.sourceOnly}
      <aside data-pane="outline"><Outline {document} onwent={() => pages?.focus()} /></aside>
    {/if}
    {#if view.source || document.sourceOnly}
      <section class="source" data-pane="source"><Source {document} /></section>
    {/if}
    <!-- A double click on a figure that is a drawing opens it; the pages take the keys. -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <main data-pane="text" ondblclick={() => drawings.doubleClick(view.drawing)}><Pages bind:this={pages} {document} zoom={view.zoom ?? view.fits} bind:fits={view.fits} readonly={document.sourceOnly || macros.busy} oncontext={(x, y) => (pageMenu = { x, y })} ontitle={writeTitle} /></main>
    {#if document.sourceOnly}
      <!-- A Typst project has no panels but what Typst says about it. -->
      {#if view.problems}
        <aside class="right"><div class="half" data-pane="problems"><Problems {document} /></div></aside>
      {/if}
    {:else if view.inspector || view.problems || view.review || view.whole || view.versions || docked || macros.panel}
      <aside class="right">
        {#if view.inspector}
          <div class="half" data-pane="inspector">
            <Inspector bind:this={inspector} {document} onwent={() => pages?.focus()} ondrawing={(source) => void drawings.edit(source)} onaddpicture={choosePanel} />
          </div>
        {/if}
        {#if view.whole}
          <div class="half" data-pane="whole"><DocumentPanel bind:this={whole} {document} /></div>
        {/if}
        {#if view.review}
          <div class="half" data-pane="review">
            <Review {document} {review} bind:commenting onwent={() => pages?.focus()} />
          </div>
        {/if}
        <!-- The panels that can have a window of their own, when the person keeps them here. -->
        {#each DETACHABLE as panel (panel.id)}
          {@const Panel = PANEL_COMPONENTS[panel.id]}
          {#if panels.isDocked(panel.id) && Panel}
            <div class="half" data-pane={panel.id}>
              <Panel {document} newRequest={panels.creating[panel.id] ?? 0} onwent={() => pages?.focus()} onplace={() => panels.detach(panel.id)} />
            </div>
          {/if}
        {/each}
        {#if macros.panel}
          <div class="half" data-pane="macros"><MacroPanel {macros} /></div>
        {/if}
        {#if view.versions}
          <div class="half" data-pane="versions"><Versions of={document} {document} onsign={onsettings} oncompared={() => (view.review = true)} /></div>
        {/if}
        {#if view.problems}
          <div class="half" data-pane="problems"><Problems {document} onwent={() => pages?.focus()} /></div>
        {/if}
      </aside>
    {/if}
  </div>
  {/if}

  <WriteStatus {document} inspector={view.inspector} onproperties={() => view.toggleProperties()} onchoose={(x, y) => {
      languagePlace = { x, y };
      view.language = "selection";
    }} counts={documentCounts(
      document.pages.length,
      document.counts?.words ?? null,
      document.shown?.selected?.words ?? null,
      document.shown?.section?.words ?? null,
      document.laying,
    )} zoom={view.zoom ?? view.fits} />

  {#if pageMenu}
    <PageMenu
      {document}
      {commands}
      x={pageMenu.x}
      y={pageMenu.y}
      onclose={() => {
        pageMenu = null;
        pages?.focus();
      }}
    />
  {/if}
  {#if view.language}
    <LanguageMenu
      languages={() => document.spell.languages()}
      onpick={languagePicked(view.language)}
      x={languagePlace?.x ?? window.innerWidth / 2 - 100}
      y={languagePlace?.y ?? 120}
      onclose={() => {
        view.language = null;
        languagePlace = null;
        pages?.focus();
      }}
    />
  {/if}
  {#if view.pdf}
    <PdfDialog
      subject={documentPdf(document)}
      onexport={(choices, _, keep) => {
        view.pdf = false;
        pages?.focus();
        void work.exportWith(`${document.name}.pdf`, async (path) => {
          keep();
          await document.exportPdf(path, choices);
          return [];
        });
      }}
      onclose={() => {
        view.pdf = false;
        pages?.focus();
      }}
    />
  {/if}
  {#if view.help}
    <Help
      {commands}
      menus={documentMenus(macros)}
      onclose={() => {
        view.help = false;
        pages?.focus();
      }}
    />
  {/if}
  {#if view.palette}
    <Palette
      {commands}
      onclose={() => {
        view.palette = false;
        pages?.focus();
      }}
    />
  {/if}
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
  main {
    flex: 1;
    min-width: 0;
  }
  .source {
    flex: 1;
    min-width: 0;
    border-right: 1px solid var(--line);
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
    display: flex;
    flex-direction: column;
  }
  /* The panels of the right side share its height. */
  .half {
    flex: 1;
    min-height: 0;
  }
  .half + .half {
    border-top: 1px solid var(--line);
  }
</style>
