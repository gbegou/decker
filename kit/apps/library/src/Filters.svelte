<!--
  The side of a bibliography: what the list can be reduced to. What needs the person (to
  complete, duplicates, proposals) comes first and only shows when there is some.
-->
<script lang="ts">
  import { isSame, isToRead, kindsOf, type Filter } from "$ui/library/browse";
  import { kindLabel } from "$ui/parts/bibliography/bibEntries";
  import type { OpenPlace } from "$ui/wire/OpenPlace";
  import type { BibEntries } from "$ui/wire/BibEntries";
  import { say } from "$ui/words/words";

  interface Props {
    entries: BibEntries;
    filter: Filter;
    places: OpenPlace[];
    onfilter: (filter: Filter) => void;
    /** Reduces the list to what a document cites. */
    oncited: (place: string, name: string) => void;
    /** Asks for a document that is not open. */
    onother: () => void;
    /** Shows the keywords, to rename and merge them. */
    onkeywords: () => void;
  }
  let { entries, filter, places, onfilter, oncited, onother, onkeywords }: Props = $props();

  /** How many keywords show at first: a library may have hundreds. */
  let most = $state(12);

  const count = $derived({
    all: entries.entries.length,
    incomplete: entries.entries.filter((entry) => entry.missing.length > 0).length,
    unread: entries.entries.filter(isToRead).length,
    duplicates: entries.duplicates.flat().length,
  });
  const WORDS = { all: "manager.all", incomplete: "manager.incomplete", unread: "manager.toRead", duplicates: "manager.duplicates" } as const;
  const simple = $derived((["all", "incomplete", "unread", "duplicates"] as const).filter((type) => type === "all" || count[type] > 0 || filter.type === type));
  /** A document that is not open and was chosen stays listed while it is the filter. */
  const other = $derived(filter.type === "cited" && !places.some((one) => one.place === filter.place) ? filter : null);
</script>

{#snippet choice(one: Filter, name: string, number: number | null)}
  <button type="button" class="row-button" aria-pressed={isSame(filter, one)} onclick={() => onfilter(one)}>
    <span class="name">{name}</span>{#if number !== null}<span class="number">{number}</span>{/if}
  </button>
{/snippet}

<nav aria-label={say("manager.filters")}>
  {#each simple as type (type)}{@render choice({ type }, say(WORDS[type]), count[type])}{/each}
  <h3>{say("manager.citedIn")}</h3>
  {#each places as place (place.place)}
    <button type="button" class="row-button" data-tip={place.place} aria-pressed={filter.type === "cited" && filter.place === place.place} onclick={() => oncited(place.place, place.name)}>
      <span class="name">{place.name}</span>
    </button>
  {/each}
  {#if other}{@render choice(other, other.name, other.keys.length)}{/if}
  <button type="button" class="row-button" onclick={onother}><span class="name">{say("manager.otherDocument")}</span></button>
  {#if entries.keywords.length > 0}
    <h3>
      {say("manager.keywords")}
      <button type="button" class="link" onclick={onkeywords}>{say("manager.editKeywords")}</button>
    </h3>
    {#each entries.keywords.slice(0, most) as word (word.keyword)}
      {@render choice({ type: "keyword", value: word.keyword }, word.keyword, word.count)}
    {/each}
    {#if entries.keywords.length > most}
      <button type="button" class="link more" onclick={() => (most = entries.keywords.length)}>{say("library.showMore", { count: entries.keywords.length - most })}</button>
    {/if}
  {/if}
  {#if entries.entries.length > 0}
    <h3>{say("manager.types")}</h3>
    {#each kindsOf(entries.entries) as [kind, number] (kind)}{@render choice({ type: "kind", value: kind }, kindLabel(kind), number)}{/each}
  {/if}
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    height: 100%;
    box-sizing: border-box;
    padding: var(--space-4) var(--space-3);
    overflow-y: auto;
  }
  h3 {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0 var(--space-4);
    padding: var(--space-5) var(--space-4) var(--space-2);
    color: var(--ink-soft);
  }
  h3 .link,
  .more {
    font-size: var(--text-small);
    font-weight: 400;
  }
  .more {
    padding: var(--space-2) var(--space-4);
  }
  .name {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .row-button {
    flex: none;
    min-height: 26px;
    padding: 2px 8px;
  }
  .row-button[aria-pressed="true"] {
    background: var(--accent-soft);
  }
  .number {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>
