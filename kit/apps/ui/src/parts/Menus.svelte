<!--
  The menu bar: File, Edit, Insert, View. Every command of the app is in one of the
  menus, with its shortcut.

  The app gives the menus as a list: a title, then the ids of its commands, with "|"
  for a line between groups. Names, shortcuts and whether a command can be done now
  come from the command registry.
-->
<script lang="ts">
  import type { CommandId, Registry } from "../commands/registry";
  import { onMac, shownShortcut } from "../commands/shortcut";
  import type { Words } from "../words/en";
  import { say } from "../words/words";

  /** One menu of the bar. */
  export interface Menu {
    /** Its title, as a name of the words table. */
    title: keyof Words;
    items: (CommandId | "|")[];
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
    run: () => void;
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

  function close(): void {
    if (open === null) return;
    open = null;
    onclose?.();
  }

  /** Runs an entry made from the window's data. */
  function runEntry(entry: MenuEntry): void {
    close();
    entry.run();
  }

  function run(id: CommandId): void {
    close();
    commands.get(id).run();
  }
</script>

<!-- A click anywhere else, or Escape, closes the open menu. -->
<svelte:window
  onmousedown={(event) => {
    if (open !== null && !(event.target as HTMLElement).closest(".menus")) close();
  }}
  onkeydown={(event) => {
    if (event.key === "Escape") close();
  }}
/>

<div class="menus" role="menubar">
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
        onclick={() => {
          if (open === rank) close();
          else {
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
        <div class="list" role="menu" aria-label={say(menu.title)}>
          {#each menu.items as item}
            {#if item === "|"}
              <hr />
            {:else}
              {@const command = commands.get(item)}
              <button
                type="button"
                role="menuitem"
                data-menu-command={item}
                title={commands.help(item)}
                disabled={command.enabled?.() === false}
                onmousedown={(event) => event.preventDefault()}
                onclick={() => run(item)}
              >
                <span class="mark">{command.active?.() ? "✓" : ""}</span>
                <span class="name">{commands.name(item)}</span>
                {#if command.shortcut}<kbd>{shownShortcut(command.shortcut, mac)}</kbd>{/if}
              </button>
            {/if}
          {/each}
          {#if menu.more}
            {@const entries = menu.more()}
            {#if entries.length > 0}<hr />{/if}
            {#each entries as entry}
              <button
                type="button"
                role="menuitem"
                data-menu-entry={entry.name}
                title={entry.help}
                disabled={entry.enabled === false}
                onmousedown={(event) => event.preventDefault()}
                onclick={() => runEntry(entry)}
              >
                <span class="mark"></span>
                <span class="name">{entry.name}</span>
                {#if entry.note}<kbd>{entry.note}</kbd>{/if}
              </button>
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
    padding: 2px 6px 0;
    background: var(--panel);
  }
  .menu {
    position: relative;
  }
  button {
    border: 0;
    background: none;
    cursor: pointer;
    white-space: nowrap;
  }
  .title {
    padding: 4px 9px;
    border-radius: var(--radius);
  }
  .title:hover,
  .title.open {
    background: var(--hover);
  }
  .list {
    position: absolute;
    left: 0;
    top: 100%;
    z-index: 5;
    min-width: 230px;
    padding: 4px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
  }
  .list button {
    display: flex;
    align-items: center;
    width: 100%;
    padding: 5px 8px;
    border-radius: var(--radius);
    text-align: left;
  }
  .list button:hover:not(:disabled) {
    background: var(--accent-soft);
  }
  .list button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .mark {
    width: 16px;
    color: var(--accent);
  }
  .name {
    flex: 1;
  }
  kbd {
    margin-left: 24px;
    font: inherit;
    font-size: 12px;
    color: var(--ink-soft);
  }
  hr {
    margin: 4px 0;
    border: 0;
    border-top: 1px solid var(--line);
  }
</style>
