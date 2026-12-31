<!--
  The list of a library, the same in its three windows: the search and the keywords (`SearchFilter.svelte`), then what was
  found, one after the other. How an entry looks is given by the window (`row`); the rest is here.

  It has three shapes:
  - `rows`: rows of one height. Only those in sight are drawn: a bibliography has thousands;
  - `cards`: side by side, as many as fit: pictures;
  - `sections`: under the titles of their groups, each with buttons of its own: notations.

  In the first two, entries are chosen with the mouse or the arrows, Page Up and Down, Home and End, and with `many`
  several at once with Shift and Ctrl, as in a file manager (worked out in `library/browse.ts`). The list has the
  keyboard, not its entries: `aria-activedescendant` tells a screen reader which one the arrows are on.
-->
<script lang="ts" generics="T">
  import type { Snippet } from "svelte";
  import { onMac } from "../../commands/shortcut";
  import { clicked, drawn, moved, only, type Chosen } from "../../library/browse";
  import type { KeywordCount } from "../../wire/KeywordCount";
  import SearchFilter from "./SearchFilter.svelte";

  /** Entries under one title; the title is empty for those of no group. */
  interface Section {
    key: string;
    title: string;
    /** How deep the group is in others. */
    depth: number;
    rows: T[];
  }

  /** How entries are chosen in rows and cards. */
  interface Choice {
    chosen: Chosen;
    /** Whether several can be chosen. */
    many?: boolean;
    onchoose: (chosen: Chosen) => void;
    /** A double click, Enter. */
    onopen: () => void;
    ondelete: () => void;
  }

  interface Props {
    /** The entries found, in order; for the shape `sections`, use that. */
    items?: T[];
    sections?: Section[];
    shape: { type: "rows"; height: number } | { type: "cards" } | { type: "sections" };
    /** What names an entry, once in the list. */
    keyOf: (item: T) => string;
    row: Snippet<[T]>;
    /** What the list is of, for a screen reader. */
    label: string;
    /** What it says when it holds nothing. */
    empty: string;
    choice?: Choice;
    /** The entry files are held over. */
    over?: string | null;
    /** The search: see `SearchFilter.svelte`. */
    query: string;
    searchLabel: string;
    searchHelp?: string;
    keywords?: KeywordCount[];
    wanted?: string[];
    beside?: Snippet;
  }
  let {
    items = [],
    sections = [],
    shape,
    keyOf,
    row,
    label,
    empty,
    choice,
    over = null,
    query = $bindable(),
    searchLabel,
    searchHelp,
    keywords,
    wanted = $bindable([]),
    beside,
  }: Props = $props();

  let box: HTMLDivElement | undefined = $state();
  let search: SearchFilter | undefined = $state();
  let scrolled = $state(0);
  let seen = $state(600);

  const keys = $derived(items.map(keyOf));
  const at = $derived(choice?.chosen.at ?? null);
  const held = $derived(new Set(choice?.chosen.keys));
  /** The height of a row; 0 when all is drawn. */
  const height = $derived(shape.type === "rows" ? shape.height : 0);
  const range = $derived(height > 0 ? drawn(items.length, height, scrolled, seen) : { start: 0, end: items.length });
  const shown = $derived(items.slice(range.start, range.end));

  /** Gives the keyboard to the list. */
  export function focus(): void {
    box?.focus();
  }

  /** Gives the keyboard to the search. */
  export function find(): void {
    search?.focus();
  }

  // The entry the keyboard is on stays in view, whoever chose it.
  $effect(() => {
    const place = at === null ? -1 : keys.indexOf(at);
    if (!box || place < 0) return;
    if (height === 0) {
      box.querySelector(`#entry-${place}`)?.scrollIntoView({ block: "nearest" });
      return;
    }
    const top = place * height;
    if (top < box.scrollTop) box.scrollTop = top;
    else if (top + height > box.scrollTop + box.clientHeight) box.scrollTop = top + height - box.clientHeight;
  });

  /** How many cards stand side by side now; 1 for rows. */
  function across(): number {
    if (shape.type !== "cards" || !box) return 1;
    return getComputedStyle(box).gridTemplateColumns.split(" ").length;
  }

  const mac = onMac();
  function keyDown(event: KeyboardEvent): void {
    if (!choice) return;
    const { chosen, many = false, onchoose, onopen, ondelete } = choice;
    const mod = mac ? event.metaKey : event.ctrlKey;
    const next = mod ? null : moved(chosen, keys, event.key, many && event.shiftKey, shape.type === "cards" ? across() : null);
    if (next) onchoose(next);
    else if (many && mod && event.key.toLowerCase() === "a") onchoose({ keys, at: chosen.at ?? keys[0] ?? null, from: keys[0] ?? null });
    else if (event.key === "Enter" && !mod) onopen();
    else if (event.key === "Delete") ondelete();
    else return;
    event.preventDefault();
  }

  function click(event: MouseEvent, key: string): void {
    const several = choice?.many ? { extend: event.shiftKey, add: mac ? event.metaKey : event.ctrlKey } : { extend: false, add: false };
    choice?.onchoose(clicked(choice.chosen, keys, key, several));
  }

  /** From the search, the arrow down and Enter go to what was found. */
  function searchKey(event: KeyboardEvent): void {
    if (!choice || (event.key !== "ArrowDown" && event.key !== "Enter")) return;
    // Mod+Enter is for the window: it cites or inserts.
    if (event.ctrlKey || event.metaKey) return;
    event.preventDefault();
    event.stopPropagation();
    const first = keys[0];
    if (first !== undefined && (at === null || !keys.includes(at))) choice.onchoose(only(first));
    focus();
  }
</script>

<div class="search">
  <SearchFilter bind:this={search} bind:query bind:wanted label={searchLabel} help={searchHelp} {keywords} {beside} onkey={searchKey} />
</div>
{#if shape.type === "sections"}
  {#each sections as section (section.key)}
    {#if section.title}<h3 style:padding-left="{section.depth * 10}px">{section.title}</h3>{/if}
    {#each section.rows as item (keyOf(item))}{@render row(item)}{/each}
  {:else}
    <p class="empty">{empty}</p>
  {/each}
{:else}
  <div
    bind:this={box}
    bind:clientHeight={seen}
    class="entries {shape.type}"
    role="listbox"
    tabindex="0"
    aria-multiselectable={choice?.many}
    aria-label={label}
    aria-activedescendant={at !== null && keys.includes(at) ? `entry-${keys.indexOf(at)}` : undefined}
    onscroll={(event) => (scrolled = event.currentTarget.scrollTop)}
    onkeydown={keyDown}
  >
    <!-- As high as all the rows, for the scroll bar; cards are in the grid itself. -->
    {#if height > 0}<div class="room" style:height="{items.length * height}px"></div>{/if}
    {#each shown as item, rank (keyOf(item))}
      {@const key = keyOf(item)}
      {@const place = range.start + rank}
      <!-- The keys are those of the list, which has the keyboard. -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        id="entry-{place}"
        class="entry"
        class:card={shape.type === "cards"}
        class:at={at === key}
        class:over={over === key}
        data-entry={key}
        role="option"
        tabindex="-1"
        aria-selected={held.has(key)}
        aria-posinset={place + 1}
        aria-setsize={items.length}
        style:top={height > 0 ? `${place * height}px` : undefined}
        style:height={height > 0 ? `${height}px` : undefined}
        onclick={(event) => click(event, key)}
        ondblclick={() => choice?.onopen()}
      >
        {@render row(item)}
      </div>
    {:else}
      <p class="empty">{empty}</p>
    {/each}
  </div>
{/if}

<style>
  .search {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .entries {
    position: relative;
    outline-offset: -2px;
  }
  /* Rows have a pane of their own, which scrolls; cards scroll with what is around them. */
  .rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    background: var(--surface);
  }
  .rows .entry {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    box-sizing: border-box;
    padding: 0 var(--space-5);
    border-bottom: 1px solid var(--line);
    line-height: 1.3;
  }
  .rows .entry:hover:not([aria-selected="true"]) {
    background: var(--hover);
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    gap: var(--space-4);
  }
  .cards .entry {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
    padding: 6px;
  }
  .entry {
    cursor: default;
    user-select: none;
  }
  .entry[aria-selected="true"] {
    background: var(--accent-soft);
  }
  .cards .entry[aria-selected="true"] {
    border-color: var(--accent);
  }
  .entry.over {
    outline: 2px dashed var(--accent);
    outline-offset: -3px;
  }
  .entries:focus-visible .entry.at {
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .empty {
    grid-column: 1 / -1;
    color: var(--ink-soft);
  }
  .rows .empty {
    padding: var(--space-7) var(--space-5);
    text-align: center;
  }
</style>
