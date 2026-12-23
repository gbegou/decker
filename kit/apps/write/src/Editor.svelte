<!--
  The window of an open document: toolbar, outline, pages, remarks, status bar.

  The parts come from the shared front end (kit/apps/ui); this file only says which
  ones decker Write shows and where.
-->
<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import type { Backend } from "$ui/backend/backend";
  import { loadFonts } from "$ui/document/fonts.svelte";
  import type { ExportFormat } from "$ui/wire/ExportFormat";
  import { enterPane, leavesPane, movePane } from "$ui/commands/panes";
  import { onMac } from "$ui/commands/shortcut";
  import type { OpenDocument } from "$ui/document/open.svelte";
  import { documentFinder } from "$ui/document/finder";
  import DocumentPanel from "$ui/parts/DocumentPanel.svelte";
  import FindBar from "$ui/parts/FindBar.svelte";
  import FormatBar from "$ui/parts/FormatBar.svelte";
  import Inspector from "$ui/parts/Inspector.svelte";
  import Menus, { type Menu } from "$ui/parts/Menus.svelte";
  import Outline from "$ui/parts/Outline.svelte";
  import Pages from "$ui/parts/Pages.svelte";
  import Help from "$ui/parts/Help.svelte";
  import { DIAGNOSIS_ITEMS } from "$ui/diagnosis/commands";
  import { diagnosis } from "$ui/diagnosis/diagnosis.svelte";
  import { documentLines } from "$ui/diagnosis/page";
  import Palette from "$ui/parts/Palette.svelte";
  import Remarks from "$ui/parts/Remarks.svelte";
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
  import type { InlineKind } from "$ui/wire/InlineKind";
  import type { Input } from "$ui/wire/Input";
  import { NEW_FORMULA, textWith } from "$ui/document/atoms";
  import { say } from "$ui/words/words";
  import { drawingFigure, drawingOf, figureCandidate } from "$ui/document/drawing";
  import { RAW, selectedWords } from "$ui/document/insert";
  import { DETACHABLE } from "$ui/panels/panels";
  import { Panels } from "$ui/panels/panels.svelte";
  import { PANEL_COMPONENTS } from "$ui/panels/registry";
  import type { PanelWindows } from "$ui/panels/windows";
  import { OpenPresentation } from "$ui/slides/open.svelte";
  import { commandsOf, TABLE_MENU, type Window } from "./commands";
  import { gotoMisspelt } from "./misspelt";
  import Drawing from "./Drawing.svelte";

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
    /** Opens the copy this document was just saved as, instead of it. */
    oncopied: (path: string) => void;
    /** Asks for a file of another format and opens it as a new document. */
    onimport: () => void;
    /** Opens the box where the person sets their name. */
    onsettings: () => void;
  }
  let { backend, document, windows, onopen, oncreate, onopenat, oncopied, onimport, onsettings }: Props = $props();

  /** The pages component, to give it the keyboard back after a click elsewhere. */
  let pages: Pages | undefined = $state();
  /** The panel of what is selected, to give it the keyboard after an insertion. */
  let inspector: Inspector | undefined = $state();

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
    remarks: false,
    source: false,
    palette: false,
    help: false,
    saveAs: () => void saveAs(),
    saveAsFolder: () => void saveAs(true),
    openFolder: () => void openFolder(),
    find: false,
    inspector: false,
    insertFormula: () => insert({ type: "Put", value: textWith(NEW_FORMULA) }, true),
    insertCitation: () => pages?.name(),
    addWorks: () => worksField?.click(),
    insertEquation: () =>
      insert({ type: "PutBlock", value: { type: "Equation", value: { source: "x", numbered: true } } }, false),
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
    insertDrawing: () => void insertDrawing(),
    editDrawing: () => {
      if (view.drawing) void editDrawing(view.drawing);
    },
    drawing: null,
    open: () => onopen(),
    create: () => oncreate(),
    importFile: () => onimport(),
    settings: () => onsettings(),
    exportPdf: () => void exportPdf(),
    mergeWord: () => void mergeWord(),
    exportTypst: () => void exportFolder("TypstProject", "typst"),
    exportLatex: () => void exportFolder("Latex", "latex"),
    exportWord: () => void exportTo("Word", `${document.name}.docx`),
    exportPandoc: () => void exportFolder("Pandoc", "pandoc"),
    format: null,
    openAddress: (address) => void openAddress(address),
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

  /** The menus of a Typst project: it is edited as source, so most commands are not for it. */
  const projectMenus: Menu[] = [
    { title: "menu.file", items: ["newDocument", "open", "openFolder", "importFile", "save", "saveAs", "saveAsFolder", "|", "exportPdf", "|", "settings"] },
    { title: "menu.view", items: ["toggleRemarks", "|", "zoomIn", "zoomOut", "zoomReset"] },
    { title: "menu.help", items: DIAGNOSIS_ITEMS },
  ];

  /** The file input that asks for a `.bib` file; the command clicks it. */
  let worksField: HTMLInputElement | undefined = $state();

  /** Adds the works of the file chosen to the bibliography. */
  async function worksChosen(): Promise<void> {
    const file = worksField?.files?.[0];
    if (!worksField || !file) return;
    await document.importWorks(await file.text());
    // The same file can be chosen again.
    worksField.value = "";
    pages?.focus();
  }

  /** What the find bar searches. The title block is written in the panel of the whole document. */
  // svelte-ignore state_referenced_locally
  const finder = documentFinder(document, () => {
    view.whole = true;
    void tick().then(() => enterPane("whole"));
  });

  /** The menu bar: every command is in one of these. */
  const documentMenus: Menu[] = [
    { title: "menu.file", items: ["newDocument", "open", "openFolder", "importFile", "save", "saveAs", "saveAsFolder", "toggleVersions", "|", "exportPdf", "exportTypst", "exportLatex", "exportWord", "exportPandoc", "|", "mergeWord", "|", "settings"] },
    { title: "menu.edit", items: ["undo", "redo", "|", "cut", "copy", "paste", "pastePlain", "pasteSource", "|", "find", "selectAll", "|", "palette"] },
    {
      title: "menu.insert",
      items: [
        "insertFormula", "insertEquation", "insertCitation", "addWorks", "openBibliography", "openNotations", "insertNote", "|",
        "insertFigure", "insertDrawing", "editDrawing", "insertTable", "insertCode", "insertRaw", "|",
        "insertPageBreak", "insertAppendix", "|",
        "insertContents", "insertFigureList", "insertTableList", "insertIndex", "insertIndexEntry",
        "insertSymbolList", "insertAcronymList", "|", "newWork", "newNotation",
      ],
    },
    {
      title: "menu.format",
      items: [
        "paragraph", "heading1", "heading2", "heading3", "bulletList", "numberList", "|",
        "bold", "italic", "underline", "strike", "code", "|",
        "superscript", "subscript", "smallCaps", "|",
        "highlight", "textColor", "|",
        "link", "openLink", "removeLink", "|",
        "charStyle", "clearCharStyle", "|",
        "clearStyle",
      ],
    },
    {
      title: "menu.table",
      items: ["insertTable", "|", ...TABLE_MENU],
      names: { insertTable: "insertTable.inMenu" },
    },
    { title: "menu.review", items: ["trackChanges", "|", "addComment", "|", "acceptAll", "rejectAll", "|", "nextMisspelt", "previousMisspelt", "toggleSpelling", "languageSelection", "languageParagraph"] },
    {
      title: "menu.view",
      items: [
        "toggleOutline", "toggleSource", "toggleInspector", "properties", "toggleDocument", "toggleReview", "toggleBibliography", "toggleNotations", "toggleVersions", "toggleRemarks",
        "|",
        "nextPane", "previousPane", "|",
        "zoomIn", "zoomOut", "zoomReset",
      ],
    },
    {
      title: "menu.macros",
      items: ["newMacro", "openMacroFolder", "stopMacro", "toggleMacros", "macroInterpreter"],
      more: () => macros.entries(),
      onopen: () => void macros.refresh(),
    },
    { title: "menu.help", items: ["help", "|", ...DIAGNOSIS_ITEMS] },
  ];

  // The editor is made anew for another document: what kind it is does not change.
  // svelte-ignore state_referenced_locally
  const menus = document.sourceOnly ? projectMenus : documentMenus;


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

  /**
   * A message that only tells something done goes with the next key: nobody has to close it.
   * One with remarks to read stays, until Escape or its button.
   */
  function dismiss(event: KeyboardEvent): void {
    if (["Control", "Shift", "Alt", "Meta"].includes(event.key)) return;
    document.told = null;
    if (exported && (event.key === "Escape" || exported.remarks.length === 0)) exported = null;
  }

  /** Shortcuts work in the whole window, whichever part has the keyboard. */
  function keyDown(event: KeyboardEvent): void {
    // While a drawing is edited, the keys are its own (see Drawing.svelte).
    if (drawing) return;
    const target = event.target as HTMLElement;
    // The hidden field of the pages is the document itself; any other field (of a
    // panel, of the source editor) keeps the keys that mean something in a field.
    const inField = target.matches("input, textarea:not(.field), select, [contenteditable=true]");
    dismiss(event);
    if (commands.press(event, onMac(), inField)) event.preventDefault();
    else if (leavesPane(event)) pages?.focus();
  }

  // The diagnostics describe this document while it is open.
  $effect(() => diagnosis()?.describing(() => documentLines(document)));

  /** Says why something the person asked could not be done. */
  function refuse(error: unknown): void {
    document.refused = String(error instanceof Error ? error.message : error);
  }

  /** Asks for a picture, makes it part of the document, and adds a figure with it. */
  async function insertFigure(): Promise<void> {
    const path = await backend.choosePicture();
    if (!path) return;
    try {
      const source = await document.addPicture(path);
      const picture = { source, caption: [], label: null, alt: "", crop: null };
      document.input({ type: "PutBlock", value: { type: "Figure", value: { pictures: [picture], caption: [], width: null } } });
      view.inspector = true;
    } catch (error) {
      refuse(error);
    }
    pages?.focus();
  }

  /** Asks for a picture and makes it part of the document; gives its path, `null` when none. */
  async function choosePanel(): Promise<string | null> {
    const path = await backend.choosePicture();
    if (!path) return null;
    try {
      return await document.addPicture(path);
    } catch (error) {
      refuse(error);
      return null;
    }
  }

  /** The drawing being edited on the canvas, in place of the pages; `null` when none is. */
  let drawing: OpenPresentation | null = $state(null);

  /** Makes a new drawing, adds a figure with it, and opens it on the canvas. */
  async function insertDrawing(): Promise<void> {
    try {
      const source = await document.addDrawing();
      document.input({ type: "PutBlock", value: drawingFigure(source) });
      await editDrawing(source);
    } catch (error) {
      refuse(error);
    }
  }

  /** Opens a drawing of the document on the canvas, in a session of its own. */
  async function editDrawing(source: string): Promise<void> {
    if (drawing) return;
    try {
      const opened = await OpenPresentation.openDrawing(backend, document.session, source, document.author);
      // Each save of the drawing shows on the pages.
      opened.onsaved = () => document.refresh();
      drawing = opened;
    } catch (error) {
      refuse(error);
    }
  }

  /** Saves the drawing, closes its session and goes back to the text. */
  async function closeDrawing(): Promise<void> {
    const closing = drawing;
    if (!closing) return;
    drawing = null;
    closing.save();
    // The session saves before it closes: the pages are typeset again after both.
    await closing.close();
    document.refresh();
    pages?.focus();
  }

  /** Whether a double click was made on the pages, for a figure selected by it. */
  let doubleClicked = 0;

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
      // A double click on a drawing (not in its caption) opens it.
      if (view.drawing && onFigure() && Date.now() - doubleClicked < 1500) {
        doubleClicked = 0;
        void editDrawing(view.drawing);
      }
    });
  });

  /** Whether the figure is selected whole: a click on its picture, not in its caption. */
  const onFigure = (): boolean => document.shown?.selection.type === "Block";

  /** A double click on the pages: a drawing selected by it is opened. */
  function doubleClick(): void {
    if (view.drawing && onFigure()) void editDrawing(view.drawing);
    else doubleClicked = Date.now();
  }

  /** Opens the address of a link in the browser, where the backend can. */
  async function openAddress(address: string): Promise<void> {
    try {
      await backend.openAddress?.(address);
    } catch (error) {
      refuse(error);
    }
  }

  async function exportPdf(): Promise<void> {
    const path = await backend.chooseTarget(`${document.name}.pdf`);
    if (!path) return;
    try {
      await document.exportPdf(path);
      exported = { path, remarks: [] };
    } catch (error) {
      refuse(error);
    }
  }

  /** What was just exported: where, and what could not be written as the document
   * has it, until the person has seen it. */
  let exported = $state<{ path: string; remarks: string[] } | null>(null);

  /** Exports in a format made of several files: what is asked for is a folder. */
  async function exportFolder(format: ExportFormat, suffix: string): Promise<void> {
    await exportTo(format, `${document.name}-${suffix}`);
  }

  /** Asks where to write, under a proposed name, and exports there. */
  async function exportTo(format: ExportFormat, name: string): Promise<void> {
    const path = await backend.chooseTarget(name);
    if (!path) return;
    try {
      const remarks = await document.exportAs(format, path);
      exported = { path, remarks: remarks.map((remark) => remark.message) };
    } catch (error) {
      refuse(error);
    }
  }

  /** What was just merged from a Word file, until the person has seen it. */
  let merged = $state<{ from: string; conflicts: number; remarks: string[] } | null>(null);

  /** Asks where, keeps a copy of the document there (a file, or a folder), and opens the copy. */
  async function saveAs(asFolder = false): Promise<void> {
    const path = await (asFolder ? backend.chooseNewFolder() : backend.chooseNewDocument());
    if (!path) return;
    try {
      await document.saveAs(path);
      oncopied(path);
    } catch (error) {
      refuse(error);
    }
  }

  /** Asks for a folder and opens it as a document instead of this one. */
  async function openFolder(): Promise<void> {
    const path = await backend.chooseFolder();
    if (path) onopenat(path);
  }

  /** The file was changed by someone else: the person replaces their version, or saves a copy. */
  async function replaceTheirVersion(): Promise<void> {
    try {
      await document.saveOver();
    } catch (error) {
      refuse(error);
    }
  }

  /** Asks for the Word file a co-author sent back and merges what they changed. */
  async function mergeWord(): Promise<void> {
    const path = await backend.chooseWordFile();
    if (!path) return;
    try {
      const done = await document.mergeWord(path);
      merged = { from: done.from, conflicts: done.conflicts, remarks: done.remarks.map((remark) => remark.message) };
      // Their changes are there to accept or reject: the panel that lists them opens.
      view.review = true;
    } catch (error) {
      refuse(error);
    }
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

  // The remarks panel opens by itself when the document has an error.
  $effect(() => {
    if (document.diagnostics.some((remark) => remark.severity === "Error")) view.remarks = true;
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
      onopen={(address) => void openAddress(address)}
      onclose={() => {
        view.format = null;
        pages?.focus();
      }}
    />
  {/if}

  <input bind:this={worksField} type="file" accept=".bib,.json" hidden data-works-file onchange={() => void worksChosen()} />
  {#if document.told}
    <div class="question" role="status">
      {document.told}
      <button type="button" onclick={() => (document.told = null)}>{say("news.close")}</button>
    </div>
  {/if}
  {#if document.recovery}
    <div class="question" role="alert">
      {say("recovery.question")}
      <button type="button" data-answer="take" onclick={() => document.recover(true)}>{say("recovery.take")}</button>
      <button type="button" data-answer="drop" onclick={() => document.recover(false)}>{say("recovery.drop")}</button>
    </div>
  {/if}
  {#if merged}
    <div class="question" role="status">
      {say("merge.done", { name: merged.from })}
      {#if merged.conflicts > 0}{say("sharing.conflicts", { count: merged.conflicts })}{/if}
      <button type="button" onclick={() => (merged = null)}>{say("news.close")}</button>
      {#if merged.remarks.length > 0}
        <ul aria-label={say("merge.remarks")}>
          {#each merged.remarks as remark}<li>{remark}</li>{/each}
        </ul>
      {/if}
    </div>
  {/if}
  {#if exported}
    <div class="question" role="status">
      {say("export.done", { path: exported.path })}
      <button type="button" onclick={() => (exported = null)}>{say("news.close")}</button>
      {#if exported.remarks.length > 0}
        <ul aria-label={say("export.remarks")}>
          {#each exported.remarks as remark}<li>{remark}</li>{/each}
        </ul>
      {/if}
    </div>
  {/if}
  {#if document.fileChanged}
    <div class="question" role="alert" data-question="file-changed">
      {say("fileChanged.question")}
      <button type="button" data-answer="replace" onclick={() => void replaceTheirVersion()}>{say("fileChanged.replace")}</button>
      <button type="button" data-answer="copy" onclick={() => void saveAs()}>{say("fileChanged.copy")}</button>
      <button type="button" data-answer="reload" onclick={() => document.reload()}>{say("outside.reload")}</button>
      <button type="button" data-answer="keep" onclick={() => (document.fileChanged = false)}>{say("fileChanged.keep")}</button>
    </div>
  {/if}
  {#if document.outside === "Reloaded"}
    <div class="question">
      {say("outside.reloaded")}
      <button type="button" onclick={() => (document.outside = "Nothing")}>{say("news.close")}</button>
    </div>
  {/if}

  {#if drawing}
    <div class="middle"><Drawing {backend} {drawing} onclose={() => void closeDrawing()} /></div>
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
    <main data-pane="text" ondblclick={doubleClick}><Pages bind:this={pages} {document} zoom={view.zoom ?? view.fits} bind:fits={view.fits} readonly={document.sourceOnly || macros.busy} oncontext={(x, y) => (pageMenu = { x, y })} /></main>
    {#if document.sourceOnly}
      <!-- A Typst project has no panels but what Typst says about it. -->
      {#if view.remarks}
        <aside class="right"><div class="half" data-pane="remarks"><Remarks {document} /></div></aside>
      {/if}
    {:else if view.inspector || view.remarks || view.review || view.whole || view.versions || docked || macros.panel}
      <aside class="right">
        {#if view.inspector}
          <div class="half" data-pane="inspector">
            <Inspector bind:this={inspector} {document} onwent={() => pages?.focus()} ondrawing={(source) => void editDrawing(source)} onaddpicture={choosePanel} />
          </div>
        {/if}
        {#if view.whole}
          <div class="half" data-pane="whole"><DocumentPanel {document} /></div>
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
        {#if view.remarks}
          <div class="half" data-pane="remarks"><Remarks {document} onwent={() => pages?.focus()} /></div>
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
  {#if view.help}
    <Help
      {commands}
      menus={documentMenus}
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
  .question button {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    padding: 3px 10px;
    cursor: pointer;
  }
</style>
