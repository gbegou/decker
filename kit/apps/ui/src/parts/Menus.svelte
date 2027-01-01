<!--
  The menu bar: File, Edit, Insert, View. Every command of the app is in one of the
  menus, with its shortcut.

  The app gives the menus as a list: a title, then the ids of its commands, with "|"
  for a line between groups. Names, shortcuts and whether a command can be done now
  come from the command registry.
-->
<script lang="ts">
  import { tick } from "svelte";
  import type { CommandId, Registry } from "../commands/registry";
  import { onMac, shownShortcut } from "../commands/shortcut";
  import type { Words } from "../words/en";
  import { say } from "../words/words";
  import { scrolls } from "./scrolls";
  import Icon from "../icons/Icon.svelte";

  /** One menu of the bar. */
  export interface Menu {
    /** Its title, as a name of the words table. */
    title: keyof Words;
    items: (CommandId | "|")[];
    /** What a command is called in this menu, when its usual name would repeat the title. */
    names?: Partial<Record<CommandId, keyof Words>>;
    /** An entry made from what the window knows now, shown under a command: the templates under New document. */
    under?: Partial<Record<CommandId, () => MenuEntry | null>>;
    /**
     * Entries that are not commands of the registry but come from what the window knows
     * now (the macros found): shown after a line under `items`. Asked each time the menu opens.
     */
    more?: () => MenuEntry[];
    /** Called when the menu opens, so what `more` lists can be asked again. */
    onopen?: () => void;
  }

  /** An entry of a menu made from the window's data, not from a command of the registry. */
  export interface MenuEntry {
    /** What the entry says. */
    name: string;
    /** The longer help, shown when the pointer rests on it. */
    help?: string;
    /** A small note after the name (where a macro lives). */
    note?: string;
    /** Whether it can be chosen now. */
    enabled?: boolean;
    /** What choosing it does; a submenu has `entries` instead. */
    run?: () => void;
    /** The entries of a submenu, which opens under its name: beside it, it would leave the window. */
    entries?: MenuEntry[];
  }

  interface Props {
    commands: Registry;
    menus: Menu[];
    /** Called after a command ran or the menus closed: the keyboard goes back. */
    onclose?: () => void;
  }
  let { commands, menus, onclose }: Props = $props();

  const mac = onMac();
  /** The rank of the menu that is open, `null` when none is. */
  let open: number | null = $state(null);

  /** The name of the submenu that is open. */
  let submenu: string | null = $state(null);

  function close(): void {
    submenu = null;
    if (open === null) return;
    open = null;
    onclose?.();
  }

  /** Runs an entry made from the window's data. */
  function runEntry(entry: MenuEntry): void {
    close();
    entry.run?.();
  }

  let bar: HTMLElement | undefined = $state();

  /** Moves the menu left by what of it would be past the right edge of a small window. */
  function inWindow(list: HTMLElement): void {
    const past = list.getBoundingClientRect().right + 4 - document.documentElement.clientWidth;
    if (past > 0) list.style.left = `${-past}px`;
  }

  /** Gives the keyboard to a title of the bar, or, when its menu is open, to its first entry. */
  function focusOn(rank: number): void {
    const menu = bar?.children[rank];
    const entry = open === rank ? menu?.querySelector<HTMLElement>(ENTRIES) : null;
    (entry ?? menu?.querySelector<HTMLElement>(".title"))?.focus();
  }
  const ENTRIES = ".list button:not(:disabled)";

  function show(rank: number): void {
    open = rank;
    submenu = null;
    menus[rank]?.onopen?.();
    void tick().then(() => focusOn(rank));
  }

  /**
   * The keys of a menu bar: left and right go to the next menu, down opens it, up and down go
   * through its entries. Enter is a click on the entry: the browser does it. The keys are
   * stopped here, so that the pages do not move.
   */
  function keyInBar(event: KeyboardEvent): void {
    const rank = [...(bar?.children ?? [])].findIndex((menu) => menu.contains(event.target as Node));
    if (rank < 0) return;
    const entries = [...bar!.children[rank]!.querySelectorAll<HTMLElement>(ENTRIES)];
    const at = entries.indexOf(event.target as HTMLElement);
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    // Right opens the submenu the keyboard is on, and left closes it.
    const own = (event.target as HTMLElement).dataset.submenu;
    if (own !== undefined && (event.key === "ArrowRight" ? submenu !== own : event.key === "ArrowLeft" && submenu === own)) {
      submenu = submenu === own ? null : own;
    } else if (step !== undefined) {
      const next = (rank + step + menus.length) % menus.length;
      if (open === null) focusOn(next);
      else show(next);
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (open !== rank) show(rank);
      else entries.at((at + (event.key === "ArrowDown" ? 1 : at < 0 ? 0 : -1)) % entries.length)?.focus();
    } else if (event.key === "Home" || event.key === "End") {
      entries.at(event.key === "Home" ? 0 : -1)?.focus();
    } else if (event.key === "Escape") {
      if (open === null) onclose?.();
      else close();
    } else return;
    event.preventDefault();
    event.stopPropagation();
  }

  function run(id: CommandId): void {
    close();
    commands.choose(id);
  }
</script>

<!-- A click anywhere else, or Escape, closes the open menu. -->
<svelte:window
  onmousedown={(event) => {
    if (open !== null && !(event.target as HTMLElement).closest(".menus")) close();
  }}
  onkeydowncapture={(event) => {
    // Before the slide or the text hears it: opened with the mouse, the menu leaves the keyboard
    // there, and Escape would let go of what is selected under it.
    if (event.key !== "Escape" || open === null) return;
    event.preventDefault();
    event.stopPropagation();
    close();
  }}
  onkeydown={(event) => {
    // F10, as everywhere: the keyboard goes to the menus.
    if (event.key === "F10" && !event.shiftKey && !event.defaultPrevented) {
      event.preventDefault();
      focusOn(0);
    }
  }}
/>

{#snippet chosen(entry: MenuEntry)}
  <button
    type="button"
    role="menuitem"
    data-menu-entry={entry.name}
    data-tip={entry.help}
    disabled={entry.enabled === false}
    onmousedown={(event) => event.preventDefault()}
    onclick={() => runEntry(entry)}
  >
    <span class="mark"></span>
    <span class="name">{entry.name}</span>
    {#if entry.note}<kbd>{entry.note}</kbd>{/if}
  </button>
{/snippet}

<!-- An entry made from the window's data, or a submenu of them. -->
{#snippet given(entry: MenuEntry)}
  {#if entry.entries}
    <button
      type="button"
      role="menuitem"
      aria-haspopup="menu"
      aria-expanded={submenu === entry.name}
      data-submenu={entry.name}
      data-tip={entry.help}
      onmousedown={(event) => event.preventDefault()}
      onclick={() => (submenu = submenu === entry.name ? null : entry.name)}
    >
      <span class="mark"></span>
      <span class="name">{entry.name}</span>
      <kbd aria-hidden="true">{submenu === entry.name ? "▾" : "▸"}</kbd>
    </button>
    {#if submenu === entry.name}
      <div class="submenu" role="group" aria-label={entry.name}>
        {#each entry.entries as inner}{@render chosen(inner)}{/each}
      </div>
    {/if}
  {:else}
    {@render chosen(entry)}
  {/if}
{/snippet}

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div class="menus" role="menubar" bind:this={bar} onkeydown={keyInBar}>
  {#each menus as menu, rank}
    <div class="menu">
      <!-- Once a menu is open, moving over another title opens that one, as menus do. -->
      <button
        type="button"
        role="menuitem"
        class="title"
        class:open={open === rank}
        aria-haspopup="menu"
        aria-expanded={open === rank}
        onmousedown={(event) => event.preventDefault()}
        onclick={(event) => {
          if (open === rank) close();
          else {
            // From the keyboard (a click without a pointer), its first entry takes the keyboard.
            if (event.detail === 0) return show(rank);
            open = rank;
            menu.onopen?.();
          }
        }}
        onmouseenter={() => {
          if (open !== null) open = rank;
        }}
      >
        {say(menu.title)}
      </button>
      {#if open === rank}
        <div class="list menu-box" use:scrolls use:inWindow role="menu" aria-label={say(menu.title)}>
          {#each menu.items as item}
            {#if item === "|"}
              <hr />
            {:else}
              {@const command = commands.get(item)}
              <button
                type="button"
                role={command.active ? "menuitemcheckbox" : "menuitem"}
                aria-checked={command.active?.()}
                data-menu-command={item}
                data-tip={commands.explanation(item)}
                disabled={command.enabled?.() === false}
                onmousedown={(event) => event.preventDefault()}
                onclick={() => run(item)}
              >
                <span class="mark">{#if command.active?.()}<Icon name="check" />{/if}</span>
                <span class="name">{menu.names?.[item] ? say(menu.names[item]) : commands.name(item)}</span>
                {#if command.shortcut}<kbd>{shownShortcut(command.shortcut, mac)}</kbd>{/if}
              </button>
              {@const under = menu.under?.[item]?.()}
              {#if under}{@render given(under)}{/if}
            {/if}
          {/each}
          {#if menu.more}
            {@const entries = menu.more()}
            {#if entries.length > 0}<hr />{/if}
            {#each entries as entry}
              {@render given(entry)}
            {/each}
          {/if}
        </div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .menus {
    display: flex;
    padding: 3px 6px 0;
    background: var(--panel);
  }
  .menu {
    position: relative;
  }
  .title {
    min-height: 26px;
    padding: 2px 10px;
    border-color: transparent;
    background-color: transparent;
    white-space: nowrap;
  }
  .title.open {
    background-color: var(--accent-soft);
  }
  .submenu {
    padding-left: 14px;
  }
  .list {
    position: absolute;
    left: 0;
    top: calc(100% + 2px);
    z-index: 25;
    min-width: 260px;
    max-height: calc(100vh - 40px);
    overflow-y: auto;
  }
</style>
