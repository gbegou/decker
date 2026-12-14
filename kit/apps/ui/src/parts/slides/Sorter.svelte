<!--
  The sorter: the slides as small pictures in a strip, in order.

  A click shows a slide and chooses it (Shift or Control adds it to those chosen); a
  drag moves the slides chosen to where it ends; Delete deletes them; the arrows go to
  the slide before or after. The button at the bottom adds a slide after the one shown.
  A slide not in both the talk and the handout has a small mark (T, H or D, with a
  tooltip); a draft is drawn pale. The number beside a thumbnail is its number in the
  talk (none when it is not in the talk); a slide only in the handout shows its number
  in the handout inside its mark ("H 2"). With `commands`, a right click on a
  thumbnail, or its "⋯" button, opens the slide's menu (SlideMenu.svelte): the slide
  is chosen first, unless it is among those chosen already.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import type { CommandId, Registry } from "../../commands/registry";
  import type { SlideId } from "../../wire/SlideId";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { findSlide } from "../../slides/model";
  import { SlideImages } from "../../slides/pages";
  import { afterSorterClick, chosenSlides } from "../../slides/selection";
  import { gapAt, movesAnything, moveTarget } from "../../slides/sorter";
  import { markOf, slideNumbers } from "../../slides/visibility";
  import { say } from "../../words/words";
  import SlideMenu from "./SlideMenu.svelte";

  interface Props {
    presentation: OpenPresentation;
    /** Adds a slide after the one shown (the app's command, with its layout). */
    onadd: () => void;
    /** The app's commands, for the menu of a slide; no menu without. */
    commands?: Registry;
    /** The commands of a slide's menu, in order. */
    menuItems?: CommandId[];
    /** The commands of a slide's menu that set its visibility. */
    visibilityItems?: CommandId[];
    /** Adds a slide after the one shown, with a layout (the menu's last part). */
    onaddWith?: (layout: string) => void;
  }
  let { presentation, onadd, commands, menuItems = [], visibilityItems = [], onaddWith = () => {} }: Props =
    $props();
  const numbers = $derived(slideNumbers(presentation.model?.slides ?? []));

  /** The menu open: of which slide, and where. */
  let menu: { slide: SlideId; x: number; y: number } | null = $state(null);
  const layouts = $derived(presentation.model?.layouts.map((layout) => layout.name) ?? []);

  /** Opens the menu of a slide, choosing it first unless it is among those chosen. */
  function openMenu(slide: SlideId, x: number, y: number): void {
    if (!commands) return;
    if (!chosen.includes(slide)) presentation.select(afterSorterClick(presentation.selection, slide, false));
    menu = { slide, x, y };
  }

  /** How far the mouse must go before a press becomes a drag, in pixels. */
  const START = 4;

  const images = new SlideImages();
  onDestroy(() => images.clear());

  let list: HTMLOListElement | undefined = $state();
  /** The slides chosen, or the one shown when none is chosen in the sorter. */
  const chosen = $derived.by(() => {
    const slides = chosenSlides(presentation.selection);
    return slides.length > 0 ? slides : presentation.slide === null ? [] : [presentation.slide];
  });

  /** A drag under way: where it started, the slides it moves, and the gap it would end in. */
  let drag: { start: number; moving: SlideId[]; begun: boolean } | null = null;
  let gap: number | null = $state(null);

  /** The middles of the thumbnails on screen, top to bottom. */
  function middles(): number[] {
    const items = list?.querySelectorAll<HTMLElement>("[data-slide-item]") ?? [];
    return [...items].map((item) => {
      const box = item.getBoundingClientRect();
      return box.top + box.height / 2;
    });
  }

  function pressed(event: PointerEvent, slide: SlideId): void {
    if (event.button !== 0) return;
    const add = event.shiftKey || event.ctrlKey || event.metaKey;
    const selection = afterSorterClick(presentation.selection, slide, add);
    presentation.select(selection);
    list?.focus({ preventScroll: true });
    if (add) return;
    const moving = chosen.includes(slide) && chosen.length > 1 ? chosen : [slide];
    drag = { start: event.clientY, moving, begun: false };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function movedOver(event: PointerEvent): void {
    if (!drag) return;
    if (!drag.begun && Math.abs(event.clientY - drag.start) < START) return;
    drag.begun = true;
    gap = gapAt(middles(), event.clientY);
  }

  function released(): void {
    const done = drag;
    drag = null;
    const at = gap;
    gap = null;
    if (!done?.begun || at === null) return;
    const to = moveTarget(presentation.slides, done.moving, at);
    if (!movesAnything(presentation.slides, done.moving, to)) return;
    // The slides moved are those chosen: they are chosen before the move.
    presentation.select({ type: "Slides", value: done.moving });
    presentation.run({ type: "MoveSlides", value: { to } });
  }

  function keyDown(event: KeyboardEvent): void {
    const at = presentation.slide === null ? -1 : presentation.slides.indexOf(presentation.slide);
    if (event.key === "Delete" || event.key === "Backspace") {
      if (chosen.length === 0) return;
      presentation.select({ type: "Slides", value: chosen });
      presentation.run({ type: "Delete" });
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      const next = presentation.slides[at + (event.key === "ArrowUp" ? -1 : 1)];
      if (next !== undefined) presentation.select({ type: "Slides", value: [next] });
    } else {
      return;
    }
    event.preventDefault();
  }
</script>

<section class="sorter" aria-label={say("sorter.title")}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <ol bind:this={list} tabindex="0" onkeydown={keyDown}>
    {#each presentation.slides as slide, rank (slide)}
      {@const page = presentation.pages.get(slide)}
      {@const visibility = findSlide(presentation.model, slide)?.attrs.visibility ?? "Everywhere"}
      {@const mark = markOf(visibility)}
      {#if gap === rank}<li class="drop" aria-hidden="true"></li>{/if}
      <li
        data-slide-item={slide}
        class:shown={presentation.slide === slide}
        class:chosen={chosen.includes(slide)}
        class:draft={visibility === "Draft"}
        data-visibility={visibility}
        aria-label={say("sorter.slide", { number: rank + 1 })}
        aria-current={presentation.slide === slide ? "true" : undefined}
        onpointerdown={(event) => pressed(event, slide)}
        onpointermove={movedOver}
        onpointerup={released}
        onpointercancel={released}
        oncontextmenu={(event) => {
          if (!commands) return;
          event.preventDefault();
          openMenu(slide, event.clientX, event.clientY);
        }}
      >
        <span class="rank">{numbers.get(slide)?.talk ?? ""}</span>
        <div class="thumb" style:aspect-ratio="{presentation.size.width} / {presentation.size.height}">
          {#if page}<img src={images.of(slide, page)} alt="" draggable="false" />{/if}
        </div>
        {#if mark}
          <span class="mark {visibility}" data-visibility-mark={visibility} title={say(mark.words)} aria-label={say(mark.words)}
            >{mark.sign}{visibility === "HandoutOnly" ? ` ${numbers.get(slide)?.handout ?? ""}` : ""}</span
          >
        {/if}
        {#if commands}
          <button
            type="button"
            class="more"
            data-slide-menu-button={slide}
            aria-label={say("sorter.menu", { number: rank + 1 })}
            title={say("sorter.menu", { number: rank + 1 })}
            onpointerdown={(event) => event.stopPropagation()}
            onclick={(event) => {
              const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
              openMenu(slide, box.left, box.bottom);
            }}>⋯</button
          >
        {/if}
      </li>
    {/each}
    {#if gap === presentation.slides.length}<li class="drop" aria-hidden="true"></li>{/if}
  </ol>
  <button type="button" class="add" data-sorter-add onclick={onadd}>+ {say("sorter.add")}</button>
</section>
{#if menu && commands}
  <SlideMenu
    {commands}
    items={menuItems}
    visibility={visibilityItems}
    {layouts}
    at={menu}
    number={presentation.slides.indexOf(menu.slide) + 1}
    onlayout={onaddWith}
    onclose={() => (menu = null)}
  />
{/if}

<style>
  .sorter {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--panel);
  }
  ol {
    flex: 1;
    margin: 0;
    padding: 10px 10px 10px 4px;
    list-style: none;
    overflow-y: auto;
    outline: none;
  }
  li {
    position: relative;
    display: grid;
    grid-template-columns: 22px 1fr;
    align-items: start;
    margin-bottom: 10px;
    cursor: pointer;
    user-select: none;
    touch-action: none;
  }
  .rank {
    padding-top: 2px;
    text-align: right;
    padding-right: 6px;
    font-size: 11px;
    color: var(--ink-soft);
  }
  .thumb {
    background: var(--paper);
    border-radius: 2px;
    box-shadow: 0 0 0 1px var(--line);
    overflow: hidden;
  }
  li.chosen .thumb {
    box-shadow: 0 0 0 2px var(--accent-soft);
  }
  li.shown .thumb {
    box-shadow: 0 0 0 2px var(--accent);
  }
  li.draft .thumb {
    opacity: 0.4;
  }
  /* The mark of a visibility, on the thumbnail's bottom left corner. */
  .mark {
    position: absolute;
    left: 26px;
    bottom: 4px;
    min-width: 14px;
    padding: 0 3px;
    border-radius: 3px;
    font-size: 10px;
    font-weight: 600;
    line-height: 14px;
    text-align: center;
    color: var(--panel);
  }
  .mark.TalkOnly {
    background: var(--accent);
  }
  .mark.HandoutOnly {
    background: var(--ink-soft);
  }
  .mark.Draft {
    background: var(--panel);
    color: var(--ink);
    box-shadow: 0 0 0 1px var(--line);
  }
  /* The button of a slide's menu, over the thumbnail's corner, seen on hover. */
  .more {
    position: absolute;
    top: 3px;
    right: 3px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: 4px;
    background: var(--panel);
    color: var(--ink);
    line-height: 16px;
    cursor: pointer;
    opacity: 0;
  }
  li:hover .more,
  li.shown .more,
  .more:focus-visible {
    opacity: 1;
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
  .drop {
    height: 2px;
    margin: -6px 0 4px 22px;
    background: var(--accent);
    cursor: default;
  }
  .add {
    margin: 8px;
    padding: 6px;
    border: 1px dashed var(--line);
    border-radius: var(--radius);
    background: none;
    cursor: pointer;
    color: var(--ink-soft);
  }
  .add:hover {
    background: var(--hover);
  }
</style>
