<!--
  A row of buttons, one per command.

  The app says which commands, by their ids, with "|" for a gap between groups. The
  name, the help and the shortcut of each button come from the command registry, its icon
  from `icons/commands.ts`. A command without an icon shows its name.
-->
<script lang="ts">
  import type { CommandId, Registry } from "../commands/registry";
  import { onMac, shownShortcut } from "../commands/shortcut";
  import { COMMAND_ICONS } from "../icons/commands";
  import Icon from "../icons/Icon.svelte";

  interface Props {
    commands: Registry;
    /** The commands to show, in order; "|" leaves a gap. */
    items: (CommandId | "|")[];
    /** The commands shown by their name beside their icon: the few that matter most. */
    named?: CommandId[];
  }
  let { commands, items, named = [] }: Props = $props();

  const mac = onMac();

  /** What the person reads when the mouse rests on a button. */
  function tip(id: CommandId): string {
    const shortcut = commands.get(id).shortcut;
    return commands.help(id) + (shortcut ? ` (${shownShortcut(shortcut, mac)})` : "");
  }
</script>

<div class="toolbar" role="toolbar">
  {#each items as item}
    {#if item === "|"}
      <span class="gap"></span>
    {:else}
      {@const command = commands.get(item)}
      {@const icon = COMMAND_ICONS[item]}
      {@const worded = !icon || named.includes(item)}
      <!-- `onmousedown` is stopped so that a click on a button does not take the
           keyboard away from the document. -->
      <button
        type="button"
        data-command={item}
        class:worded
        class:active={command.active?.() ?? false}
        aria-pressed={command.active ? command.active() : undefined}
        aria-label={commands.name(item)}
        title={tip(item)}
        disabled={command.enabled?.() === false}
        onmousedown={(event) => event.preventDefault()}
        onclick={() => command.run()}
      >
        {#if icon}<Icon name={icon} />{/if}
        {#if worded}<span>{commands.name(item)}</span>{/if}
      </button>
    {/if}
  {/each}
</div>

<style>
  /* The toolbar has no background of its own: the app puts one or several of them,
     and other controls, in a bar it styles. */
  .toolbar {
    display: flex;
    align-items: center;
    /* On a narrow window the last buttons go to a second line, not out of reach. */
    flex-wrap: wrap;
    gap: 1px;
  }
  .gap {
    width: 1px;
    height: 16px;
    margin: 0 6px;
    background: var(--line);
  }
  button {
    width: 28px;
    min-height: var(--control);
    padding: 0;
    border-color: transparent;
    background-color: transparent;
    white-space: nowrap;
  }
  button.worded {
    width: auto;
    padding: 0 8px;
  }
  button.active {
    background-color: var(--accent-soft);
    color: var(--accent);
  }
  button:disabled {
    opacity: 0.4;
  }
</style>
