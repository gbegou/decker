<!--
  The menu of a slide in the sorter, opened by a right click on its thumbnail or by its
  "⋯" button: the commands given (duplicate, draft, delete…, from the app's registry),
  then the visibilities to choose from (the talk, the handout…), then a new slide after
  it with each layout of the presentation.

  It closes when one is chosen, on Escape, or on a press outside it.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { CommandId, Registry } from "../../commands/registry";
  import { menuAt } from "../../slides/sorter";
  import { say } from "../../words/words";

  interface Props {
    commands: Registry;
    /** The commands of the menu, in order. */
    items: CommandId[];
    /** The commands that set the visibility, under their heading; none when empty. */
    visibility?: CommandId[];
    /** The names of the layouts a new slide can take. */
    layouts: string[];
    /** Where it was asked for, on the screen. */
    at: { x: number; y: number };
    /** The number of the slide, for the name of the menu. */
    number: number;
    /** Adds a slide after the one shown, with a layout. */
    onlayout: (layout: string) => void;
    /** Closes the menu. */
    onclose: () => void;
  }
  let { commands, items, visibility = [], layouts, at, number, onlayout, onclose }: Props = $props();

  let menu: HTMLDivElement | undefined = $state();
  let place = $state({ x: 0, y: 0 });
  $effect(() => {
    const size = { width: menu?.offsetWidth ?? 0, height: menu?.offsetHeight ?? 0 };
    place = menuAt(at.x, at.y, size, { width: window.innerWidth, height: window.innerHeight });
  });
  onMount(() => menu?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus());

  function chose(run: () => void): void {
    onclose();
    run();
  }

  function pressedOutside(event: PointerEvent): void {
    if (menu && !menu.contains(event.target as Node)) onclose();
  }

  function keyDown(event: KeyboardEvent): void {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    onclose();
  }
</script>

<svelte:window onpointerdown={pressedOutside} />

<div
  bind:this={menu}
  class="menu"
  role="menu"
  tabindex="-1"
  aria-label={say("sorter.menu", { number })}
  data-slide-menu
  style:left="{place.x}px"
  style:top="{place.y}px"
  onkeydown={keyDown}
>
  {#each items as id (id)}
    {@const command = commands.get(id)}
    <button
      type="button"
      role="menuitemcheckbox"
      aria-checked={command.active?.() ?? false}
      data-command={id}
      title={commands.help(id)}
      disabled={!(command.enabled?.() ?? true)}
      onclick={() => chose(command.run)}
    >
      <span class="check" aria-hidden="true">{command.active?.() ? "✓" : ""}</span>{commands.name(id)}
    </button>
  {/each}
  {#if visibility.length > 0}
    <div class="heading" role="presentation">{say("inspect.visibility")}</div>
    {#each visibility as id (id)}
      {@const command = commands.get(id)}
      <button
        type="button"
        role="menuitemradio"
        aria-checked={command.active?.() ?? false}
        data-command={id}
        title={commands.help(id)}
        disabled={!(command.enabled?.() ?? true)}
        onclick={() => chose(command.run)}
      >
        <span class="check" aria-hidden="true">{command.active?.() ? "•" : ""}</span>{commands.name(id)}
      </button>
    {/each}
  {/if}
  {#if layouts.length > 0}
    <div class="heading" role="presentation">{say("sorter.newWith")}</div>
    {#each layouts as layout (layout)}
      <button type="button" role="menuitem" data-new-slide-layout={layout} onclick={() => chose(() => onlayout(layout))}>
        <span class="check" aria-hidden="true"></span>{layout}
      </button>
    {/each}
  {/if}
</div>

<style>
  .menu {
    position: fixed;
    z-index: 20;
    min-width: 200px;
    padding: 4px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    box-shadow: 0 6px 20px var(--hover);
    display: flex;
    flex-direction: column;
  }
  button {
    display: flex;
    align-items: center;
    padding: 5px 10px 5px 4px;
    border: none;
    border-radius: 4px;
    background: none;
    text-align: left;
    cursor: pointer;
  }
  button:hover:not(:disabled),
  button:focus-visible {
    background: var(--hover);
    outline: none;
  }
  button:disabled {
    color: var(--ink-soft);
    cursor: default;
  }
  .check {
    width: 18px;
    text-align: center;
  }
  .heading {
    margin: 6px 4px 2px;
    padding-top: 6px;
    border-top: 1px solid var(--line);
    font-size: 11px;
    color: var(--ink-soft);
  }
</style>
