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
  import { afterKey, afterTyping, nextChoice, typedLength, type Pending } from "../document/completion";
  import { inputOf } from "../document/keys";
  import type { OpenDocument } from "../document/open.svelte";
  import { PageImages, PIXELS_PER_POINT } from "../document/pages";
  import type { Offer } from "../wire/Offer";
  import type { Words } from "../words/en";
  import { say } from "../words/words";

  interface Props {
    /** The document to show. */
    document: OpenDocument;
    /** 1 shows the pages at the size they print. */
    zoom: number;
    /** Whether the pages are only looked at: clicks and keys change nothing. */
    readonly?: boolean;
  }
  let { document, zoom, readonly = false }: Props = $props();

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

  /** What was typed after an `@`, while the completion is open; `null` otherwise. */
  let pending: Pending | null = $state(null);
  /** What the session offers for it, and the rank of the offer that Enter takes. */
  let offers: Offer[] = $state([]);
  let chosen = $state(0);

  // The offers are asked again whenever what was typed changes.
  $effect(() => {
    const asked = pending;
    if (asked === null) {
      offers = [];
      return;
    }
    void document.complete(asked.typed).then((found) => {
      // An answer that comes after more was typed is out of date.
      if (pending !== asked) return;
      offers = found;
      chosen = 0;
    });
  });

  /** Puts the chosen offer in the place of what was typed. */
  function accept(offer: Offer): void {
    if (pending === null) return;
    document.input({ type: "Complete", value: { back: typedLength(pending), offer } });
    pending = null;
  }

  /**
   * Lets the completion take a key when it is open with something to offer. Returns
   * whether it did; otherwise the key goes to the document as usual.
   */
  function completionKey(event: KeyboardEvent): boolean {
    if (pending === null || offers.length === 0) return false;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      chosen = nextChoice(chosen, event.key, offers.length);
    } else if (event.key === "Enter" || event.key === "Tab") {
      const offer = offers[chosen];
      if (offer) accept(offer);
    } else if (event.key === "Escape") {
      pending = null;
    } else {
      return false;
    }
    return true;
  }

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
    if (event.button !== 0 || readonly) return;
    // The browser must not move the keyboard away from the hidden field, nor start
    // selecting the picture of the page.
    event.preventDefault();
    focus();
    dragging = true;
    // A click elsewhere ends what was being completed.
    pending = null;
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
    if (composing || readonly) return;
    if (completionKey(event)) {
      event.preventDefault();
      return;
    }
    // Shortcuts (Mod+B…) are not handled here: the app listens for them on the whole
    // window, so that they also work when the keyboard is elsewhere.
    const input = inputOf(event, mac);
    if (input) {
      event.preventDefault();
      pending = afterKey(pending, event.key);
      document.input(input);
    }
  }

  /** Sends what was typed into the hidden field, and empties it. */
  function typed(): void {
    if (composing || readonly || !field || field.value === "") return;
    pending = afterTyping(pending, field.value);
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
          {#if pending !== null && offers.length > 0}
            <!-- The offers of the completion, under the caret. `onmousedown` is
                 stopped so that a click on an offer is not a click on the page. -->
            <ul
              class="offers"
              role="listbox"
              aria-label={say("completion.title")}
              style:left="{caret.x * scale}px"
              style:top="{caret.bottom * scale + 4}px"
              onmousedown={(event) => {
                event.preventDefault();
                event.stopPropagation();
              }}
            >
              {#each offers as offer, rank}
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <li
                  role="option"
                  aria-selected={rank === chosen}
                  class:chosen={rank === chosen}
                  onmousemove={() => (chosen = rank)}
                  onclick={() => accept(offer)}
                >
                  <span class="name">{offer.candidate.label}</span>
                  <span class="detail">{offer.candidate.detail}</span>
                  <span class="kind">{say(`completion.${offer.kind}` as keyof Words)}</span>
                </li>
              {/each}
            </ul>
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
  .offers {
    position: absolute;
    z-index: 4;
    width: 420px;
    max-height: 260px;
    overflow: auto;
    margin: 0;
    padding: 4px;
    list-style: none;
    cursor: default;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
    font-family: var(--font);
    font-size: 13px;
    color: var(--ink);
  }
  .offers li {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0 12px;
    padding: 4px 8px;
    border-radius: var(--radius);
  }
  .offers li.chosen {
    background: var(--accent-soft);
  }
  .offers .name {
    font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
  }
  .offers .kind {
    grid-row: 1;
    grid-column: 2;
    font-size: 11px;
    color: var(--ink-soft);
  }
  .offers .detail {
    grid-column: 1 / -1;
    color: var(--ink-soft);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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
