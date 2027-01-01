<!--
  The slides of another presentation, as small pictures to choose from.

  A click (or Space) chooses a slide or takes it out, Shift chooses every slide in between,
  Control+A them all; the arrows go from one to the next; Enter brings the slides chosen in,
  Escape closes. Under them, whether the slides take the formatting of this presentation or keep
  theirs.
-->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { SlideImages } from "../../slides/pages";
  import { chosenAfter } from "../../slides/reuse.svelte";
  import type { BroughtFormatting } from "../../wire/BroughtFormatting";
  import type { SlidesOverview } from "../../wire/SlidesOverview";
  import { say } from "../../words/words";
  import { keepTab } from "../dialog";
  import Icon from "../../icons/Icon.svelte";

  interface Props {
    /** The other presentation's slides. */
    overview: SlidesOverview;
    /** The name of the other presentation. */
    name: string;
    /** Brings the slides of these ranks in. */
    onbring: (slides: number[], formatting: BroughtFormatting) => void;
    /** Closes the box without bringing anything. */
    onclose: () => void;
  }
  let { overview, name, onbring, onclose }: Props = $props();

  const images = new SlideImages();
  onDestroy(() => images.clear());

  let chosen = $state.raw<ReadonlySet<number>>(new Set());
  let formatting = $state<BroughtFormatting>("Ours");
  /** The slide the keyboard is on, and the one pressed last, which Shift chooses from. */
  let at = $state(0);
  let last: number | null = null;
  let grid: HTMLDivElement | undefined = $state();
  onMount(() => focusOn(0));

  const LOOKS = [
    { value: "Ours", words: "picker.ours", hint: "picker.oursHint" },
    { value: "Theirs", words: "picker.theirs", hint: "picker.theirsHint" },
  ] as const;

  function focusOn(rank: number): void {
    at = Math.max(0, Math.min(overview.slides.length - 1, rank));
    grid?.querySelector<HTMLElement>(`[data-pick="${at}"]`)?.focus();
  }

  function pressed(rank: number, shift: boolean): void {
    chosen = chosenAfter(chosen, rank, shift ? last : null);
    last = rank;
    at = rank;
  }

  function bring(): void {
    if (chosen.size > 0) onbring([...chosen], formatting);
  }

  /** How many slides a row holds, as the box is laid out now. */
  function columns(): number {
    const tops = [...(grid?.children ?? [])].map((tile) => (tile as HTMLElement).offsetTop);
    return Math.max(1, tops.filter((top) => top === tops[0]).length);
  }

  /** The keys of the grid. */
  function gridKey(event: KeyboardEvent): void {
    const moves: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns(), ArrowDown: columns() };
    const move = moves[event.key];
    if (move !== undefined) focusOn(at + move);
    else if (event.key === "Enter") bring();
    else if (event.key.toLowerCase() === "a" && (event.ctrlKey || event.metaKey)) chosen = new Set(overview.slides.keys());
    else return;
    event.preventDefault();
  }

  /** Nothing typed here reaches the window's shortcuts, and Tab stays in the box; Escape closes. */
  function keyDown(event: KeyboardEvent): void {
    event.stopPropagation();
    keepTab(event.currentTarget as HTMLElement, event);
    if (event.key === "Escape") onclose();
  }
</script>

<div class="veil" role="presentation" onclick={onclose}>
  <div
    class="dialog box"
    role="dialog"
    aria-modal="true"
    aria-label={say("picker.title", { name })}
    tabindex="-1"
    data-slide-picker
    onclick={(event) => event.stopPropagation()}
    onkeydown={keyDown}
  >
    <header>
      <h2>{say("picker.title", { name })}</h2>
      <button type="button" data-pick-all onclick={() => (chosen = new Set(overview.slides.keys()))}>{say("picker.all")}</button>
      <button type="button" data-pick-none disabled={chosen.size === 0} onclick={() => (chosen = new Set())}>{say("picker.none")}</button>
    </header>
    {#if overview.slides.length === 0}
      <p class="empty">{say("picker.empty")}</p>
    {/if}
    <div class="grid" bind:this={grid} role="listbox" aria-multiselectable="true" aria-label={say("picker.slides")} tabindex="-1" onkeydown={gridKey}>
      {#each overview.slides as slide, rank}
        <button
          type="button"
          class="tile"
          class:chosen={chosen.has(rank)}
          role="option"
          aria-selected={chosen.has(rank)}
          tabindex={rank === at ? 0 : -1}
          data-pick={rank}
          data-tip={slide.title || undefined}
          onclick={(event) => pressed(rank, event.shiftKey)}
        >
          <span class="page" style:aspect-ratio={slide.page ? `${slide.page.width} / ${slide.page.height}` : "16 / 9"}>
            {#if slide.page}<img src={images.of(String(rank), slide.page)} alt="" draggable="false" />{/if}
            {#if chosen.has(rank)}<span class="tick" ><Icon name="check" size={14} /></span>{/if}
          </span>
          <span class="words"><span class="rank">{rank + 1}</span> {slide.title}</span>
        </button>
      {/each}
    </div>
    <footer>
      <fieldset>
        <legend>{say("picker.formatting")}</legend>
        {#each LOOKS as one}
          <label data-tip={say(one.hint)}>
            <input type="radio" name="formatting" value={one.value} bind:group={formatting} />
            {say(one.words)}
          </label>
        {/each}
      </fieldset>
      <p class="hint">{say(formatting === "Ours" ? "picker.oursHint" : "picker.theirsHint")}</p>
      <div class="actions">
        <button type="button" onclick={onclose}>{say("picker.cancel")}</button>
        <button type="button" class="main" data-pick-bring disabled={chosen.size === 0} onclick={bring}>
          {say("picker.bring", { count: chosen.size })}
        </button>
      </div>
    </footer>
  </div>
</div>

<style>
  .veil {
    align-items: center;
    padding-block: 24px;
  }
  .box {
    display: flex;
    flex-direction: column;
    width: min(940px, 94vw);
    max-height: 88vh;
    outline: none;
  }
  header,
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 16px;
  }
  header {
    border-bottom: 1px solid var(--line);
  }
  /* The choices on their lines, what the one chosen does under them, the buttons at the right. */
  footer {
    flex-wrap: wrap;
    gap: 6px 16px;
    border-top: 1px solid var(--line);
  }
  h2 {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .empty {
    margin: 0;
    padding: 24px 16px;
    color: var(--ink-soft);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    /* Each row as high as its slides, and the grid scrolls: left to itself, it squeezes its rows when there are many. */
    grid-auto-rows: max-content;
    gap: 14px;
    padding: 16px;
    overflow-y: auto;
    outline: none;
  }
  .tile {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 4px;
    padding: 6px;
    border: 0;
    border-radius: var(--radius);
    background-color: transparent;
    text-align: left;
  }
  .page {
    position: relative;
    display: block;
    width: 100%;
    background: var(--paper);
    border-radius: 2px;
    box-shadow: var(--shadow-page);
  }
  .chosen .page {
    box-shadow: 0 0 0 3px var(--accent);
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
  }
  .tick {
    position: absolute;
    top: 6px;
    right: 6px;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 10px;
    background: var(--accent-fill);
    color: var(--accent-ink);
  }
  .words {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--text-small);
  }
  .rank,
  .hint {
    color: var(--ink-soft);
  }
  fieldset {
    display: flex;
    flex: 1 0 100%;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 16px;
  }
  /* Beside the choices: a legend is laid out as a line of the box only when it floats. */
  legend {
    float: left;
    margin: 0;
    padding: 0;
  }
  label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .hint {
    flex: 1 1 260px;
    margin: 0;
    font-size: var(--text-small);
  }
</style>
