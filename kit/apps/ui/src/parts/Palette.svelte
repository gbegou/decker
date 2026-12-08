<!--
  The command palette: a box where the person types a few letters of what they want
  to do, and picks the command with Enter. Every command of the app is in it, with
  its shortcut, so it is also where shortcuts are learned.
-->
<script lang="ts">
  import { tick } from "svelte";
  import type { Command, Registry } from "../commands/registry";
  import { matching } from "../commands/search";
  import { onMac, shownShortcut } from "../commands/shortcut";
  import { say } from "../words/words";

  interface Props {
    commands: Registry;
    /** Called when the palette closes, with or without a command run. */
    onclose: () => void;
  }
  let { commands, onclose }: Props = $props();

  const mac = onMac();
  let typed = $state("");
  /** The rank of the highlighted command in the list. */
  let chosen = $state(0);
  let field: HTMLInputElement | undefined = $state();

  /** The commands that can be run now, with their names. The palette lives for one
      question: what can be run is looked up once, when it opens. */
  // svelte-ignore state_referenced_locally
  const all = commands
    .all()
    .filter((command) => command.enabled?.() !== false)
    .map((command) => ({ command, name: commands.name(command.id) }));
  const found = $derived(matching(all, typed));

  // The box takes the keyboard as soon as it shows.
  $effect(() => field?.focus());

  async function run(command: Command): Promise<void> {
    onclose();
    // The command runs once the palette is gone and the document has the keyboard
    // again: `tick` waits for the window to be drawn anew.
    await tick();
    command.run();
  }

  function keyDown(event: KeyboardEvent): void {
    if (event.key === "Escape") onclose();
    else if (event.key === "ArrowDown") chosen = Math.min(chosen + 1, found.length - 1);
    else if (event.key === "ArrowUp") chosen = Math.max(chosen - 1, 0);
    else if (event.key === "Enter") {
      const entry = found[chosen];
      if (entry) void run(entry.command);
    } else return;
    event.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onclick={onclose}>
  <div class="palette" role="dialog" tabindex="-1" aria-label={say("palette.title")} onclick={(event) => event.stopPropagation()}>
    <input
      bind:this={field}
      bind:value={typed}
      placeholder={say("palette.hint")}
      aria-label={say("palette.hint")}
      oninput={() => (chosen = 0)}
      onkeydown={keyDown}
    />
    <ul role="listbox">
      {#each found as { command, name }, rank (command.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          role="option"
          aria-selected={rank === chosen}
          class:chosen={rank === chosen}
          onmousemove={() => (chosen = rank)}
          onclick={() => run(command)}
        >
          <span>{name}</span>
          {#if command.shortcut}<kbd>{shownShortcut(command.shortcut, mac)}</kbd>{/if}
        </li>
      {:else}
        <li class="none">{say("palette.none")}</li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: 10;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 12vh;
    background: rgba(0, 0, 0, 0.15);
  }
  .palette {
    width: min(520px, 90vw);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.25);
    overflow: hidden;
  }
  input {
    width: 100%;
    box-sizing: border-box;
    padding: 12px 14px;
    border: 0;
    border-bottom: 1px solid var(--line);
    outline: none;
    background: none;
    font: inherit;
    font-size: 15px;
    color: var(--ink);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 4px;
    max-height: 50vh;
    overflow: auto;
  }
  li {
    display: flex;
    justify-content: space-between;
    padding: 6px 10px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  li.chosen {
    background: var(--accent-soft);
  }
  li.none {
    color: var(--ink-soft);
    cursor: default;
  }
  kbd {
    font: inherit;
    font-size: 12px;
    color: var(--ink-soft);
  }
</style>
