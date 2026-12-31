<!--
  The entries of a library as a list: thousands of them, of which only the rows in view are
  drawn. It is walked through with the arrows, Page Up and Down, Home and End; Shift and Ctrl
  choose several, as in a file manager. What the keys and clicks choose is worked out in
  `library/browse.ts`.
-->
<script lang="ts">
  import { onMac } from "$ui/commands/shortcut";
  import Icon from "$ui/icons/Icon.svelte";
  import { clicked, drawn, moved, type Chosen } from "$ui/library/browse";
  import { authorsLine, kindLabel } from "$ui/parts/bibliography/bibEntries";
  import type { BibEntryRow } from "$ui/wire/BibEntryRow";
  import { say } from "$ui/words/words";

  interface Props {
    entries: BibEntryRow[];
    chosen: Chosen;
    /** What the list says when it holds nothing. */
    empty: string;
    /** The entry files are held over; `null` for none. */
    over: string | null;
    onchoose: (chosen: Chosen) => void;
    /** A double click, Enter. */
    onedit: () => void;
    ondelete: () => void;
  }
  let { entries, chosen, empty, over, onchoose, onedit, ondelete }: Props = $props();

  /** The height of a row; the style below makes them all this high. */
  const ROW = 56;
  let box: HTMLDivElement | undefined = $state();
  let scrolled = $state(0);
  let seen = $state(600);

  const keys = $derived(entries.map((entry) => entry.key));
  const held = $derived(new Set(chosen.keys));
  const range = $derived(drawn(entries.length, ROW, scrolled, seen));
  const rows = $derived(entries.slice(range.start, range.end));

  export function focus(): void {
    box?.focus();
  }

  // The entry the keyboard is on stays in view, whoever chose it.
  $effect(() => {
    const at = chosen.at === null ? -1 : keys.indexOf(chosen.at);
    if (!box || at < 0) return;
    const top = at * ROW;
    if (top < box.scrollTop) box.scrollTop = top;
    else if (top + ROW > box.scrollTop + box.clientHeight) box.scrollTop = top + ROW - box.clientHeight;
  });

  const mac = onMac();
  function keyDown(event: KeyboardEvent): void {
    const mod = mac ? event.metaKey : event.ctrlKey;
    const next = mod ? null : moved(chosen, keys, event.key, event.shiftKey);
    if (next) onchoose(next);
    else if (mod && event.key.toLowerCase() === "a") onchoose({ keys, at: chosen.at ?? keys[0] ?? null, from: keys[0] ?? null });
    else if (event.key === "Enter" && !mod) onedit();
    else if (event.key === "Delete") ondelete();
    else return;
    event.preventDefault();
  }
</script>

<div
  bind:this={box}
  bind:clientHeight={seen}
  class="entries"
  role="listbox"
  tabindex="0"
  aria-multiselectable="true"
  aria-label={say("manager.list")}
  aria-activedescendant={chosen.at !== null && keys.includes(chosen.at) ? `entry-${keys.indexOf(chosen.at)}` : undefined}
  onscroll={(event) => (scrolled = event.currentTarget.scrollTop)}
  onkeydown={keyDown}
>
  <div class="all" style:height="{entries.length * ROW}px">
    {#each rows as entry, rank (entry.key)}
      {@const place = range.start + rank}
      <!-- The keys are those of the list, which has the keyboard. -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        id="entry-{place}"
        class="row"
        class:at={chosen.at === entry.key}
        class:over={over === entry.key}
        data-entry={entry.key}
        role="option"
        tabindex="-1"
        aria-selected={held.has(entry.key)}
        aria-posinset={place + 1}
        aria-setsize={entries.length}
        style:top="{place * ROW}px"
        onclick={(event) => onchoose(clicked(chosen, keys, entry.key, { extend: event.shiftKey, add: mac ? event.metaKey : event.ctrlKey }))}
        ondblclick={onedit}
      >
        <span class="line">
          <span class="who">{authorsLine(entry, say("bibliography.and"), say("bibliography.etAl")) || entry.key}</span>
          <span class="year">{entry.year}</span>
          {#if entry.missing.length > 0}<span class="badge warn">{say("manager.entryIncomplete")}</span>{/if}
          {#if entry.summary}<span class="mark" data-tip={say("manager.summary")}><Icon name="note" size={13} /></span>{/if}
          {#if entry.attached.length > 0}<span class="mark" data-tip={say("manager.files")}><Icon name="file" size={13} /></span>{/if}
        </span>
        <span class="title" data-tip={entry.title}>{entry.title || kindLabel(entry.kind)}</span>
        {#if entry.container}<span class="where">{entry.container}</span>{/if}
      </div>
    {:else}
      <p class="empty">{empty}</p>
    {/each}
  </div>
</div>

<style>
  .entries {
    position: relative;
    height: 100%;
    overflow-y: auto;
    background: var(--surface);
    outline-offset: -2px;
  }
  .all {
    position: relative;
    min-height: 100%;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    box-sizing: border-box;
    height: 56px;
    padding: 0 var(--space-5);
    border-bottom: 1px solid var(--line);
    line-height: 1.3;
    cursor: default;
    user-select: none;
  }
  .row:hover {
    background: var(--hover);
  }
  .row[aria-selected="true"] {
    background: var(--accent-soft);
  }
  .row.over {
    outline: 2px dashed var(--accent);
    outline-offset: -3px;
  }
  .entries:focus-visible .row.at {
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .line {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .who,
  .title,
  .where {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .who {
    font-weight: 600;
  }
  .year {
    flex: 1;
    color: var(--ink-soft);
  }
  .mark {
    display: flex;
    color: var(--ink-soft);
  }
  .where {
    color: var(--ink-soft);
    font-size: var(--text-tiny);
  }
  .empty {
    padding: var(--space-7) var(--space-5);
    color: var(--ink-soft);
    text-align: center;
  }
</style>
