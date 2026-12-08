<!--
  A row of buttons, one per command.

  The app says which commands, by their ids, with "|" for a gap between groups. The
  name, the help and the shortcut of each button come from the command registry.
-->
<script lang="ts">
  import type { CommandId, Registry } from "../commands/registry";
  import { onMac, shownShortcut } from "../commands/shortcut";

  interface Props {
    commands: Registry;
    /** The commands to show, in order; "|" leaves a gap. */
    items: (CommandId | "|")[];
    /** A short sign shown instead of the name, for some commands: B for bold. */
    signs?: Partial<Record<CommandId, string>>;
  }
  let { commands, items, signs = {} }: Props = $props();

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
      <!-- `onmousedown` is stopped so that a click on a button does not take the
           keyboard away from the document. -->
      <button
        type="button"
        data-command={item}
        class:sign={signs[item] !== undefined}
        class:active={command.active?.() ?? false}
        aria-pressed={command.active ? command.active() : undefined}
        aria-label={commands.name(item)}
        title={tip(item)}
        disabled={command.enabled?.() === false}
        onmousedown={(event) => event.preventDefault()}
        onclick={() => command.run()}
      >
        {signs[item] ?? commands.name(item)}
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
    gap: 2px;
  }
  .gap {
    width: 1px;
    height: 18px;
    margin: 0 6px;
    background: var(--line);
  }
  button {
    min-width: 28px;
    height: 28px;
    padding: 0 8px;
    border: 0;
    border-radius: var(--radius);
    background: none;
    cursor: pointer;
    white-space: nowrap;
  }
  button.sign {
    padding: 0;
    font-size: 14px;
    font-family: Georgia, "Times New Roman", serif;
  }
  button:hover:not(:disabled) {
    background: var(--hover);
  }
  button.active {
    background: var(--accent-soft);
    color: var(--accent);
  }
  button:disabled {
    opacity: 0.4;
    cursor: default;
  }
</style>
