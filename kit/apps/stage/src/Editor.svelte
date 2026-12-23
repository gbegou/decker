<!--
  The window of an open presentation: menus, toolbar, the strip of slides, the canvas
  with the notes under it, the panels on the right, the status bar.

  The parts come from the shared front end (kit/apps/ui); this file only says which
  ones decker Stage shows and where.
-->
<script lang="ts">
  import type { Backend } from "$ui/backend/backend";
  import { loadFonts } from "$ui/document/fonts.svelte";
  import { enterPane, leavesPane, movePane, nobodyHasKeyboard } from "$ui/commands/panes";
  import { onMac } from "$ui/commands/shortcut";
  import { Assistants } from "$ui/assistants/assistants.svelte";
  import AssistantBar from "$ui/parts/assistants/AssistantBar.svelte";
  import { DIAGNOSIS_ITEMS } from "$ui/diagnosis/commands";
  import { diagnosis } from "$ui/diagnosis/diagnosis.svelte";
  import { documentLines } from "$ui/diagnosis/page";
  import { Macros } from "$ui/macros/macros.svelte";
  import MacroLayer from "$ui/parts/macros/MacroLayer.svelte";
  import MacroPanel from "$ui/parts/macros/MacroPanel.svelte";
  import Menus, { type Menu } from "$ui/parts/Menus.svelte";
  import FindBar from "$ui/parts/FindBar.svelte";
  import FormatBar from "$ui/parts/FormatBar.svelte";
  import Help from "$ui/parts/Help.svelte";
  import Palette from "$ui/parts/Palette.svelte";
  import Remarks from "$ui/parts/Remarks.svelte";
  import Source from "$ui/parts/Source.svelte";
  import LanguageMenu from "$ui/parts/LanguageMenu.svelte";
  import { slideInSource } from "$ui/slides/inSource";
  import SlideReview from "$ui/parts/slides/SlideReview.svelte";
  import SlideStatus from "$ui/parts/slides/SlideStatus.svelte";
  import CanvasMenu from "$ui/parts/slides/CanvasMenu.svelte";
  import SlideTextMenu from "$ui/parts/slides/SlideTextMenu.svelte";
  import Versions from "$ui/parts/Versions.svelte";
  import SlidesCompare from "$ui/parts/slides/SlidesCompare.svelte";
  import Toolbar from "$ui/parts/Toolbar.svelte";
  import DesignSorter from "$ui/parts/slides/DesignSorter.svelte";
  import Notes from "$ui/parts/slides/Notes.svelte";
  import Present from "$ui/parts/slides/Present.svelte";
  import ReuseLayer from "$ui/parts/slides/Reuse.svelte";
  import SlideCanvas from "$ui/parts/slides/SlideCanvas.svelte";
  import SlideInspector from "$ui/parts/slides/SlideInspector.svelte";
  import Sorter from "$ui/parts/slides/Sorter.svelte";
  import { NEW_FORMULA, textWith } from "$ui/document/atoms";
  import { boxOf, slideLanguageChange, type SlideLanguageTarget } from "$ui/slides/languageChoice";
  import type { OpenPresentation } from "$ui/slides/open.svelte";
  import { canvasMenu } from "./canvasMenu";
  import { TABLE_MENU } from "./tableCommands";
  import type { Version } from "$ui/wire/Version";
  import { Reuse } from "$ui/slides/reuse.svelte";
  import { slidesFinder } from "$ui/slides/finder";
  import { SNAPPING } from "$ui/slides/snap";
  import { caretOf } from "$ui/slides/spelling";
  import { isIn, shownNumber } from "$ui/slides/visibility";
  import type { SlideSpan } from "$ui/wire/SlideSpan";
  import type { SlideSite } from "$ui/wire/SlideSite";
  import type { ExportFormat } from "$ui/wire/ExportFormat";
  import type { SlidesPdf } from "$ui/wire/SlidesPdf";
  import { say } from "$ui/words/words";
  import { onDestroy, tick } from "svelte";
  import { commandsOf, type Window } from "./commands";
  import { onPresented, presentWithTalk } from "./talk";

  interface Props {
    backend: Backend;
    presentation: OpenPresentation;
    /** Whether it was just made: its title is then selected, to be typed over. */
    fresh?: boolean;
    /** Asks which presentation and opens it instead of this one. */
    onopen: () => void;
    /** Asks where and makes a new presentation, opened instead of this one. */
    oncreate: () => void;
    /** Opens the presentation at a path instead of this one. */
    onopenat: (path: string) => void;
    /** Opens the copy this presentation was just saved as, instead of it. */
    oncopied: (path: string) => void;
    /** Asks for a PowerPoint file and opens it as a new presentation. */
    onimport: () => void;
    /** Opens the box where the person sets their name. */
    onsettings: () => void;
    /** Asks for a file of layouts and where, and makes a new presentation from it. */
    onlayouts: () => void;
  }
  let { backend, presentation, fresh = false, onopen, oncreate, onopenat, oncopied, onimport, onsettings, onlayouts }: Props = $props();

  /** The canvas, to give it the keyboard back after a click elsewhere. */
  let canvas: SlideCanvas | undefined = $state();
  /** The panel of properties, to give it the keyboard when a formula is put in a text. */
  let inspector: SlideInspector | undefined = $state();

  /** What the person set in this window. `$state` makes the toolbar follow it. */
  // svelte-ignore state_referenced_locally
  const macros = new Macros(backend, presentation.session);
  // svelte-ignore state_referenced_locally
  void loadFonts(backend, presentation.session);
  // svelte-ignore state_referenced_locally
  const assistants = new Assistants(backend, presentation.session);
  // svelte-ignore state_referenced_locally
  const reuse = new Reuse(backend, presentation);
  /** The version whose slides are compared with later ones, in a box, with all the versions. */
  let compared = $state.raw<{ version: Version; versions: Version[] } | null>(null);
  const view: Window = $state({
    macros,
    reuse,
    zoom: 1,
    sorter: true,
    notes: true,
    inspector: true,
    review: false,
    find: false,
    versions: false,
    remarks: false,
    source: false,
    palette: false,
    help: false,
    alignToSlide: false,
    snapping: SNAPPING,
    presenting: false,
    pathTool: null,
    format: null,
    openAddress: (address) => void openAddress(address),
    language: null,
    open: () => onopen(),
    openFolder: () => void openFolder(),
    saveAs: () => void saveAs(),
    saveAsFolder: () => void saveAs(true),
    create: () => oncreate(),
    importFile: () => onimport(),
    settings: () => onsettings(),
    movePane: (forward) => movePane(forward, () => canvas?.focus()),
    toggleProperties: () => {
      if (window.document.activeElement?.closest("[data-pane=inspector]")) return canvas?.focus();
      view.inspector = true;
      void tick().then(() => enterPane("inspector"));
    },
    exportSlidesPdf: () => void exportPdf("Handout", `${presentation.name}.pdf`),
    exportClicksPdf: () => void exportPdf("Talk", `${presentation.name}-talk.pdf`),
    exportEverythingPdf: () => void exportPdf("Everything", `${presentation.name}-everything.pdf`),
    exportNotesPdf: () => void exportPdf("Notes", `${presentation.name}-notes.pdf`),
    exportPowerPoint: () => void exportAs("PowerPoint", `${presentation.name}.pptx`),
    exportPng: () => void exportAs("Png", `${presentation.name}-png`),
    exportSvg: () => void exportAs("Svg", `${presentation.name}-svg`),
    exportTypst: () => void exportAs("TypstProject", `${presentation.name}-typst`),
    typeNext: () => canvas?.typeNext(),
    insertPicture: () => void insertPicture(),
    insertVideo: () => void insertVideo(),
    insertFormula,
    insertCitation: () => canvas?.name(),
    addWorks: () => worksField?.click(),
    createWithLayouts: () => onlayouts(),
    saveLayouts: () => void saveLayouts(),
    presentWithTalk: (fromHere) => void present(fromHere),
  });
  // The editor is made anew for another presentation (see App.svelte), so the
  // presentation of the first drawing is the presentation for good.
  // svelte-ignore state_referenced_locally
  const commands = commandsOf(presentation, view);

  /** The find of the search bar that is in the notes, which the notes field marks. */
  let foundInNotes = $state.raw<SlideSpan | null>(null);
  // svelte-ignore state_referenced_locally
  const finder = slidesFinder(presentation, (span) => {
    foundInNotes = span;
    if (span) view.notes = true;
  });

  /** The menu bar: every command is in one of these. */
  const menus: Menu[] = [
    {
      title: "menu.file",
      items: [
        "newPresentation", "newFromLayouts", "openPresentation", "openFolder", "importPowerPoint", "save", "saveAs", "saveAsFolder", "toggleVersions", "|",
        "exportSlidesPdf", "exportClicksPdf", "exportEverythingPdf", "exportNotesPdf", "|",
        "exportPowerPoint", "exportPng", "exportSvg", "exportTypst", "|", "presentTalk", "presentTalkHere", "present", "|", "settings",
      ],
    },
    {
      title: "menu.edit",
      items: [
        "undo", "redo", "repeatLast", "|", "cut", "copy", "paste", "duplicate", "deleteSelection", "|",
        "copyStyle", "pasteStyle", "|", "find", "selectAllElements", "selectSameKind", "|", "palette",
      ],
    },
    {
      title: "menu.insert",
      items: [
        "insertTextBox", "insertPicture", "insertVideo", "insertSlideTable", "insertFormulaBox", "insertCitation", "addWorks", "openBibliography", "openNotations", "|",
        "insertRectangle", "insertEllipse", "insertLine", "insertArrow", "|",
        "insertTriangle", "insertDiamond", "insertPentagon", "insertHexagon", "insertStar", "insertCallout", "insertBlockArrow", "|",
        "insertFreehand", "insertPath", "|",
        "insertTypstFigure", "insertPlot", "insertCodeListing", "|",
        "insertPlan", "insertReferences", "|",
        "insertSlideNumber", "insertDateField", "insertFooterField",
      ],
    },
    {
      title: "menu.format",
      items: [
        "bold", "italic", "underline", "strike", "code", "|",
        "superscript", "subscript", "smallCaps", "|",
        "highlight", "textColor", "|",
        "link", "openLink", "removeLink", "|",
        "clearStyle", "|",
        "languageSelection", "languageTextBox", "languagePresentation", "toggleSpelling", "nextMisspelt", "previousMisspelt",
      ],
    },
    {
      title: "menu.slide",
      items: [
        "newSlide", "newPlanSlide", "newSectionSlide", "newReferencesSlide", "slidesFrom", "duplicateSlide", "deleteSlide", "|",
        "visibilityEverywhere", "visibilityTalkOnly", "visibilityHandoutOnly", "visibilityDraft", "|",
        "editLayouts", "newLayout", "newTheme", "deleteDesign", "|", "applyLayouts", "saveLayouts",
      ],
    },
    { title: "menu.table", items: ["insertSlideTable", "|", ...TABLE_MENU], names: { insertSlideTable: "insertTable.inMenu" } },
    {
      title: "menu.arrange",
      items: [
        "bringToFront", "bringForward", "sendBackward", "sendToBack", "|", "groupElements", "ungroupElements", "|",
        "alignLeft", "alignCenter", "alignRight", "alignTop", "alignMiddle", "alignBottom", "|",
        "distributeHorizontally", "distributeVertically", "alignToSlide", "|",
        "rotateRight", "rotateLeft", "flipHorizontal", "flipVertical", "|", "editPoints", "|", "appearNext", "|", "lockElements", "hideElements",
      ],
    },
    {
      title: "menu.macros",
      items: ["newMacro", "openMacroFolder", "stopMacro", "toggleMacros", "macroInterpreter"],
      more: () => macros.entries(),
      onopen: () => void macros.refresh(),
    },
    {
      title: "menu.view",
      items: [
        "toggleSorter", "toggleNotes", "toggleInspector", "properties", "toggleSlideSource", "toggleReview", "toggleVersions", "toggleRemarks", "|",
        "toggleSnapping", "toggleGrid", "|",
        "nextClick", "previousClick", "|",
        "nextPane", "previousPane", "|",
        "zoomIn", "zoomOut", "zoomReset",
      ],
    },
    { title: "menu.help", items: ["help", "|", ...DIAGNOSIS_ITEMS] },
  ];

  // A presentation just shown takes the keyboard, as a document does.
  let ready = false;
  $effect(() => {
    if (ready || !canvas || !presentation.model || presentation.frames.length === 0) return;
    ready = true;
    if (fresh) canvas.typeTitle();
    else if (nobodyHasKeyboard()) canvas.focus();
  });

  // The diagnostics describe this presentation while it is open.
  $effect(() => diagnosis()?.describing(() => documentLines(presentation)));
  // Presented in this window, nothing of the diagnosis shows over the slides.
  $effect(() => {
    const shown = diagnosis();
    if (shown) shown.hidden = view.presenting;
  });

  /**
   * A message that only tells something done goes with the next key: nobody has to close it.
   * One with remarks to read stays, until Escape or its button.
   */
  function dismiss(event: KeyboardEvent): void {
    if (["Control", "Shift", "Alt", "Meta"].includes(event.key)) return;
    presentation.told = null;
    if (exported && (event.key === "Escape" || exported.remarks.length === 0)) exported = null;
  }

  /** Shortcuts work in the whole window, whichever part has the keyboard. */
  function keyDown(event: KeyboardEvent): void {
    // While presenting, the keys are the presentation's.
    if (view.presenting) return;
    const target = event.target as HTMLElement;
    // The hidden field of the canvas (`.field`), which takes the keys of a text typed on
    // the slide, is not a field of a panel: the shortcuts (bold, undo) work there.
    const inField = target.matches("input, textarea:not(.field), select, [contenteditable=true]");
    dismiss(event);
    if (commands.press(event, onMac(), inField)) event.preventDefault();
    else if (nobodyHasKeyboard()) canvas?.strayKey(event);
    else if (leavesPane(event)) canvas?.focus();
  }

  /** The menu of a word: where it opens, and which text and place the word is in. */
  let wordMenu = $state<{ x: number; y: number; site: SlideSite; offset: number; usual: boolean } | null>(null);
  /** Puts the tool of paths down; the keyboard goes back to the canvas. */
  function pathDone(): void {
    view.pathTool = null;
    canvas?.focus();
  }

  /** Where the menu of what is selected on the canvas opens; `null` when it is closed. */
  let canvasPlace = $state<{ x: number; y: number } | null>(null);
  /** Where the list of languages opens, when it was opened from the status bar. */
  let languagePlace = $state<{ x: number; y: number } | null>(null);

  /** Opens the menu of the word at the caret of the text being typed (right click, menu key). */
  function menuOfCaret(x: number, y: number): void {
    const caret = caretOf(presentation.selection);
    if (!caret) return;
    const site: SlideSite = { type: "Element", value: { element: caret.element, part: caret.part } };
    wordMenu = { x, y, site, offset: caret.offset, usual: true };
  }

  /** What choosing a language does for what the list was opened for. */
  function languagePicked(target: SlideLanguageTarget): (tag: string | null) => void {
    return (tag) => {
      const command = slideLanguageChange(target, tag, presentation.selection, presentation.model);
      if (command) presentation.run(command);
    };
  }

  /** What a click on the language in the status bar sets: the words, else the box, else the presentation. */
  function chooseFromStatus(x: number, y: number): void {
    languagePlace = { x, y };
    view.language = presentation.selection?.type === "Text" ? "selection" : boxOf(presentation.selection) !== null ? "box" : "presentation";
  }

  /**
   * Presents with decker Talk (talk.ts), from the first slide or the one shown. When Talk
   * cannot be started, says why and presents in this window's simple present mode instead.
   */
  async function present(fromHere: boolean): Promise<void> {
    const why = await presentWithTalk(presentation, fromHere ? presentation.slide : null);
    if (why === null) return;
    refuse(why);
    view.presenting = true;
  }
  // When a talk given by Talk ends, the slide it stopped at is shown here.
  // svelte-ignore state_referenced_locally
  onDestroy(onPresented(backend, presentation));

  /** Says why something the person asked could not be done. */
  function refuse(error: unknown): void {
    presentation.refused = String(error instanceof Error ? error.message : error);
  }

  /** Opens the address of a link in the browser, where the backend can. */
  async function openAddress(address: string): Promise<void> {
    try {
      await backend.openAddress?.(address);
    } catch (error) {
      refuse(error);
    }
  }

  /** Asks where, keeps a copy of the presentation there (a file, or a folder), and opens the copy. */
  async function saveAs(asFolder = false): Promise<void> {
    const path = await (asFolder ? backend.chooseNewFolder() : backend.chooseNewDocument());
    if (!path) return;
    try {
      await presentation.saveAs(path);
      oncopied(path);
    } catch (error) {
      refuse(error);
    }
  }

  /** Asks for a folder and opens it as a presentation instead of this one. */
  async function openFolder(): Promise<void> {
    const path = await backend.chooseFolder();
    if (path) onopenat(path);
  }

  /** The file was changed by someone else: the person replaces their version, or saves a copy. */
  async function replaceTheirVersion(): Promise<void> {
    try {
      await presentation.saveOver();
    } catch (error) {
      refuse(error);
    }
  }

  /** What was just exported: where, and what could not be written as it is. */
  let exported = $state<{ path: string; remarks: string[] } | null>(null);

  async function exportPdf(pages: SlidesPdf, name: string): Promise<void> {
    const path = await backend.chooseTarget(name);
    if (!path) return;
    try {
      await presentation.exportPdf(path, pages);
      exported = { path, remarks: [] };
    } catch (error) {
      refuse(error);
    }
  }

  async function saveLayouts(): Promise<void> {
    const path = await reuse.saveLayouts();
    if (path) exported = { path, remarks: [] };
  }

  /** Asks where to write, under a proposed name, and exports in another format there. */
  async function exportAs(format: ExportFormat, name: string): Promise<void> {
    const path = await backend.chooseTarget(name);
    if (!path) return;
    try {
      const remarks = await presentation.exportAs(format, path);
      exported = { path, remarks: remarks.map((remark) => remark.message) };
    } catch (error) {
      refuse(error);
    }
  }

  /** Asks for a picture, makes it part of the presentation, and puts it on the slide. */
  async function insertPicture(): Promise<void> {
    const path = await backend.choosePicture();
    if (!path) return;
    try {
      const source = await presentation.addPicture(path);
      presentation.run({ type: "InsertElement", value: { what: { type: "Picture", value: { source } }, rect: null } });
    } catch (error) {
      refuse(error);
    }
    canvas?.focus();
  }

  /** The file input that asks for a `.bib` file; the command clicks it. */
  let worksField: HTMLInputElement | undefined = $state();

  /** Adds the works of the file chosen to the presentation. */
  async function worksChosen(): Promise<void> {
    const file = worksField?.files?.[0];
    if (!worksField || !file) return;
    await presentation.importWorks(await file.text());
    // The same file can be chosen again.
    worksField.value = "";
    canvas?.focus();
  }

  /**
   * Puts a formula at the caret of the text being typed, or on the slide in a box of its own
   * when none is, and gives the keyboard to the field where it is written.
   */
  function insertFormula(): void {
    if (presentation.selection?.type === "Text") {
      presentation.input({ type: "Put", value: textWith(NEW_FORMULA) });
      // Left selected by a step back with Shift: its panel shows.
      presentation.input({ type: "Key", value: { key: "Left", extend: true, word: false } });
    } else {
      presentation.run({ type: "InsertElement", value: { what: { type: "Formula", value: { source: "E = m c^2" } }, rect: null } });
    }
    view.inspector = true;
    void tick().then(() => inspector?.focusSoon());
  }

  /** Asks for a video or an animated picture, makes it part of the presentation, and puts it on the slide. */
  async function insertVideo(): Promise<void> {
    const path = await (backend.chooseVideo?.() ?? backend.choosePicture());
    if (!path) return;
    try {
      const source = await presentation.addPicture(path);
      presentation.run({ type: "InsertElement", value: { what: { type: "Video", value: { source } }, rect: null } });
    } catch (error) {
      refuse(error);
    }
    canvas?.focus();
  }

  /** What the status bar counts: the slides, and which one is shown. */
  const counts = $derived.by(() => {
    const count = presentation.slides.length;
    // "Slide 3 of 4" counts the talk: when some slides are not in it, that is said.
    const talk = (presentation.model?.slides ?? []).filter((slide) => isIn(slide.attrs.visibility, "Talk")).length;
    const slides = say(talk === count ? "slideStatus.slides" : "slideStatus.slidesTalk", { count, talk });
    const all = [{ name: "slides", text: slides }];
    // The talk's number, and the handout's when it differs (see `shownNumber`).
    const shown = presentation.slide === null ? null : shownNumber(presentation.model?.slides ?? [], presentation.slide);
    if (shown) all.push({ name: "shown", text: say(shown.words, shown.values) });
    return all;
  });

  // The review panel opens by itself when a change comes that waits for a decision.
  let waiting = 0;
  $effect(() => {
    const now = presentation.model?.review.proposals.length ?? 0;
    if (now > waiting) view.review = true;
    waiting = now;
  });

  // The remarks panel opens by itself when the presentation has an error.
  $effect(() => {
    if (presentation.diagnostics.some((remark) => remark.severity === "Error")) view.remarks = true;
  });

  // The name of the presentation, with a dot when it is not saved, as the window's title.
  $effect(() => {
    window.document.title = `${presentation.modified ? "• " : ""}${presentation.name} — decker Stage`;
  });
</script>

<svelte:window onkeydown={keyDown} />

<div class="editor">
  <Menus {commands} {menus} onclose={() => canvas?.focus()} />
  <MacroLayer {macros} />
  <AssistantBar {assistants} />
  <ReuseLayer {reuse} onclose={() => canvas?.focus()} />
  {#if compared}
    <SlidesCompare
      calls={presentation.versions}
      {...compared}
      onclose={() => {
        compared = null;
        canvas?.focus();
      }}
    />
  {/if}
  <div class="bar">
    <Toolbar {commands} items={["undo", "redo", "|", "newSlide", "|"]} named={["newSlide"]} />
    <Toolbar {commands} items={["bold", "italic", "underline", "strike", "|"]} />
    <Toolbar
      {commands}
      items={["insertTextBox", "insertRectangle", "insertEllipse", "insertArrow", "insertPicture", "insertSlideTable", "insertFormulaBox", "insertTypstFigure", "openBibliography", "|"]}
    />
    <Toolbar {commands} items={["zoomOut", "zoomIn", "|", "presentTalk"]} named={["presentTalk"]} />
  </div>

  {#if view.find}
    <FindBar
      {finder}
      onclose={() => {
        view.find = false;
        foundInNotes = null;
        canvas?.focus();
      }}
    />
  {/if}
  {#if view.format}
    <FormatBar
      style={presentation.text?.style}
      mode={view.format}
      onchange={(value) => presentation.run({ type: "Restyle", value })}
      onopen={(address) => void openAddress(address)}
      onclose={() => {
        view.format = null;
        canvas?.focus();
      }}
    />
  {/if}

  <input bind:this={worksField} type="file" accept=".bib,.json" hidden data-works-file onchange={() => void worksChosen()} />
  {#if presentation.told}
    <div class="question" role="status">
      {presentation.told}
      <button type="button" onclick={() => (presentation.told = null)}>{say("news.close")}</button>
    </div>
  {/if}
  {#if presentation.recovery}
    <div class="question" role="alert">
      {say("recovery.question")}
      <button type="button" data-answer="take" onclick={() => presentation.recover(true)}>{say("recovery.take")}</button>
      <button type="button" data-answer="drop" onclick={() => presentation.recover(false)}>{say("recovery.drop")}</button>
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
  {#if presentation.fileChanged}
    <div class="question" role="alert" data-question="file-changed">
      {say("fileChanged.question")}
      <button type="button" data-answer="replace" onclick={() => void replaceTheirVersion()}>{say("fileChanged.replace")}</button>
      <button type="button" data-answer="copy" onclick={() => void saveAs()}>{say("fileChanged.copy")}</button>
      <button type="button" data-answer="reload" onclick={() => presentation.reload()}>{say("outside.reload")}</button>
      <button type="button" data-answer="keep" onclick={() => (presentation.fileChanged = false)}>{say("fileChanged.keep")}</button>
    </div>
  {/if}
  {#if presentation.outside === "Reloaded"}
    <div class="question">
      {say("outside.reloaded")}
      <button type="button" onclick={() => (presentation.outside = "Nothing")}>{say("news.close")}</button>
    </div>
  {/if}

  <div class="middle">
    {#if view.sorter}
      <aside class="left" data-pane="sorter">
        <!-- While layouts and themes are edited, the strip lists them instead of the slides. -->
        {#if presentation.design}
          <DesignSorter {presentation} {commands} items={["newLayout", "newTheme"]} />
        {:else}
          <Sorter
            {presentation}
            onadd={() => commands.get("newSlide").run()}
            {commands}
            menuItems={["duplicateSlide", "deleteSlide", "newSlide"]}
            visibilityItems={["visibilityEverywhere", "visibilityTalkOnly", "visibilityHandoutOnly", "visibilityDraft"]}
            onaddWith={(layout) => presentation.run({ type: "AddSlide", value: { layout } })}
          />
        {/if}
      </aside>
    {/if}
    {#if view.source}
      <section class="source" data-pane="source"><Source document={presentation} markdown={false} title="slideSource.title" start={(text) => slideInSource(text, presentation.rank)} /></section>
    {/if}
    <main>
      <div class="stage" data-pane="text"><SlideCanvas bind:this={canvas} {presentation} zoom={view.zoom} oncontext={menuOfCaret} onmenu={(x, y) => (canvasPlace = { x, y })} pathTool={view.pathTool} onpathdone={pathDone} snapping={view.snapping} /></div>
      {#if view.notes}
        <div class="notes" data-pane="notes"><Notes
            {presentation}
            found={foundInNotes}
            oncontext={(x, y, site, offset) => (wordMenu = { x, y, site, offset, usual: false })}
          /></div>
      {/if}
    </main>
    {#if view.inspector || view.review || view.versions || view.remarks || macros.panel}
      <aside class="right">
        {#if view.inspector}
          <div class="half" data-pane="inspector"><SlideInspector bind:this={inspector} {presentation} onwent={() => canvas?.focus()} /></div>
        {/if}
        {#if view.review}
          <div class="half" data-pane="review"><SlideReview {presentation} {backend} /></div>
        {/if}
        {#if view.versions}
          <div class="half" data-pane="versions"><Versions of={presentation} oncompare={(version, versions) => (compared = { version, versions })} onsign={onsettings} /></div>
        {/if}
        {#if macros.panel}
          <div class="half" data-pane="macros"><MacroPanel {macros} /></div>
        {/if}
        {#if view.remarks}
          <div class="half" data-pane="remarks"><Remarks document={presentation} onwent={() => canvas?.focus()} /></div>
        {/if}
      </aside>
    {/if}
  </div>

  <SlideStatus {presentation} {counts} zoom={view.zoom} onchoose={chooseFromStatus} />

  {#if wordMenu}
    <SlideTextMenu
      {presentation}
      {commands}
      site={wordMenu.site}
      offset={wordMenu.offset}
      usual={wordMenu.usual}
      cellItems={TABLE_MENU}
      x={wordMenu.x}
      y={wordMenu.y}
      onclose={() => {
        wordMenu = null;
        canvas?.focus();
      }}
    />
  {/if}
  {#if canvasPlace}
    <CanvasMenu
      {commands}
      items={canvasMenu(presentation)}
      x={canvasPlace.x}
      y={canvasPlace.y}
      onclose={() => {
        canvasPlace = null;
        canvas?.focus();
      }}
    />
  {/if}
  {#if view.language}
    <LanguageMenu
      languages={() => presentation.spell.languages()}
      onpick={languagePicked(view.language)}
      inherit={view.language !== "presentation"}
      x={languagePlace?.x ?? window.innerWidth / 2 - 100}
      y={languagePlace?.y ?? 120}
      onclose={() => {
        view.language = null;
        languagePlace = null;
        canvas?.focus();
      }}
    />
  {/if}

  {#if view.palette}
    <Palette
      {commands}
      onclose={() => {
        view.palette = false;
        canvas?.focus();
      }}
    />
  {/if}
  {#if view.help}
    <Help
      {commands}
      {menus}
      onclose={() => {
        view.help = false;
        canvas?.focus();
      }}
    />
  {/if}
  {#if view.presenting}
    <Present
      {presentation}
      onleave={() => {
        view.presenting = false;
        canvas?.focus();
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
    flex-wrap: wrap;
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
    display: flex;
    flex-direction: column;
  }
  .stage {
    flex: 1;
    min-height: 0;
  }
  .notes {
    height: 110px;
    flex: none;
    border-top: 1px solid var(--line);
  }
  .source {
    flex: 1;
    min-width: 0;
    border-right: 1px solid var(--line);
  }
  aside.left {
    width: 200px;
    flex: none;
    border-right: 1px solid var(--line);
  }
  aside.right {
    width: 296px;
    flex: none;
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
