<!--
  The command palette: a box where the person types a few letters of what they want
  to do, and picks the command with Enter. Every command of the app is in it, with
  its shortcut, so it is also where shortcuts are learned. In Stage it goes to a slide too,
  by its title or its number, and in both apps it runs a macro (`places`).

  It opens at once, before the window knows what was done just before it: every key is then its
  own. What can be run is looked up again when that is known, and Enter waits until then. The places follow what is
  there: the number of a slide may change while the palette is open.
-->
<script lang="ts">
  import { keepTab } from "./dialog";
  import { onMount } from "svelte";
  import type { Registry } from "../commands/registry";
  import { FIRST_FOR, OTHER_WORDS } from "../commands/otherWords";
  import { foundBy, matching, type Named, type Place } from "../commands/search";
  import { onMac, shownShortcut } from "../commands/shortcut";
  import { say } from "../words/words";

  interface Props {
    commands: Registry;
    /** Where else to go: they are listed once something is typed. */
    places?: Place[];
    /** Called when the palette closes, with or without a command run. */
    onclose: () => void;
  }
  let { commands, places = [], onclose }: Props = $props();

  const mac = onMac();
  let typed = $state("");
  /** The line the person went to; `null` for the first, whichever it is. */
  let at = $state<string | null>(null);
  let field: HTMLInputElement | undefined = $state();

  /** A line of the list. */
  interface Entry extends Named {
    key: string;
    shortcut?: string;
    aside?: string;
    note?: string;
    /** Does it; `word` is the other word it was found by. Gives whether it opens something. */
    go: (word: string | undefined) => unknown;
  }

  /** The commands that can be run now. */
  const runnable = (): Entry[] =>
    commands
      .all()
      .filter((command) => command.enabled?.() !== false)
      .map(({ id, shortcut }) => ({ key: id, name: commands.name(id), also: OTHER_WORDS[id], first: FIRST_FOR[id], shortcut, go: (word?: string) => commands.choose(id, word) }));
  /** What can be done: these commands, then the places. */
  const withPlaces = (now: Entry[]): Entry[] => [...now, ...places.map((place) => ({ ...place, isWhole: true }))];
  /** The commands of the list. The palette lives for one question: they are looked up as it opens, and once more when `known`. */
  let all = $state.raw(runnable());
  const found = $derived(matching(withPlaces(all), typed).filter((entry) => typed.trim() !== "" || !entry.isWhole));
  /** The rank of the highlighted line in the list. */
  const chosen = $derived(Math.max(found.findIndex((entry) => entry.key === at), 0));
  /** Whether the window knows what was done before the palette opened, and so what can be run. */
  let known = false;
  /** What was picked before that: it gives the command among those that can be run by then. */
  let picked: ((now: Entry[]) => Entry | undefined) | null = null;

  onMount(() => {
    // The box takes the keyboard as soon as it shows.
    field?.focus();
    commands.whenKnown(() => {
      known = true;
      const now = runnable();
      const entry = picked?.(withPlaces(now));
      if (entry) return entry.go(foundBy(entry, typed));
      if (!picked) all = now;
    });
  });

  /** Enter: the command highlighted; the first one is the first by the time that is known. */
  function enter(): void {
    const entry = found[chosen];
    if (known || chosen > 0) return entry && run(entry);
    const words = typed;
    picked = (now) => matching(now, words)[0];
    onclose();
  }

  /**
   * Closes the palette, which gives the keyboard back to the text, then runs a command: what is typed next is for what
   * it opens (`InOrder`).
   */
  function run(entry: Entry): void {
    const word = foundBy(entry, typed);
    if (!known) picked = (now) => now.find((one) => one.key === entry.key);
    onclose();
    if (known) commands.whenKnown(() => entry.go(word));
  }

  /** Highlights a line of the list. */
  const goTo = (rank: number) => (at = rank > 0 ? (found[rank]?.key ?? null) : null);

  function keyDown(event: KeyboardEvent): void {
    if (event.key === "Escape") onclose();
    else if (event.key === "ArrowDown") goTo(Math.min(chosen + 1, found.length - 1));
    else if (event.key === "ArrowUp") goTo(chosen - 1);
    else if (event.key === "Enter") enter();
    else return;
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
      oninput={() => (at = null)}
      onkeydown={keyDown}
    />
    <ul role="listbox">
      {#each found as entry, rank (entry.key)}
        {@const other = foundBy(entry, typed)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          role="option"
          aria-selected={rank === chosen}
          class:chosen={rank === chosen}
          class:out={entry.aside !== undefined}
          onmousemove={() => goTo(rank)}
          onclick={() => run(entry)}
        >
          <span>{entry.name}{#if other}<span class="other">{other}</span>{/if}</span>
          {#if entry.shortcut}<kbd>{shownShortcut(entry.shortcut, mac)}</kbd>{/if}
          {#if entry.aside ?? entry.note}<small>{entry.aside ?? entry.note}</small>{/if}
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
  /* A slide that the edition seen leaves out is pale, as in the strip. */
  li.out {
    color: var(--ink-soft);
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
