<!--
  The window of an open presentation: menus, toolbar, the strip of slides, the canvas
  with the notes under it, the panels on the right, the status bar.

  The parts come from the shared front end (kit/apps/ui); this file only says which
  ones decker Stage shows and where.
-->
<script lang="ts">
  import type { Backend } from "$ui/backend/backend";
  import { followFonts } from "$ui/document/fonts.svelte";
  import { enterPane, leavesPane, movePane, nobodyHasKeyboard, typedNowhere, WayBack } from "$ui/commands/panes";
  import { onMac } from "$ui/commands/shortcut";
  import { Assistants } from "$ui/assistants/assistants.svelte";
  import AssistantBar from "$ui/parts/assistants/AssistantBar.svelte";
  import { diagnosis } from "$ui/diagnosis/diagnosis.svelte";
  import { documentLines } from "$ui/diagnosis/page";
  import { Macros } from "$ui/macros/macros.svelte";
  import MacroLayer from "$ui/parts/macros/MacroLayer.svelte";
  import MacroPanel from "$ui/parts/macros/MacroPanel.svelte";
  import Menus from "$ui/parts/Menus.svelte";
  import FindBar from "$ui/parts/FindBar.svelte";
  import FormatBar from "$ui/parts/FormatBar.svelte";
  import Help from "$ui/parts/Help.svelte";
  import PdfDialog from "$ui/parts/PdfDialog.svelte";
  import Palette from "$ui/parts/Palette.svelte";
  import Problems from "$ui/parts/Problems.svelte";
  import SourcePanel from "$ui/parts/SourcePanel.svelte";
  import LanguageMenu from "$ui/parts/LanguageMenu.svelte";
  import { thingOfSlides } from "$ui/document/sourcePlaces";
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
  import { provideColors } from "$ui/slides/colors";
  import { boxOf, languageSet, slideLanguageChange, type SlideLanguageTarget } from "$ui/slides/languageChoice";
  import { slidesPdf } from "$ui/document/pdfSubject";
  import type { OpenPresentation } from "$ui/slides/open.svelte";
  import { FileWork } from "$ui/session/fileWork.svelte";
  import FileNews from "$ui/parts/FileNews.svelte";
  import SidePanel from "$ui/parts/SidePanel.svelte";
  import { DETACHABLE } from "$ui/panels/panels";
  import { Panels } from "$ui/panels/panels.svelte";
  import { componentOf } from "$ui/panels/registry";
  import type { PanelWindows } from "$ui/panels/windows";
  import { menusOf } from "./menus";
  import { canvasMenu } from "./canvasMenu";
  import { TABLE_MENU } from "./tableCommands";
  import type { CommentId } from "$ui/wire/CommentId";
  import type { Version } from "$ui/wire/Version";
  import { selectionOn } from "$ui/slides/review";
  import { Reuse } from "$ui/slides/reuse.svelte";
  import { slidesFinder } from "$ui/slides/finder";
  import { SNAPPING } from "$ui/slides/snap";
  import { caretOf } from "$ui/slides/spelling";
  import { type EditionCopy, EVERYTHING, HANDOUT, TALK } from "$ui/document/editions.svelte";
  import EditionBox from "$ui/parts/EditionBox.svelte";
  import ReplaceBox from "$ui/parts/ReplaceBox.svelte";
  import EditionMenu from "$ui/parts/EditionMenu.svelte";
  import { editionsOf, shownNumber, slidePlaces, slidesIn } from "$ui/slides/editions";
  import type { SlideSpan } from "$ui/wire/SlideSpan";
  import type { SlideSite } from "$ui/wire/SlideSite";
  import type { PdfChoices } from "$ui/wire/PdfChoices";
  import type { SlidesPages } from "$ui/wire/SlidesPages";
  import { say } from "$ui/words/words";
  import { onDestroy, tick } from "svelte";
  import { keepChoice, startsOpen } from "./properties";
  import { commandsOf, type Window } from "./commands";
  import { onPresented, presentWithTalk } from "./talk";

  interface Props {
    backend: Backend;
    presentation: OpenPresentation;
    /** Opens, finds and closes the window of the panel of the notations. */
    windows: PanelWindows;
    /** Whether it was just made: its title is then selected, to be typed over. */
    fresh?: boolean;
    /** Asks which presentation and opens it instead of this one. */
    onopen: () => void;
    /** Asks where and makes a new presentation, opened instead of this one. */
    oncreate: () => void;
    /** Opens the presentation at a path instead of this one. */
    onopenat: (path: string) => void;
    /** Closes the file and shows the start screen. */
    onclose: () => void;
    /** Notes that this file goes on at another path: it was saved there. */
    onmoved: (path: string) => void;
    /** Asks for a PowerPoint file and opens it as a new presentation. */
    onimport: () => void;
    /** Opens the box where the person sets their name. */
    onsettings: () => void;
    /** Asks for a file of layouts and where, and makes a new presentation from it. */
    onlayouts: () => void;
  }
  let { backend, presentation, windows, fresh = false, onopen, oncreate, onopenat, onclose, onmoved, onimport, onsettings, onlayouts }: Props = $props();

  // The color fields of the window offer the colors of the theme first.
  provideColors(() => presentation.colors);

  /** The canvas, to give it the keyboard back after a click elsewhere. */
  let canvas: SlideCanvas | undefined = $state();
  /** The panel of properties, to give it the keyboard when a formula is put in a text. */
  let inspector: SlideInspector | undefined = $state();

  /** What this window does with other files: a copy, exports. */
  // svelte-ignore state_referenced_locally
  const work = new FileWork(backend, presentation, { open: (path) => onopenat(path), moved: (path) => onmoved(path) });
  /** What the person set in this window. `$state` makes the toolbar follow it. */
  // svelte-ignore state_referenced_locally
  const macros = new Macros(backend, presentation.session);
  $effect(() => followFonts(backend, presentation.session));
  // svelte-ignore state_referenced_locally
  const assistants = new Assistants(backend, presentation.session);
  // svelte-ignore state_referenced_locally
  const reuse = new Reuse(backend, presentation);
  /** The version whose slides are compared with later ones, in a box, with all the versions. */
  let compared = $state.raw<{ version: Version; versions: Version[] } | null>(null);
  /** Where the panel of the notations is: beside the slide or in a window of its own, whose requests come through the session. */
  // svelte-ignore state_referenced_locally
  const panels = new Panels(presentation, windows, localStorage);
  // svelte-ignore state_referenced_locally
  const hearWindows = presentation.onWindowRequest((request) => {
    // The panel put a notation on the slide or went to one: this window comes forward.
    if (request.type !== "Reveal") return;
    canvas?.focus();
    windows.raiseSelf();
  });
  onDestroy(() => {
    hearWindows();
    panels.dispose();
  });
  /** The panels that can have a window of their own and show beside the slide. */
  const docked = $derived(DETACHABLE.filter((panel) => panels.isDocked(panel.id)));
  const view: Window = $state({
    macros,
    reuse,
    panels,
    zoom: 1,
    sorter: true,
    notes: true,
    inspector: startsOpen(localStorage, window.innerWidth),
    showInspector: (isOpen) => {
      view.inspector = isOpen;
      keepChoice(localStorage, window.innerWidth, isOpen);
    },
    review: false,
    find: false,
    versions: false,
    problems: false,
    source: false,
    sought: 0,
    palette: false,
    help: false,
    alignToSlide: false,
    snapping: SNAPPING,
    presenting: false,
    editions: false,
    onlyIn: () => {
      view.inspector = true;
      presentation.order.until(tick().then(() => inspector?.focusOnly()));
    },
    present: () => presentation.order.until(presentHere()),
    pathTool: null,
    format: null,
    openAddress: (address) => void work.openAddress(address),
    language: null,
    open: () => onopen(),
    openFolder: () => void work.openFolder(),
    close: () => onclose(),
    // svelte-ignore state_referenced_locally
    quit: backend.quit ? () => backend.quit && presentation.order.until(backend.quit()) : null,
    saveAs: () => void work.saveAs(),
    saveAsFolder: () => void work.saveAs(true),
    create: () => oncreate(),
    importFile: () => onimport(),
    settings: () => onsettings(),
    movePane: (forward) => movePane(forward, () => canvas?.focus()),
    propertiesKey: new WayBack("inspector", () => canvas?.focus()),
    toggleProperties: () => {
      if (view.propertiesKey.isSettled()) return;
      view.inspector = true;
      void tick().then(() => enterPane("inspector"));
    },
    pdf: false,
    exportPdf: () => (view.pdf = true),
    exportPowerPoint: () => void work.exportAs("PowerPoint", `${presentation.name}.pptx`),
    exportPng: () => void work.exportAs("Png", `${presentation.name}-png`),
    exportSvg: () => void work.exportAs("Svg", `${presentation.name}-svg`),
    exportTypst: () => void work.exportAs("TypstProject", `${presentation.name}-typst`),
    typeNext: () => canvas?.typeNext(),
    insertPicture: () => void insertPicture(),
    insertVideo: () => void insertVideo(),
    insertFormula,
    insertCitation: () => canvas?.name(),
    addBibEntries: () => bibFileField?.click(),
    createWithLayouts: () => onlayouts(),
    saveLayouts: () => void saveLayouts(),
    presentWithTalk: (fromHere) => presentation.order.until(present(fromHere)),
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

  /** The menu bar. */
  const menus = menusOf(macros);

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

  /** Goes back from the layouts to the slides. The button goes with its panel: the slide takes the keyboard. */
  function leaveDesign(): void {
    commands.choose("editLayouts");
    void tick().then(() => canvas?.focus());
  }

  /** Shortcuts work in the whole window, whichever part has the keyboard. */
  function keyDown(event: KeyboardEvent): void {
    // While presenting, the keys are the presentation's.
    if (view.presenting) return;
    const target = event.target as HTMLElement;
    // The hidden field of the canvas (`.field`), which takes the keys of a text typed on
    // the slide, is not a field of a panel: the shortcuts (bold, undo) work there.
    const inField = target.matches("input, textarea:not(.field), select, [contenteditable=true]");
    work.dismiss(event);
    if (commands.press(event, onMac(), inField) || macros.press(event, inField)) event.preventDefault();
    else if (typedNowhere(event)) canvas?.strayKey(event);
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

  /** Presents in this window, simply: the edition seen in the editor, or the talk. */
  async function presentHere(): Promise<void> {
    await work.attempt(async () => {
      await presentation.presentEdition(presentation.seen);
      view.presenting = true;
    });
  }

  /**
   * Presents with decker Talk (talk.ts), from the first slide or the one shown. When Talk
   * cannot be started, says why and presents in this window's simple present mode instead.
   */
  async function present(fromHere: boolean): Promise<boolean> {
    await work.attempt(() => presentation.presentEdition(presentation.seen));
    const why = await presentWithTalk(presentation, fromHere ? presentation.slide : null);
    // The keys pressed next are for Talk, which hears them once it shows: none goes in the slide.
    if (why === null) return false;
    work.refuse(why);
    return (view.presenting = true);
  }
  // When a talk given by Talk ends, the slide it stopped at is shown here.
  // svelte-ignore state_referenced_locally
  onDestroy(onPresented(backend, presentation));

  /** The end of the name proposed for a PDF: what tells it from the handout with a page a slide. */
  function endOfName(edition: string | null, pages: SlidesPages): string {
    const isPlain = pages === "Slides" || pages === "Clicks";
    const end = [edition === HANDOUT ? "" : (edition ?? ""), isPlain ? "" : pages === "Notes" ? "notes" : "paper"];
    return end.filter(Boolean).map((one) => `-${one}`).join("");
  }

  /** Asks where, keeps the choices in the presentation, and writes the PDF. */
  function exportPdf(choices: PdfChoices, pages: SlidesPages, keep: () => Promise<void>): void {
    closePdf();
    void work.exportWith(`${presentation.name}${endOfName(choices.edition, pages)}.pdf`, async (path) => {
      await keep();
      return (await presentation.exportPdf(path, pages, choices)).map((one) => one.message);
    });
  }

  /** The same for several editions, a file each: asks for one name. */
  function exportEach(copies: EditionCopy[], choices: PdfChoices, pages: SlidesPages, keep: () => Promise<void>): void {
    closePdf();
    const write = (path: string, edition: string) => presentation.exportPdf(path, pages, { ...choices, edition, values: null });
    void work.exportEach(`${presentation.name}${endOfName(HANDOUT, pages)}.pdf`, copies, write, keep);
  }

  /** Closes the box of the PDF export; the slide has the keyboard again. */
  function closePdf(): void {
    view.pdf = false;
    canvas?.focus();
  }

  /** Asks where and writes the layouts and themes as a file of their own. */
  async function saveLayouts(): Promise<void> {
    const path = await reuse.saveLayouts();
    if (path) work.exported = { path, problems: [] };
  }

  /** Asks for a picture, makes it part of the presentation, and puts it on the slide. */
  async function insertPicture(): Promise<void> {
    await insertFile(await backend.choosePicture(), "Picture");
  }

  /** Asks for a video or an animated picture, makes it part of the presentation, and puts it on the slide. */
  async function insertVideo(): Promise<void> {
    await insertFile(await (backend.chooseVideo?.() ?? backend.choosePicture()), "Video");
  }

  /** Puts the file chosen, if one was, on the slide. */
  async function insertFile(path: string | null, type: "Picture" | "Video"): Promise<void> {
    if (!path) return;
    await work.attempt(async () => {
      const source = await presentation.addPicture(path);
      presentation.run({ type: "InsertElement", value: { what: { type, value: { source } }, rect: null } });
    });
    canvas?.focus();
  }

  /** The file input that asks for a `.bib` file; the command clicks it. */
  let bibFileField: HTMLInputElement | undefined = $state();

  /** Adds the entries of the file chosen to the presentation. */
  async function bibFileChosen(): Promise<void> {
    const file = bibFileField?.files?.[0];
    if (!bibFileField || !file) return;
    await presentation.importBibEntries(await file.text());
    // The same file can be chosen again.
    bibFileField.value = "";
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
    presentation.order.until(tick().then(() => inspector?.focusSoon()));
  }

  /** What the status bar counts: the slides, and which one is shown. */
  const counts = $derived.by(() => {
    const count = presentation.slides.length;
    // "Slide 3 of 4" counts the talk: when some slides are not in it, that is said.
    const model = presentation.model;
    const talk = model ? slidesIn(model, TALK).length : count;
    const slides = say(talk === count ? "slideStatus.slides" : "slideStatus.slidesTalk", { count, talk });
    const all = [{ name: "slides", text: slides }];
    // The talk's number, and the handout's when it differs (see `shownNumber`).
    const shown = model && presentation.slide !== null ? shownNumber(model, presentation.slide) : null;
    if (shown) all.push({ name: "shown", text: say(shown.words, shown.values) });
    // A talk just imported takes seconds before its first page: a white slide alone would look like a failure.
    if (presentation.slide !== null && !presentation.page) all.push({ name: "laying", text: say("status.laying") });
    return all;
  });

  /** The comment opened from its mark on the slide, in the panel of comments. */
  let openedComment = $state.raw<{ id: CommentId } | null>(null);

  /** Shows a comment in the panel, and selects what it is about. */
  function openComment(id: CommentId): void {
    const model = presentation.model;
    const on = model?.review.comments.find((one) => one.comment.id === id)?.on;
    const place = model && on ? selectionOn(model, on) : null;
    if (place) presentation.select(place);
    openedComment = { id };
    view.review = true;
  }

  // The review panel opens by itself when a change comes that waits for a decision.
  let waiting = 0;
  $effect(() => {
    const now = presentation.model?.review.proposals.length ?? 0;
    if (now > waiting) view.review = true;
    waiting = now;
  });

  /** Whether the problems panel was open once: closed since, it stays so until it is asked for. */
  let problemsSeen = false;
  // It opens by itself the first time the presentation has an error. The status bar then says how many there are.
  $effect(() => {
    if (view.problems) problemsSeen = true;
    else if (!problemsSeen && presentation.diagnostics.some((problem) => problem.severity === "Error")) view.problems = true;
  });

  // The name of the presentation, with a dot when it is not saved, as the window's title.
  $effect(() => {
    window.document.title = `${presentation.modified ? "• " : ""}${presentation.name} — decker Stage`;
  });

  /** Closes a panel with its button: the keyboard goes back to the text. */
  function shut(panel: () => void): void {
    panel();
    canvas?.focus();
  }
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
      onopen={(address) => void work.openAddress(address)}
      onclose={() => {
        view.format = null;
        canvas?.focus();
      }}
    />
  {/if}

  <input bind:this={bibFileField} type="file" accept=".bib,.json" hidden data-bib-file onchange={() => void bibFileChosen()} />
  <FileNews file={presentation} {work} />

  <div class="middle">
    {#if view.sorter}
      <aside class="left" data-pane="sorter">
        <!-- While layouts and themes are edited, the strip lists them instead of the slides. -->
        {#if presentation.design}
          <DesignSorter {presentation} {commands} items={["newLayout", "newTheme"]} onleave={leaveDesign} />
        {:else}
          <Sorter
            {presentation}
            onadd={() => commands.choose("newSlide")}
            {commands}
            menuItems={["duplicateSlide", "deleteSlide", "newSlide", "onlyInTalk", "onlyInHandout", "slideDraft"]}
            onaddWith={(layout) => presentation.run({ type: "AddSlide", value: { layout } })}
          />
        {/if}
      </aside>
    {/if}
    {#if view.source}
      <section class="source" data-pane="source"><SourcePanel document={presentation} markdown={false} latex={false} title="slideSource.title" followed={thingOfSlides(presentation.selection, presentation.slide)} sought={view.sought} ongo={(thing) => presentation.go(thing.slide, thing.element)} /></section>
    {/if}
    <main>
      <div class="stage" data-pane="text"><SlideCanvas bind:this={canvas} {presentation} zoom={view.zoom} oncontext={menuOfCaret} onmenu={(x, y) => (canvasPlace = { x, y })} onleave={() => presentation.design !== null && commands.choose("editLayouts")} pathTool={view.pathTool} onpathdone={pathDone} snapping={view.snapping} oncomment={openComment} /></div>
      {#if view.notes}
        <div class="notes" data-pane="notes"><Notes
            {presentation}
            found={foundInNotes}
            oncontext={(x, y, site, offset) => (wordMenu = { x, y, site, offset, usual: false })}
          /></div>
      {/if}
    </main>
    {#if view.inspector || view.review || view.versions || view.problems || macros.panel || docked.length > 0}
      <aside class="right side-panels">
        {#if view.inspector}
          <SidePanel name="inspector" onclose={() => shut(() => view.showInspector(false))}>{#key presentation.readings}<SlideInspector bind:this={inspector} {presentation} onwent={() => canvas?.focus()} />{/key}</SidePanel>
        {/if}
        {#if view.review}
          <SidePanel name="review" onclose={() => shut(() => (view.review = false))}><SlideReview {presentation} {backend} opened={openedComment} /></SidePanel>
        {/if}
        {#if view.versions}
          <SidePanel name="versions" onclose={() => shut(() => (view.versions = false))}><Versions of={presentation} oncompare={(version, versions) => (compared = { version, versions })} onsign={onsettings} /></SidePanel>
        {/if}
        {#each docked as panel (panel.id)}
          {@const Panel = componentOf(panel.id, presentation)}
          {#if Panel}
            <SidePanel name={panel.id} onclose={() => shut(() => panels.show(panel.id))}>
              <Panel document={presentation} newRequest={panels.creating[panel.id] ?? 0} onwent={() => canvas?.focus()} onplace={() => panels.detach(panel.id)} />
            </SidePanel>
          {/if}
        {/each}
        {#if macros.panel}
          <SidePanel name="macros" onclose={() => shut(() => (macros.panel = false))}><MacroPanel {macros} /></SidePanel>
        {/if}
        {#if view.problems}
          <SidePanel name="problems" onclose={() => shut(() => (view.problems = false))}><Problems document={presentation} onwent={() => canvas?.focus()} /></SidePanel>
        {/if}
      </aside>
    {/if}
  </div>

  <SlideStatus {presentation} {macros} {counts} onproblems={view.problems ? null : () => (view.problems = true)} zoom={view.zoom} onchoose={chooseFromStatus} />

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
      chosen={languageSet(view.language, presentation.selection, presentation.text?.style.language, presentation.model)}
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
      places={[...slidePlaces(presentation.model, presentation.seen, (slide) => presentation.select({ type: "Slides", value: [slide] })), ...macros.places()]}
      onclose={() => {
        view.palette = false;
        canvas?.focus();
      }}
    />
  {/if}
  <EditionBox {work} slides />
  <ReplaceBox {work} />
  {#if view.editions}
    <EditionMenu
      slides
      find={() => Promise.resolve(editionsOf(presentation.model))}
      chosen={presentation.seen ?? EVERYTHING}
      onchoose={(id) => (presentation.edition = id)}
      x={window.innerWidth / 2 - 100}
      y={120}
      onclose={() => {
        view.editions = false;
        canvas?.focus();
      }}
    />
  {/if}
  {#if view.pdf}
    <PdfDialog subject={slidesPdf(presentation)} onexport={exportPdf} oneach={exportEach} onclose={closePdf} />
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
        void presentation.presentEdition(null);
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
  }
</style>
