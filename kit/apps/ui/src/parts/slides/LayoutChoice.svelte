<!--
  The layout of the slide, in its panel: a button with its name, which opens the layouts of the
  presentation as pictures to choose from. The keys are those of a list: the arrows, the first
  letters of a name, Enter, Escape.
-->
<script lang="ts">
  import { tick } from "svelte";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { columnsOf, gridStep } from "../../slides/grid";
  import { layoutChoices, layoutName } from "../../slides/model";
  import { menuAt } from "../../slides/sorter";
  import { say } from "../../words/words";
  import LayoutTile from "./LayoutTile.svelte";

  interface Props {
    presentation: OpenPresentation;
    /** The layout the slide uses, by name; `null` for none. */
    layout: string | null;
    /** Makes the slide use another. */
    onchoose: (layout: string | null) => void;
  }
  let { presentation, layout, onchoose }: Props = $props();

  /** The layouts, and no layout last. */
  const choices = $derived<(string | null)[]>([...layoutChoices(presentation.model, layout), null]);
  /** What a choice is called: a theme used as a layout is said to be one. */
  function nameOf(choice: string | null): string {
    if (choice === null) return say("inspect.noLayout");
    const isTheme = presentation.model?.themes.some((theme) => theme.name === choice) ?? false;
    return isTheme ? say("inspect.themeAsLayout", { name: choice }) : layoutName(choice);
  }

  let open = $state(false);
  let button: HTMLButtonElement | undefined = $state();
  let box: HTMLDivElement | undefined = $state();
  let place = $state({ x: 0, y: 0 });

  $effect(() => {
    if (open) presentation.layoutPictures.look(presentation.model);
  });

  const tiles = () => [...(box?.querySelectorAll<HTMLElement>("[role=option]") ?? [])];

  async function show(): Promise<void> {
    open = true;
    await tick();
    if (!box || !button) return;
    const [from, size] = [button.getBoundingClientRect(), { width: box.offsetWidth, height: box.offsetHeight }];
    place = menuAt(from.right - size.width, from.bottom + 4, size, { width: innerWidth, height: innerHeight });
    tiles()[Math.max(0, choices.indexOf(layout))]?.focus();
  }

  function close(): void {
    open = false;
    button?.focus();
  }

  function choose(choice: string | null): void {
    close();
    if (choice !== layout) onchoose(choice);
  }

  function keyDown(event: KeyboardEvent): void {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    // Nothing typed here reaches the shortcuts of the window.
    event.stopPropagation();
    const all = tiles();
    const at = all.indexOf(document.activeElement as HTMLElement);
    let to = gridStep(event.key, at, all.length, columnsOf(all));
    if (event.key === "Home") to = 0;
    else if (event.key === "End") to = all.length - 1;
    else if (event.key.length === 1 && event.key !== " ") {
      const starts = (rank: number) => nameOf(choices[rank]!).toLowerCase().startsWith(event.key.toLowerCase());
      to = all.map((_, by) => (at + 1 + by) % all.length).find(starts) ?? null;
    }
    if (to !== null) all[to]?.focus();
    else if (event.key === "Escape" || event.key === "Tab") close();
    // Enter and the space press the tile, as any button.
    else return;
    event.preventDefault();
  }
</script>

<svelte:window
  onpointerdown={(event) => {
    const target = event.target as Node;
    if (open && !box?.contains(target) && !button?.contains(target)) open = false;
  }}
/>

<div class="field">
  <span id="slide-layout-label">{say("inspect.layout")}</span>
  <button
    bind:this={button}
    id="slide-layout"
    type="button"
    class="current"
    data-field="layout"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-labelledby="slide-layout-label slide-layout"
    onclick={() => (open ? close() : void show())}>{nameOf(layout)}</button
  >
</div>
{#if open}
  <div
    bind:this={box}
    class="menu-box choices"
    role="listbox"
    tabindex="-1"
    aria-labelledby="slide-layout-label"
    data-layout-choices
    style:left="{place.x}px"
    style:top="{place.y}px"
    onkeydown={keyDown}
  >
    {#each choices as choice (choice)}
      <button
        type="button"
        class="tile"
        role="option"
        aria-selected={choice === layout}
        tabindex="-1"
        data-layout-choice={choice ?? ""}
        onclick={() => choose(choice)}
      >
        <LayoutTile name={nameOf(choice)} picture={choice === null ? null : presentation.layoutPictures.address(choice)} size={presentation.size} />
      </button>
    {/each}
  </div>
{/if}

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .field > span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .current {
    justify-content: flex-start;
    border-color: var(--line-strong);
    background: var(--chevron) right 8px center / 14px no-repeat, var(--field);
    text-align: left;
  }
  .choices {
    position: fixed;
    z-index: 20;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
    width: min(470px, 100vw);
    max-height: 100vh;
    overflow-y: auto;
  }
  .tile {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 4px;
    min-width: 0;
    padding: 6px;
    text-align: left;
  }
  .tile[aria-selected="true"] {
    box-shadow: 0 0 0 2px var(--accent);
  }
</style>
