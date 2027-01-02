<!--
  The sorter: the slides as small pictures in a strip, in order.

  A click shows a slide and chooses it (Shift or Control adds it to those chosen); a
  drag moves the slides chosen to where it ends; Delete deletes them; the arrows go to
  the slide before or after. The button at the bottom adds a slide after the one shown.
  A slide not in both the talk and the handout has a small mark (T, H or D, with a
  tooltip); a draft is drawn pale. The number beside a thumbnail is its number in the
  talk (none when it is not in the talk); a slide only in the handout shows its number
  in the handout inside its mark ("H 2"). A star says that its slide has builds.
  The name of a section stands above its first slide: its arrow folds the section, a click on
  the name chooses all its slides, to move or delete them together, a double click renames it. With `commands`, a right click on a
  thumbnail, or its "⋯" button, opens the slide's menu (SlideMenu.svelte): the slide
  is chosen first, unless it is among those chosen already.
-->
<script lang="ts">
  import { keptFields, provideUnsent } from "../../document/kept.svelte";
  import { onDestroy } from "svelte";
  import type { CommandId, Registry } from "../../commands/registry";
  import type { SlideId } from "../../wire/SlideId";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { findSlide } from "../../slides/model";
  import { SlideImages } from "../../slides/pages";
  import { FittedPages } from "../../slides/fittedPages.svelte";
  import { pictureWidth } from "../../slides/width";
  import { clicksOf } from "../../slides/present";
  import { afterSorterClick, chosenSlides } from "../../slides/selection";
  import { gapAt, movesAnything, moveTarget, sectionsOf, type Section } from "../../slides/sorter";
  import { numbersOf, slidesIn } from "../../slides/editions";
  import { DRAFT, TALK } from "../../document/editions.svelte";
  import { markOf } from "../../slides/editions";
  import { say } from "../../words/words";
  import SlideMenu from "./SlideMenu.svelte";
  import Icon from "../../icons/Icon.svelte";

  interface Props {
    presentation: OpenPresentation;
    /** Adds a slide after the one shown (the app's command, with its layout). */
    onadd: () => void;
    /** The app's commands, for the menu of a slide; no menu without. */
    commands?: Registry;
    /** The commands of a slide's menu, in order. */
    menuItems?: CommandId[];
    /** Adds a slide after the one shown, with a layout (the menu's last part). */
    onaddWith?: (layout: string) => void;
  }
  let { presentation, onadd, commands, menuItems = [], onaddWith = () => {} }: Props =
    $props();
  provideUnsent(() => presentation.unsent);
  const kept = keptFields();
  /** The slides of the edition seen, when one is (View, Edition): the others are pale. */
  const seen = $derived.by(() => {
    const { model, seen } = presentation;
    return model && seen !== null ? new Set(slidesIn(model, seen)) : null;
  });
  const numbers = $derived(numbersOf(presentation.model));

  /** The sections, by the slide that starts them, and those folded in this strip. */
  const sections = $derived(sectionsOf(presentation.model?.slides ?? []));
  let folded = $state.raw<ReadonlySet<SlideId>>(new Set());
  /** The slides of folded sections, which do not show; the one shown always does. */
  const unseen = $derived(
    new Set(sections.filter((one) => folded.has(one.first)).flatMap((one) => one.slides).filter((id) => id !== presentation.slide)),
  );

  /** Hides the slides of a section, or shows them again. */
  function fold(first: SlideId): void {
    const next = new Set(folded);
    if (!next.delete(first)) next.add(first);
    folded = next;
  }

  /** The first slide of the section whose name is being typed; `null` for none. */
  let renaming: SlideId | null = $state(null);

  /** Gives a section the name typed; an empty one changes nothing. */
  function rename(section: Section, typed: string): void {
    const name = typed.trim();
    if (renaming === null) return;
    renaming = null;
    if (name === "" || name === section.name) return;
    presentation.select({ type: "Slides", value: [section.first] });
    presentation.run({ type: "ChangeSlides", value: { type: "Section", value: name } });
  }

  /** The menu open: of which slide, and where. */
  let menu: { slide: SlideId; x: number; y: number } | null = $state(null);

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
  const thumbnails = new FittedPages((slide, width) => presentation.pageFor(slide, width));
  /** How wide a slide is in the list, in pixels; 0 until it is laid out. */
  let shown = $state(0);

  let list: HTMLOListElement | undefined = $state();
  // The slide shown stays in view in the strip, whoever went to it: the arrows on the canvas, a
  // new slide, a search. The nearest scroll that shows it: a click on a thumbnail moves nothing.
  $effect(() => {
    void presentation.slides;
    if (presentation.slide === null) return;
    list?.querySelector(`[data-slide-item="${presentation.slide}"]`)?.scrollIntoView({ block: "nearest" });
  });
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
    // Among the thumbnails that show; a drop after the last goes at the end.
    const shown = presentation.slides.flatMap((id, rank) => (unseen.has(id) ? [] : [rank]));
    gap = shown[gapAt(middles(), event.clientY)] ?? presentation.slides.length;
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
    // The field of a name has its own keys.
    if (event.target instanceof HTMLInputElement) return;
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
      {@const known = findSlide(presentation.model, slide)}
      {@const only = known?.attrs.only ?? []}
      {@const clicks = known ? clicksOf(known) : 0}
      {@const mark = markOf(only)}
      {@const section = sections.find((one) => one.first === slide)}
      {#if gap === rank}<li class="drop" aria-hidden="true"></li>{/if}
      {#if section}
        {@const closed = folded.has(slide)}
        <li class="section" data-section={section.name}>
          <button
            type="button"
            class="fold"
            data-section-fold
            aria-expanded={!closed}
            aria-label={say(closed ? "sorter.unfold" : "sorter.fold", { name: section.name })}
            onclick={() => fold(slide)}><Icon name={closed ? "folded" : "unfolded"} size={14} /></button
          >
          {#if renaming === slide}
            <!-- svelte-ignore a11y_autofocus -->
            <input
              autofocus
              data-section-name
              aria-label={say("sorter.renameSection")}
              {@attach kept(() => section.name, (typed) => rename(section, typed))}
              onblur={() => (renaming = null)}
              onkeydown={(event) => {
                // The keys of the window (saving) are not the field's.
                if (!event.ctrlKey && !event.metaKey) event.stopPropagation();
                if (event.key === "Enter") event.currentTarget.blur();
                else if (event.key === "Escape") {
                  // What was typed is given up: nothing is left to send.
                  event.currentTarget.value = section.name;
                  event.currentTarget.dispatchEvent(new Event("input", { bubbles: true }));
                  renaming = null;
                }
              }}
            />
          {:else}
            <button
              type="button"
              class="name"
              data-section-choose
              data-tip={`${section.name}\n${say("sorter.chooseSection")}`}
              onclick={() => {
                presentation.select({ type: "Slides", value: section.slides });
                list?.focus({ preventScroll: true });
              }}
              ondblclick={() => (renaming = slide)}>{section.name}</button
            >
          {/if}
          {#if closed}<small data-tip={say("sorter.folded", { count: section.slides.length })}>{section.slides.length}</small>{/if}
        </li>
      {/if}
      {#if !unseen.has(slide)}
        <li
          data-slide-item={slide}
          class:shown={presentation.slide === slide}
          class:chosen={chosen.includes(slide)}
          class:draft={only.join() === DRAFT}
          class:out={seen !== null && !seen.has(slide)}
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
          <div class="thumb" bind:clientWidth={shown} style:aspect-ratio="{presentation.size.width} / {presentation.size.height}">
            {#if page}<img src={images.of(slide, thumbnails.of(slide, page, pictureWidth(shown)))} alt="" draggable="false" />{/if}
          </div>
          {#if mark}
            <!-- One of the handout that is not in the talk has its number there: none is beside the thumbnail. -->
            {@const handout = only.includes(TALK) ? null : numbers.get(slide)?.handout}
            <span class="mark" data-only-mark={only.join(" ")} data-tip={mark.tip} aria-label={mark.tip}
              >{mark.sign}{handout ? ` ${handout}` : ""}</span
            >
          {/if}
          {#if clicks > 0}
            {@const words = say("sorter.builds", { count: clicks })}
            <span class="star" data-builds-mark={clicks} data-tip={words} aria-label={words}><Icon name="builds" size={12} /></span>
          {/if}
          {#if commands}
            <button
              type="button"
              class="more"
              data-slide-menu-button={slide}
              aria-label={say("sorter.menu", { number: rank + 1 })}
              data-tip={say("sorter.menu", { number: rank + 1 })}
              onpointerdown={(event) => event.stopPropagation()}
              onclick={(event) => {
                const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
                openMenu(slide, box.left, box.bottom);
              }}><Icon name="more" size={14} /></button
            >
          {/if}
        </li>
      {/if}
    {/each}
    {#if gap === presentation.slides.length}<li class="drop" aria-hidden="true"></li>{/if}
  </ol>
  <button type="button" class="add" data-sorter-add onclick={onadd}><Icon name="plus" size={14} />{say("sorter.add")}</button>
</section>
{#if menu && commands}
  <SlideMenu
    {commands}
    items={menuItems}
    {presentation}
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
  /* The name of a section, above its first slide. */
  li.section {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-bottom: 6px;
    font-size: var(--text-small);
  }
  .section button {
    min-height: 24px;
    padding: 0 2px;
    border: 0;
    background: none;
    color: var(--ink-soft);
  }
  .section .fold {
    width: 24px;
    min-width: 24px;
    height: 24px;
    padding: 0;
  }
  .section .name {
    display: block;
    overflow: hidden;
    padding: 0 2px;
    font-weight: 600;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--ink);
  }
  .section input {
    flex: 1;
    min-width: 0;
    padding: 1px 4px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    font: inherit;
  }
  .section small {
    margin-left: auto;
    white-space: nowrap;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .rank {
    padding: 2px 7px 0 0;
    text-align: right;
    font-size: var(--text-tiny);
    font-variant-numeric: tabular-nums;
    color: var(--ink-soft);
  }
  .thumb {
    background: var(--paper);
    border-radius: 2px;
    box-shadow: 0 0 0 1px var(--line-button);
    overflow: hidden;
  }
  li.chosen .thumb {
    box-shadow: 0 0 0 3px var(--accent-soft);
  }
  li.shown .thumb {
    box-shadow: 0 0 0 2px var(--panel), 0 0 0 4px var(--accent);
  }
  li.draft .thumb,
  li.out .thumb {
    opacity: 0.4;
  }
  /* The mark of what a slide is only in, on the thumbnail's bottom left corner. */
  .mark {
    position: absolute;
    left: 26px;
    bottom: 4px;
    min-width: 14px;
    padding: 0 4px;
    border-radius: var(--radius-small);
    font-size: var(--text-tiny);
    font-weight: 600;
    line-height: 16px;
    text-align: center;
    max-width: 60%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    background: var(--surface);
    color: var(--ink);
    box-shadow: 0 0 0 1px var(--line-button);
  }
  /* The star of a slide with builds, on the bottom right corner. */
  .star {
    position: absolute;
    right: 4px;
    bottom: 4px;
    padding: 2px;
    border-radius: var(--radius-small);
    background: var(--surface);
    color: var(--ink-soft);
    box-shadow: 0 0 0 1px var(--line-button);
  }
  /* The button of a slide's menu, over the thumbnail's corner, seen on hover. */
  .more {
    position: absolute;
    top: 4px;
    right: 4px;
    min-height: 20px;
    padding: 0 4px;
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
    min-height: 28px;
  }
  li.shown .rank {
    color: var(--accent);
    font-weight: 600;
  }
</style>
