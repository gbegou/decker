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
  import { onDestroy } from "svelte";
  import { onMac } from "../commands/shortcut";
  import { inputOf } from "../document/keys";
  import type { OpenDocument } from "../document/open.svelte";
  import { PageImages, PIXELS_PER_POINT } from "../document/pages";
  import { say } from "../words/words";

  interface Props {
    /** The document to show. */
    document: OpenDocument;
    /** 1 shows the pages at the size they print. */
    zoom: number;
  }
  let { document, zoom }: Props = $props();

  const mac = onMac();
  const images = new PageImages();
  onDestroy(() => images.clear());

  const scale = $derived(zoom * PIXELS_PER_POINT);
  const caret = $derived(document.shown?.caret ?? null);
  const boxes = $derived(document.shown?.boxes ?? []);

  /** The scrolling area, and the hidden field that receives what is typed. */
  let area: HTMLDivElement | undefined = $state();
  let field: HTMLTextAreaElement | undefined = $state();
  /** Whether the field has the keyboard: the caret blinks only then. */
  let focused = $state(false);
  /** Whether a mouse button is held since a press on a page: moves extend the selection. */
  let dragging = false;
  /** Whether an input method is composing a character (an accent, Chinese…). */
  let composing = false;

  /** Gives the keyboard to the document. */
  export function focus(): void {
    field?.focus({ preventScroll: true });
  }

  /** The place of a mouse event on a page, in points. */
  function place(event: MouseEvent, sheet: HTMLElement): { x: number; y: number } {
    const box = sheet.getBoundingClientRect();
    return { x: (event.clientX - box.left) / scale, y: (event.clientY - box.top) / scale };
  }

  function pressed(event: MouseEvent, page: number): void {
    if (event.button !== 0) return;
    // The browser must not move the keyboard away from the hidden field, nor start
    // selecting the picture of the page.
    event.preventDefault();
    focus();
    dragging = true;
    const { x, y } = place(event, event.currentTarget as HTMLElement);
    // `detail` counts the clicks in a row: 2 for a double click.
    document.input({ type: "Click", value: { page, x, y, extend: event.shiftKey, count: event.detail } });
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
    if (composing) return;
    // Shortcuts (Mod+B…) are not handled here: the app listens for them on the whole
    // window, so that they also work when the keyboard is elsewhere.
    const input = inputOf(event, mac);
    if (input) {
      event.preventDefault();
      document.input(input);
    }
  }

  /** Sends what was typed into the hidden field, and empties it. */
  function typed(): void {
    if (composing || !field || field.value === "") return;
    document.input({ type: "Type", value: field.value });
    field.value = "";
  }

  // Keeps the caret in view: after a key, the page scrolls to where the caret went.
  // The hidden field follows the caret.
  $effect(() => {
    if (!caret || !area) return;
    const sheet = area.querySelector<HTMLElement>(`[data-page="${caret.page}"]`);
    if (!sheet) return;
    if (field) {
      field.style.left = `${sheet.offsetLeft + caret.x * scale}px`;
      field.style.top = `${sheet.offsetTop + caret.top * scale}px`;
    }
    if (dragging) return;
    const view = area.getBoundingClientRect();
    const box = sheet.getBoundingClientRect();
    const top = box.top + caret.top * scale;
    const bottom = box.top + caret.bottom * scale;
    const margin = 40;
    if (top < view.top + margin) area.scrollTop -= view.top + margin - top;
    else if (bottom > view.bottom - margin) area.scrollTop += bottom - (view.bottom - margin);
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="area" bind:this={area} onmouseup={() => (dragging = false)}>
  <!-- The pages are centred when the area is wider than they are; when it is narrower
       this inner box is as wide as the widest page, and the area scrolls sideways. -->
  <div class="sheets">
  {#each document.pages as page, index (index)}
    {#if page}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="sheet"
        data-page={index}
        title={page.label ? say("page.label", { label: page.label }) : undefined}
        style:width="{page.width * scale}px"
        style:height="{page.height * scale}px"
        onmousedown={(event) => pressed(event, index)}
        onmousemove={(event) => moved(event, index)}
      >
        <img src={images.of(page)} alt="" draggable="false" decoding="sync" />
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
    onblur={() => (focused = false)}
  ></textarea>
</div>

<style>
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
    padding: 24px;
    box-sizing: border-box;
    width: max-content;
    min-width: 100%;
  }
  .sheet {
    position: relative;
    flex: none;
    background: var(--paper);
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.08),
      0 2px 8px rgba(0, 0, 0, 0.12);
    cursor: text;
  }
  .sheet.waiting {
    width: 60%;
    aspect-ratio: 210 / 297;
    opacity: 0.5;
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
    user-select: none;
  }
  .selected {
    position: absolute;
    background: var(--accent-soft);
    pointer-events: none;
  }
  .caret {
    position: absolute;
    width: 1.5px;
    margin-left: -0.75px;
    background: var(--accent);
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
