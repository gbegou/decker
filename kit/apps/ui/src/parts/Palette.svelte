<!--
  The command palette: a box where the person types a few letters of what they want
  to do, and picks the command with Enter. Every command of the app is in it, with
  its shortcut, so it is also where shortcuts are learned.
-->
<script lang="ts">
  import { keepTab } from "./dialog";
  import { tick } from "svelte";
  import type { Command, Registry } from "../commands/registry";
  import { OTHER_WORDS } from "../commands/otherWords";
  import { matching, otherWord } from "../commands/search";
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
    .map((command) => ({ command, name: commands.name(command.id), also: OTHER_WORDS[command.id] }));
  const found = $derived(matching(all, typed));

  // The box takes the keyboard as soon as it shows.
  $effect(() => field?.focus());

  async function run(command: Command): Promise<void> {
    onclose();
    // The command runs once the palette is gone and the document has the keyboard
    // again: `tick` waits for the window to be drawn anew.
    await tick();
    commands.choose(command.id);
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
  <div class="dialog palette" role="dialog" tabindex="-1" aria-label={say("palette.title")} onclick={(event) => event.stopPropagation()} onkeydown={(event) => keepTab(event.currentTarget as HTMLElement, event)}>
    <input
      bind:this={field}
      bind:value={typed}
      placeholder={say("palette.hint")}
      aria-label={say("palette.hint")}
      oninput={() => (chosen = 0)}
      onkeydown={keyDown}
    />
    <ul role="listbox">
      {#each found as entry, rank (entry.command.id)}
        {@const { command, name } = entry}
        {@const other = name.toLowerCase().includes(typed.trim().toLowerCase()) ? undefined : otherWord(entry, typed)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          role="option"
          aria-selected={rank === chosen}
          class:chosen={rank === chosen}
          onmousemove={() => (chosen = rank)}
          onclick={() => run(command)}
        >
          <span>{name}{#if other}<span class="other">{other}</span>{/if}</span>
          {#if command.shortcut}<kbd>{shownShortcut(command.shortcut, mac)}</kbd>{/if}
        </li>
      {:else}
        <li class="none">{say("palette.none")}</li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .palette {
    width: min(560px, 90vw);
    overflow: hidden;
  }
  input {
    width: 100%;
    padding: 13px 16px;
    border: 0;
    border-bottom: 1px solid var(--line);
    border-radius: 0;
    outline: none;
    background: none;
    font-size: var(--text-title);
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
  .other {
    margin-left: 8px;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  li.none {
    color: var(--ink-soft);
    cursor: default;
  }
</style>
