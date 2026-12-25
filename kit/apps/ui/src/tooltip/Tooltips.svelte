<!--
  The tooltips of a window. There is one of these for the whole window (each `main.ts` puts it
  there), and it speaks for every element that has a `data-tip`:

      <button data-tip={commands.tip("bold", mac)}>…

  The first line of the text is the name and the shortcut, what follows an explanation
  (docs/dev/wording.md, rule 7). The browser's own tooltip (`title`) is not used: it is slow, does
  not follow the theme, and does not show for who uses the keyboard.

  It shows after a moment on the control, at once when another one was just read, and goes as
  soon as the person does something. A program that reads the screen aloud is given it as
  the description of the control.
-->
<script lang="ts">
  import { besideControl, type Box } from "./place";

  /** How long the pointer rests on a control before its tooltip shows, in milliseconds. */
  const PATIENCE = 500;
  /** How long after a tooltip went the next one still shows at once. */
  const FRESH = 400;
  /** A control taller than this is a surface: its tooltip follows the pointer. In pixels. */
  const LARGE = 120;
  /** The height of the arrow of the pointer. */
  const CURSOR = 16;
  /** The name of the tooltip, for `aria-describedby`. */
  const ID = "decker-tooltip";

  /** What the tooltip is about, while the person waits for it or reads it. */
  let control: HTMLElement | null = null;
  /** Where the pointer came on it; `null` when the keyboard did. */
  let pointer: { x: number; y: number } | null = null;
  /** The text shown; `null` when there is none. */
  let text: string | null = $state(null);
  let place = $state({ left: 0, top: 0 });
  let box: HTMLElement | undefined = $state();
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** When the last tooltip went. */
  let gone = -Infinity;

  const lines = $derived((text ?? "").split("\n"));

  /** The element with a tooltip that holds `target`, if one does. */
  const about = (target: EventTarget | null): HTMLElement | null =>
    target instanceof Element ? target.closest<HTMLElement>("[data-tip]") : null;

  function hide(): void {
    clearTimeout(timer);
    if (text !== null) {
      gone = performance.now();
      if (control?.getAttribute("aria-describedby") === ID) control.removeAttribute("aria-describedby");
    }
    control = null;
    text = null;
  }

  function show(): void {
    // What it was about may have left the window meanwhile.
    const tip = control?.isConnected ? control.dataset.tip : undefined;
    if (!control || !tip) return hide();
    text = tip;
    // What already names the control is not said twice.
    const named = control.getAttribute("aria-label") ?? control.textContent?.trim();
    if (named !== tip && !control.hasAttribute("aria-describedby")) control.setAttribute("aria-describedby", ID);
  }

  function wait(next: HTMLElement, at: { x: number; y: number } | null): void {
    hide();
    control = next;
    pointer = at;
    timer = setTimeout(show, performance.now() - gone < FRESH ? 0 : PATIENCE);
  }

  function over(event: PointerEvent): void {
    // A finger has no "over", and a drag is not a question.
    if (event.pointerType === "touch" || event.buttons !== 0) return;
    const next = about(event.target);
    if (next === control) return;
    if (next) wait(next, { x: event.clientX, y: event.clientY });
    else hide();
  }

  function focused(event: FocusEvent): void {
    const next = about(event.target);
    // The keyboard came to a button; a field to type in would be hidden by its own tooltip.
    if (next && next === event.target && next.matches(":focus-visible:not(input, select, textarea)")) wait(next, null);
  }

  function scrolled(): void {
    // The keyboard comes to a button out of sight, and the window scrolls to it: it is still asked about.
    if (text !== null || pointer !== null) hide();
  }

  /** The box the tooltip goes beside: the control, or the pointer on something as large as a page. */
  function boxOf(of: HTMLElement): Box {
    const whole = of.getBoundingClientRect();
    if (!pointer || whole.height <= LARGE) return whole;
    return { left: pointer.x, right: pointer.x, top: pointer.y, bottom: pointer.y + CURSOR };
  }

  // Once its size is known, it goes to its place, over everything: a dialog, a slide shown full screen.
  $effect(() => {
    if (text === null || !box || !control) return;
    box.showPopover?.();
    const menu = control.matches("[role^=menuitem]");
    const size = { width: box.offsetWidth, height: box.offsetHeight };
    place = besideControl(boxOf(control), size, { width: innerWidth, height: innerHeight }, menu);
  });
</script>

<svelte:window onblur={hide} />
<svelte:document
  onpointerover={over}
  onpointerdowncapture={hide}
  onkeydowncapture={hide}
  onfocusin={focused}
  onfocusout={hide}
  onscrollcapture={scrolled}
  onpointerleave={hide}
/>

{#if text !== null}
  <div class="tip" id={ID} role="tooltip" popover="manual" bind:this={box} style:left="{place.left}px" style:top="{place.top}px">
    <span>{lines[0]}</span>
    {#each lines.slice(1) as line}<span class="more">{line}</span>{/each}
  </div>
{/if}

<style>
  .tip {
    position: fixed;
    inset: auto;
    z-index: 60;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    width: max-content;
    max-width: min(320px, calc(100vw - 12px));
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--ink);
    box-shadow: var(--shadow-menu);
    font: var(--text-small) / 1.4 var(--font);
    /* The path of a file has no space to be cut at. */
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    text-align: start;
    /* The pointer goes through it, to the control it may cover. */
    pointer-events: none;
  }
  .more {
    color: var(--ink-soft);
  }
</style>
