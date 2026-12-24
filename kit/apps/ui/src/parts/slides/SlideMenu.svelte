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
  import Icon from "../../icons/Icon.svelte";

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
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && menu) {
      // The arrows go from one line to the next, round at the ends, as in every menu.
      const lines = [...menu.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
      const at = lines.indexOf(document.activeElement as HTMLButtonElement);
      lines[(at + step + lines.length) % lines.length]?.focus();
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    onclose();
  }
</script>

<svelte:window onpointerdown={pressedOutside} />

<div
  bind:this={menu}
  class="menu menu-box"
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
      data-tip={commands.explanation(id)}
      disabled={!(command.enabled?.() ?? true)}
      onclick={() => chose(() => commands.choose(id))}
    >
      <span class="mark" aria-hidden="true">{#if command.active?.()}<Icon name="check" />{/if}</span>{commands.name(id)}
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
        data-tip={commands.explanation(id)}
        disabled={!(command.enabled?.() ?? true)}
        onclick={() => chose(() => commands.choose(id))}
      >
        <span class="mark" aria-hidden="true">{#if command.active?.()}<Icon name="check" />{/if}</span>{commands.name(id)}
      </button>
    {/each}
  {/if}
  {#if layouts.length > 0}
    <div class="heading" role="presentation">{say("sorter.newWith")}</div>
    {#each layouts as layout (layout)}
      <button type="button" role="menuitem" data-new-slide-layout={layout} onclick={() => chose(() => onlayout(layout))}>
        <span class="mark" aria-hidden="true"></span>{layout}
      </button>
    {/each}
  {/if}
</div>

<style>
  .menu {
    position: fixed;
    z-index: 20;
    min-width: 220px;
    outline: none;
  }
  .heading {
    margin: 6px 4px 2px;
    padding: 8px 6px 0;
    border-top: 1px solid var(--line);
    font-size: var(--text-small);
    color: var(--ink-soft);
  }
</style>
