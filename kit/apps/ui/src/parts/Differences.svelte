<!--
  What we and a co-author both changed outside the text, one card for each, in the list of
  the Review panel. Ours is used until the person chooses. The choice may change a file beside
  the document: it is made on the Rust side (decker-session, open/receive.rs).
-->
<script lang="ts">
  import { signedOn } from "../document/dates";
  import type { OpenDocument } from "../document/open.svelte";
  import type { Difference } from "../wire/Difference";
  import type { Keep } from "../wire/Keep";
  import type { ShownDifference } from "../wire/ShownDifference";
  import { say } from "../words/words";

  interface Props {
    document: OpenDocument;
    differences: ShownDifference[];
  }
  let { document, differences }: Props = $props();

  /** Why the last choice could not be made, with the difference it was about. */
  let refused = $state<{ id: number; why: string } | null>(null);

  /** How the names of the sections of the notation lists start. */
  const GROUP = "groups.";
  const isGroup = (one: Difference) => one.of === "notation" && one.name.startsWith(GROUP);

  function titleOf(one: Difference): string {
    if (isGroup(one)) return say("review.differs.group", { name: one.name.slice(GROUP.length) });
    return say(`review.differs.${one.of}`, { name: one.name });
  }

  /** Whether theirs can stay beside ours: it is there, and it is something with a name of its own. */
  function canKeepBoth(one: Difference): boolean {
    return one.theirs != null && !isGroup(one) && ["entry", "notation", "file"].includes(one.of);
  }

  async function choose(one: Difference, keep: Keep): Promise<void> {
    refused = null;
    try {
      await document.choose(one.id, keep);
    } catch (error) {
      refused = { id: one.id, why: error instanceof Error ? error.message : String(error) };
    }
  }
</script>

{#snippet side(name: string, text: string | null | undefined)}
  <p class="by">{name}</p>
  <pre>{text?.trim() ?? say("review.nothingLeft")}</pre>
{/snippet}

{#each differences as { difference: one, ours } (one.id)}
  <article class="card" aria-label={titleOf(one)} data-difference={one.id}>
    <strong>{titleOf(one)}</strong>
    <p class="by">{signedOn(one)}</p>
    <p>{say("review.bothChanged", { name: one.author })}</p>
    {#if one.of === "file"}
      <p class="by">{one.theirs ? say("review.copyKept", { file: one.theirs }) : `${say("review.theirs", { name: one.author })}: ${say("review.nothingLeft")}`}</p>
    {:else}
      {@render side(say("review.mine"), ours)}
      {@render side(say("review.theirs", { name: one.author }), one.theirs)}
    {/if}
    {#if refused?.id === one.id}
      <p class="refused" role="alert">{refused.why}</p>
    {/if}
    <div class="row">
      <button type="button" data-decide="Mine" onclick={() => choose(one, "Mine")}>{say("review.keepMine")}</button>
      <button type="button" data-decide="Theirs" onclick={() => choose(one, "Theirs")}>{say("review.takeTheirs")}</button>
      {#if canKeepBoth(one)}
        <button type="button" data-decide="Both" data-tip={say("review.keepBoth.help")} onclick={() => choose(one, "Both")}>{say("review.keepBoth")}</button>
      {/if}
    </div>
  </article>
{/each}

<style>
  article {
    margin-inline: 12px;
    border-left: 3px solid var(--warning);
  }
  .by {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  pre {
    margin: 0;
    max-height: 12em;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: var(--text-small);
  }
  .refused {
    color: var(--error);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>
