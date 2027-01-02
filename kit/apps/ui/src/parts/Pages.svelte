<!--
  The pages of a document, with the caret and the selection drawn over them, and the
  keyboard and the mouse passed on to the session.

  Nothing is edited here: a key or a click is sent to the session (the Rust side),
  which answers with new pages and the new place of the caret. This component draws
  what it is told.

  Sizes: the session speaks in typographic points from the top left corner of a page.
  On screen a point takes `scale` pixels (the zoom, times 96/72).
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { pressOf } from "../commands/keyboard";
  import { onMac } from "../commands/shortcut";
  import { nobodyHasKeyboard, typedNowhere } from "../commands/panes";
  import { Naming } from "../document/naming.svelte";
  import type { Line } from "../document/place";
  import { inputOf } from "../document/keys";
  import type { OpenDocument } from "../document/open.svelte";
  import { PIXELS_PER_POINT, zoomThatFits } from "../document/pages";
  import { drawn } from "../document/sheet";
  import { caretOf, underlines, visiblePages } from "../document/spelling";
  import { isPicture } from "../slides/pictures";
  import { pictureScale } from "../slides/width";
  import type { LabelMark } from "../wire/LabelMark";
  import type { TitlePart } from "../wire/TitlePart";
  import { say } from "../words/words";
  import PageLabels from "./PageLabels.svelte";
  import PageTable from "./PageTable.svelte";
  import Offers from "./Offers.svelte";

  interface Props {
    /** The document to show. */
    document: OpenDocument;
    /** 1 shows the pages at the size they print. */
    zoom: number;
    /** Told by this component: the zoom at which the whole width of a page shows, 1 at most. */
    fits?: number;
    /** Told by this component: the page read, the one in the middle of the window (from 0). */
    reading?: number;
    /** Whether the pages are only looked at: clicks and keys change nothing. */
    readonly?: boolean;
    /**
     * Called when the person asks for the menu of a place: with the right button, or the
     * menu key at the caret. Gets where to open it, in pixels from the top left of the window.
     */
    oncontext?: (x: number, y: number) => void;
    /** Called when the person clicks the title block, which is written in a panel and not on the page. */
    ontitle?: (part: TitlePart) => void;
    /** Called with a label of the margin that was clicked; without it, none are written. */
    onlabel?: (mark: LabelMark) => void;
  }
  let { document, zoom, fits = $bindable(1), reading = $bindable(0), readonly = false, oncontext, ontitle, onlabel }: Props = $props();

  const mac = onMac();

  /** Between two pages, the one above is read: half of what is left between them, in pixels. */
  const PAGE_GAP = 8;

  const scale = $derived(zoom * PIXELS_PER_POINT);
  const caret = $derived(document.shown?.caret ?? null);
  const boxes = $derived(document.shown?.boxes ?? []);
  /** The box around the block selected as a whole, if one is: its first, when it goes over several pages. */
  const selectedBox = $derived(document.shown?.selection.type === "Block" ? (boxes[0] ?? null) : null);

  /** The width of the area, with its scroll bar: without it, a bar that comes and goes would change the zoom. */
  let areaWidth = $state(0);
  const widest = $derived(document.pages.reduce((most, page) => Math.max(most, page?.width ?? 0), 0));
  $effect(() => {
    fits = zoomThatFits(areaWidth, widest);
  });

  /** The scrolling area, and the hidden field that receives what is typed. */
  let area: HTMLDivElement | undefined = $state();
  let field: HTMLTextAreaElement | undefined = $state();
  /** Whether the field has the keyboard: the caret blinks only then. */
  let focused = $state(false);
  /** Whether a mouse button is held since a press on a page: moves extend the selection. */
  let dragging = false;
  /** Whether an input method is composing a character (an accent, Chinese…). */
  let composing = false;

  /** What is being named after an `@`: an entry, a figure, an acronym. */
  const naming = new Naming(
    (typed) => document.complete(typed),
    (back, offer) => document.input({ type: "Complete", value: { back, offer } }),
    (back) => {
      for (let gone = 0; gone < back; gone++) document.input({ type: "Key", value: { key: "Backspace", extend: false, word: false } });
    },
  );

  /** The line of the caret in the window, for the list of offers; moves as the pages scroll. */
  let caretLine: Line | null = $state(null);
  $effect(() => {
    void naming.offers;
    void naming.nothing;
    placeList();
  });

  /** Finds where the caret is in the window, while something is being named. */
  function placeList(): void {
    const sheet = naming.pending && caret && area?.querySelector<HTMLElement>(`[data-page="${caret.page}"]`);
    if (!sheet || !caret) {
      caretLine = null;
      return;
    }
    const box = sheet.getBoundingClientRect();
    caretLine = { left: box.left + caret.x * scale, top: box.top + caret.top * scale, bottom: box.top + caret.bottom * scale };
  }

  /** Starts naming something, as if `@` had been typed: what the Insert menu does. */
  export function name(): void {
    focus();
    document.input({ type: "Type", value: "@" });
    naming.begin();
  }

  /** The pages on screen, first and last; `null` until measured. Only these get red lines. */
  let visible: [number, number] | null = $state(null);
  /** For how many pixels a point the pictures of the pages are to be made: it changes now and then with the zoom. */
  const sized = $derived(pictureScale(scale));
  /** The same as last asked; 0 before the first time. */
  let asked = 0;
  /** Whether a measure of the visible pages is already waiting for the next frame. */
  let measuring = false;

  /** Finds which pages show, at most once a frame while scrolling. */
  function measure(): void {
    if (measuring) return;
    measuring = true;
    requestAnimationFrame(() => {
      measuring = false;
      if (!area) return;
      const sheets = [...area.querySelectorAll<HTMLElement>(".sheet[data-page]")].map((sheet) => ({
        top: sheet.offsetTop,
        height: sheet.offsetHeight,
      }));
      // A page and a half more than the window shows, so that scrolling meets lines already drawn.
      const next = visiblePages(sheets, area.scrollTop, area.clientHeight, area.clientHeight / 2);
      reading = visiblePages(sheets, area.scrollTop + area.clientHeight / 2, 0, PAGE_GAP)?.[0] ?? 0;
      const same = next?.[0] === visible?.[0] && next?.[1] === visible?.[1];
      if (same && sized === asked) return;
      if (!same) visible = next;
      asked = sized;
      if (next) document.look(next[0] - 1, next[1] + 1, sized);
    });
  }

  /** Whether a page is on the screen, or next to one that is: only those are drawn. */
  const near = (index: number): boolean => visible === null || (index >= visible[0] - 1 && index <= visible[1] + 1);

  // The visible pages are measured again when the pages or the zoom change, or the window is on a sharper screen.
  $effect(() => {
    void document.pages.length;
    void scale;
    void sized;
    measure();
  });

  // The red lines are asked for a moment after the last change, and only for the pages on
  // screen: nothing is asked for each key, and nothing at all when no word is misspelled.
  $effect(() => {
    void document.revision;
    // The session may report words without the document changing (a word ignored).
    void document.spell.words;
    const range = visible;
    const wanted = document.spell.on && document.spell.words.size > 0;
    if (!range || !wanted) return;
    const timer = setTimeout(() => void document.spell.refresh(range[0], range[1]), 120);
    return () => clearTimeout(timer);
  });

  // So are the labels in the margin.
  $effect(() => {
    void document.revision;
    const range = visible;
    if (!range || !document.labels.on) return;
    const timer = setTimeout(() => void document.labels.refresh(range[0], range[1]), 120);
    return () => clearTimeout(timer);
  });

  // So is what the edition the pages are seen in leaves out.
  $effect(() => {
    void document.revision;
    const range = visible;
    if (!range || document.edition.chosen === null) return;
    const timer = setTimeout(() => void document.edition.refresh(range[0], range[1]), 60);
    return () => clearTimeout(timer);
  });

  // So are the marks under what the find bar found.
  $effect(() => {
    void document.revision;
    const range = visible;
    if (!range || !document.found.query) return;
    const timer = setTimeout(() => void document.found.refresh(range[0], range[1]), 60);
    return () => clearTimeout(timer);
  });

  /** The lines to draw under misspelled words: not the one under the caret, and only on screen. */
  const lines = $derived(underlines(document.spell.squiggles, caretOf(document.shown?.selection)));

  /** Opens the menu of the place right-clicked: the caret goes there first, as a click would. */
  async function contextMenu(event: MouseEvent, page: number): Promise<void> {
    event.preventDefault();
    if (readonly || !oncontext) return;
    focus();
    const { x, y } = place(event, event.currentTarget as HTMLElement);
    // Inside a selection the menu keeps the selection (to act on it); elsewhere the caret
    // goes where the button was pressed.
    const inside = document.shown?.boxes.some(
      (box) => box.page === page && box.left <= x && x <= box.right && box.top <= y && y <= box.bottom,
    );
    if (!inside) {
      const shown = document.nextShown();
      document.input({ type: "Click", value: { page, x, y, extend: false, count: 1 } });
      await shown;
    }
    oncontext(event.clientX, event.clientY);
  }

  /** Opens the menu at the caret: what the menu key and Shift+F10 do, and F7 after it selected a word. */
  export function menuAtCaret(): void {
    if (!caret || !area || !oncontext) return;
    const sheet = area.querySelector<HTMLElement>(`[data-page="${caret.page}"]`);
    if (!sheet) return;
    const box = sheet.getBoundingClientRect();
    oncontext(box.left + caret.x * scale, box.top + caret.bottom * scale + 2);
  }

  /** The block that was gone to from the outline, until the caret is there: it is to be at the top of the view. */
  let sought: number | null = null;
  /** What was selected when the outline was clicked: the session has not answered while it still is. */
  let leaving = "";

  /** Gives the keyboard to the document, for a heading that the outline goes to: its section is then read below it. */
  export function goToTop(block: number): void {
    sought = block;
    leaving = JSON.stringify(document.shown?.selection);
    focus();
    // The caret may be there already, and the pages have been scrolled since.
    if (isAtSought()) keepCaretInView(true);
  }

  /** Whether the caret is in the heading that the outline goes to. */
  function isAtSought(): boolean {
    const selection = document.shown?.selection;
    return selection?.type === "Text" && selection.value.focus.block === sought;
  }

  /** Gives the keyboard to the document. */
  export function focus(): void {
    // Something in the window sent the person here: what is selected next is where they went.
    opening = false;
    field?.focus({ preventScroll: true });
  }

  /** The place of a mouse event on a page, in points. */
  function place(event: MouseEvent, sheet: HTMLElement): { x: number; y: number } {
    const box = sheet.getBoundingClientRect();
    return { x: (event.clientX - box.left) / scale, y: (event.clientY - box.top) / scale };
  }

  function pressed(event: MouseEvent, page: number): void {
    if (event.button !== 0 || readonly) return;
    // The browser must not move the keyboard away from the hidden field, nor start
    // selecting the picture of the page.
    event.preventDefault();
    focus();
    dragging = true;
    // A click elsewhere ends what was being completed.
    naming.close();
    const { x, y } = place(event, event.currentTarget as HTMLElement);
    // Once for each click, and not each time the selection is described again.
    void document.nextShown().then(() => {
      const part = document.shown?.title_part;
      if (part) ontitle?.(part);
    });
    // `detail` counts the clicks in a row: 2 for a double click.
    document.input({ type: "Click", value: { page, x, y, extend: event.shiftKey, count: event.detail } });
  }

  /**
   * Files dropped on a page: pictures become figures after what they were dropped on, a
   * bibliography gives its entries to the document.
   */
  async function dropped(event: DragEvent, page: number): Promise<void> {
    if (readonly) return;
    const files = Array.from(event.dataTransfer?.files ?? []);
    const entries = files.filter((file) => /\.bib$/i.test(file.name));
    const pictures = files.filter((file) => isPicture(file.name, file.type));
    if (entries.length + pictures.length === 0) return;
    event.preventDefault();
    const { x, y } = place(event, event.currentTarget as HTMLElement);
    if (pictures.length > 0) document.input({ type: "Click", value: { page, x, y, extend: false, count: 1 } });
    for (const file of entries) await document.importBibEntries(await file.text());
    // A refusal is kept in `refused` by `addPictureData`.
    for (const file of pictures) await document.pastePicture(file, file.name).catch(() => {});
    focus();
  }

  function moved(event: MouseEvent, page: number): void {
    // `buttons` says which buttons are held now: the drag ends if the button was
    // released outside the window.
    if (!dragging || (event.buttons & 1) === 0) {
      dragging = false;
      return;
    }
    const { x, y } = place(event, event.currentTarget as HTMLElement);
    document.input({ type: "Drag", value: { page, x, y } });
  }

  function keyDown(event: KeyboardEvent): void {
    // The browser says on every key whether a composition is going on. A composition that
    // ended without its `compositionend` (focus taken away in the middle of a dead key, as
    // on a French keyboard) must not leave the field deaf to every key after it.
    if (!event.isComposing) composing = false;
    if (composing || readonly) return;
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      event.preventDefault();
      menuAtCaret();
      return;
    }
    if (naming.answering && naming.waits(event.key)) {
      event.preventDefault();
      document.order.after(naming.answering, pressOf(event));
      return;
    }
    if (naming.key(event.key)) {
      event.preventDefault();
      return;
    }
    // Shortcuts (Mod+B…) are not handled here: the app listens for them on the whole
    // window, so that they also work when the keyboard is elsewhere.
    const input = inputOf(event, mac);
    if (input) {
      event.preventDefault();
      document.order.send(() => {
        naming.pressed(event.key);
        document.input(input);
      });
    }
  }

  /** Sends what was typed into the hidden field, and empties it. */
  function typed(): void {
    if (composing || readonly || !field || field.value === "") return;
    const letters = field.value;
    document.order.send(() => {
      naming.typed(letters);
      document.input({ type: "Type", value: letters });
    }, letters);
    field.value = "";
  }

  /** Where the selection was at the last look: what is selected, among how many pages, how far down them in pixels. */
  let stood: { selection: string; pages: number; top: number } | null = null;

  /**
   * Whether the pages moved under a selection that is the same: when a long document has just
   * opened, the few pages of the place someone went to become page 200 and those after. What was on the
   * screen then stays there.
   */
  function movedWithPages(top: number): boolean {
    // Only read: pages that come are no reason to go back to the caret.
    const now = untrack(() => ({ selection: JSON.stringify(document.shown?.selection), pages: document.pages.length, top }));
    const before = stood;
    stood = now;
    if (!area || !before || before.selection !== now.selection || before.pages === now.pages) return false;
    area.scrollTop += now.top - before.top;
    return true;
  }

  /** Whether the document was opened and nobody went anywhere yet, and what is selected meanwhile. */
  let opening = false;
  let openedOn: string | null = null;

  /**
   * Scrolls so that the caret is in view and moves the hidden field to it. `force` scrolls even
   * while the mouse is dragging a selection.
   */
  function keepCaretInView(force = false): void {
    // The document was just opened: it shows its start, whatever the caret was put on (in a thesis
    // the table of contents, some pages on).
    const selection = opening ? JSON.stringify(document.shown?.selection) : "";
    // Without a caret (a block selected whole: an equation, a table of contents just put
    // in), the first box around what is selected.
    const place = caret ?? selectedBox;
    if (!place || !area) return;
    const sheet = area.querySelector<HTMLElement>(`[data-page="${place.page}"]`);
    if (!sheet) return;
    if (field) {
      field.style.left = `${sheet.offsetLeft + ("x" in place ? place.x : place.left) * scale}px`;
      field.style.top = `${sheet.offsetTop + place.top * scale}px`;
    }
    if (opening && !force) {
      openedOn ??= selection;
      if (selection === openedOn) return;
    }
    opening = false;
    if (movedWithPages(sheet.offsetTop + place.top * scale) && !force) return;
    // The title was clicked: the caret is elsewhere, and opening the panel must not go back to it.
    if (document.shown?.title_part && !force) return;
    if (dragging && !force) return;
    // A key pressed right after the click led elsewhere: coming to that heading later is no visit from the outline.
    if (sought !== null && !isAtSought() && JSON.stringify(document.shown?.selection) !== leaving) sought = null;
    const margin = 40;
    const view = area.getBoundingClientRect();
    const box = sheet.getBoundingClientRect();
    const top = box.top + place.top * scale;
    if (isAtSought()) {
      sought = null;
      area.scrollTop += top - (view.top + margin);
      return;
    }
    // Of a block taller than the window, the top.
    const bottom = Math.min(box.top + place.bottom * scale, top + view.height / 2);
    if (top < view.top + margin) area.scrollTop -= view.top + margin - top;
    else if (bottom > view.bottom - margin) area.scrollTop += bottom - (view.bottom - margin);
  }

  /**
   * Shows the place the selection is at and gives the keyboard to the document: what happens
   * when another window (a manager) cited or went to a use. The caret follows the selection
   * by itself; this is for a selection that did not move.
   */
  export function reveal(): void {
    keepCaretInView(true);
    focus();
  }

  /** Shows the place the selection is at, and leaves the keyboard where it is: the pages may only be looked at. */
  export function show(): void {
    keepCaretInView(true);
  }

  // A document just shown is ready to be typed in: the caret at its start, the keyboard in it.
  // Without this nothing is selected and no field has the keyboard until the first click, and
  // what a person types is lost without a word.
  let ready = false;
  $effect(() => {
    if (ready || readonly || !field || !document.pages.some(Boolean)) return;
    ready = true;
    const selection = untrack(() => document.shown?.selection);
    if (!selection || selection.type === "Nothing") {
      document.input({ type: "Begin" });
      opening = true;
    }
    if (nobodyHasKeyboard()) field.focus({ preventScroll: true });
  });

  /**
   * A key pressed while nothing has the keyboard (after a click on the gray around the pages,
   * a button that went away) is for the document: it takes the keyboard back, and the key.
   */
  function strayKey(event: KeyboardEvent): void {
    if (readonly || event.defaultPrevented || event.target === field || !typedNowhere(event)) return;
    focus();
    keyDown(event);
  }

  /**
   * Keeps the pages where they are on the screen when a line of news or the find bar comes over
   * them or goes: what the area loses at its top is scrolled by. An observer hears it before the
   * window is drawn, so nothing is seen to jump.
   */
  $effect(() => {
    if (!area) return;
    const pages = area;
    let top = pages.getBoundingClientRect().top;
    const watch = new ResizeObserver(() => {
      const now = pages.getBoundingClientRect().top;
      pages.scrollTop += now - top;
      top = now;
    });
    watch.observe(pages);
    return () => watch.disconnect();
  });

  // Keeps the caret in view: after a key, the page scrolls to where the caret went.
  // The hidden field follows the caret.
  $effect(() => keepCaretInView());
</script>

<svelte:window onkeydown={strayKey} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="area" bind:this={area} bind:offsetWidth={areaWidth} onmouseup={() => (dragging = false)} onscroll={() => (measure(), placeList())}>
  <!-- The pages are centered when the area is wider than they are; when it is narrower
       this inner box is as wide as the widest page, and the area scrolls sideways. -->
  <div class="sheets">
  {#each document.pages as page, index (index)}
    {#if page}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="sheet"
        data-page={index}
        style:--point="{scale}px"
        style:width="{page.width * scale}px"
        style:height="{page.height * scale}px"
        onmousedown={(event) => pressed(event, index)}
        onmousemove={(event) => moved(event, index)}
        oncontextmenu={(event) => void contextMenu(event, index)}
        ondragover={(event) => !readonly && event.preventDefault()}
        ondrop={(event) => void dropped(event, index)}
      >
        <div class="drawing" use:drawn={{ page, patch: document.patches.get(index) ?? null, near: near(index) }}></div>
        {#each lines as line (line.key)}
          {#if line.page === index && visible && index >= visible[0] && index <= visible[1]}
            <div
              class="squiggle"
              data-squiggle
              style:left="{line.left * scale}px"
              style:top="{line.bottom * scale - 3}px"
              style:width="{(line.right - line.left) * scale}px"
            ></div>
          {/if}
        {/each}
        {#if document.edition.spots.some((spot) => spot.page === index)}
          <!-- One veil for all: a block in another would else be dimmed twice. -->
          <div class="left-out" data-left-out>
            {#each document.edition.spots as spot}
              {#if spot.page === index}
                <div
                  style:left="{spot.left * scale}px"
                  style:top="{spot.top * scale}px"
                  style:width="{(spot.right - spot.left) * scale}px"
                  style:height="{(spot.bottom - spot.top) * scale}px"
                ></div>
              {/if}
            {/each}
          </div>
        {/if}
        {#if document.labels.on && onlabel}
          <PageLabels marks={document.labels.marks} page={index} {scale} onopen={onlabel} />
        {/if}
        {#each document.found.boxes as box}
          {#if box.page === index}
            <div
              class="found"
              style:left="{box.left * scale}px"
              style:top="{box.top * scale}px"
              style:width="{(box.right - box.left) * scale}px"
              style:height="{(box.bottom - box.top) * scale}px"
            ></div>
          {/if}
        {/each}
        {#each boxes as box}
          {#if box.page === index}
            <div
              class="selected"
              style:left="{box.left * scale}px"
              style:top="{box.top * scale}px"
              style:width="{(box.right - box.left) * scale}px"
              style:height="{(box.bottom - box.top) * scale}px"
            ></div>
          {/if}
        {/each}
        {#if !readonly && document.shown}
          <PageTable
            cells={document.shown.cells}
            caption={document.shown.caption_place}
            page={index}
            {scale}
            {caret}
            oncaption={(block) => {
              const at = { block, part: { type: "Caption" as const }, offset: 0 };
              document.input({ type: "Select", value: { type: "Text", value: { anchor: at, focus: at } } });
              focus();
            }}
          />
        {/if}
        {#if caret && caret.page === index}
          <!-- The key makes the caret a new element when it moves, which restarts
               its blinking: a caret that was just moved is always visible. -->
          {#key `${caret.x}:${caret.top}`}
            <div
              class="caret"
              class:blinking={focused}
              style:left="{caret.x * scale}px"
              style:top="{caret.top * scale}px"
              style:height="{(caret.bottom - caret.top) * scale}px"
            ></div>
          {/key}
          {#if document.shown?.empty_caption}
            <!-- Nothing on the page says that the caret is in a caption: these words do. -->
            <div class="caption-here" style:left="{caret.x * scale + 4}px" style:top="{caret.top * scale}px" style:line-height="{(caret.bottom - caret.top) * scale}px">
              {say("caption.here")}
            </div>
          {/if}
        {/if}
      </div>
    {:else}
      <div class="sheet waiting"></div>
    {/if}
  {/each}
  </div>
  <!-- The hidden field that receives the keys. It is moved to the caret (see the
       effect above), so that the window of an input method (accents, Chinese…) opens
       next to it. -->
  <textarea
    class="field"
    bind:this={field}
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    aria-label={document.name}
    onkeydown={keyDown}
    oninput={typed}
    oncompositionstart={() => (composing = true)}
    oncompositionend={() => {
      composing = false;
      typed();
    }}
    onfocus={() => (focused = true)}
    onblur={() => {
      focused = false;
      // What was being composed is dropped with the focus (see keyDown).
      composing = false;
    }}
  ></textarea>
</div>
{#if caretLine && focused}
  <Offers {naming} line={caretLine} citable={document.citable} />
{/if}

<style>
  .left-out {
    position: absolute;
    inset: 0;
    opacity: 0.7;
    pointer-events: none;
  }
  .left-out > div {
    position: absolute;
    background: var(--paper);
  }
  .area {
    /* The hidden field is placed from the corner of this area. */
    position: relative;
    height: 100%;
    overflow: auto;
    background: var(--desk);
  }
  .sheets {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding: 24px 12px;
    box-sizing: border-box;
    width: max-content;
    min-width: 100%;
  }
  .sheet {
    position: relative;
    flex: none;
    background: var(--paper);
    box-shadow: var(--shadow-page);
    cursor: text;
  }
  .sheet.waiting {
    width: 60%;
    aspect-ratio: 210 / 297;
    opacity: 0.5;
  }
  /* What `sheet.ts` draws: pictures, each in a box that cuts it. */
  .drawing,
  .drawing > :global(div) {
    position: absolute;
    overflow: hidden;
  }
  .drawing {
    inset: 0;
    user-select: none;
  }
  .drawing :global(img) {
    position: absolute;
    display: block;
  }
  .found {
    position: absolute;
    background: var(--paper-found);
    mix-blend-mode: multiply;
    pointer-events: none;
  }
  .selected {
    position: absolute;
    background: var(--paper-accent-soft);
    pointer-events: none;
  }
  /* A red wavy line under a misspelled word: a small zigzag picture repeated along its width. */
  .squiggle {
    position: absolute;
    height: 3px;
    pointer-events: none;
    background: url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='4' height='3'><path d='M0 2.5 L1 0.5 L2 2.5 L3 0.5 L4 2.5' fill='none' stroke='%23d93025' stroke-width='0.8'/></svg>") repeat-x left bottom;
  }
  .caret {
    position: absolute;
    width: 1.5px;
    margin-left: -0.75px;
    background: var(--paper-accent);
    pointer-events: none;
  }
  .caption-here {
    position: absolute;
    white-space: nowrap;
    font-size: 12px;
    /* On the page, which is white in the dark theme too. */
    color: color-mix(in srgb, var(--paper-ink) 60%, transparent);
    pointer-events: none;
  }
  .caret.blinking {
    animation: blink 1.1s steps(1) infinite;
  }
  @keyframes blink {
    50% {
      opacity: 0;
    }
  }
  /* The field is there for the keyboard, not to be seen. */
  .field {
    position: absolute;
    width: 1px;
    height: 1em;
    padding: 0;
    border: 0;
    outline: none;
    resize: none;
    overflow: hidden;
    opacity: 0;
    pointer-events: none;
    left: 0;
    top: 0;
  }
</style>
