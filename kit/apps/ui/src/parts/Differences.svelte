<!--
  What we and a co-author both changed outside the text, one card for each, in the list of
  the Review panel; and the lines of the title block that a script or an assistant changed while
  changes are tracked. Ours is used until the person chooses. Each side is shown as it is read: a
  reference as it prints, a symbol drawn, the fields that differ in the words of the panels;
  "Source" shows what the files have. The choice may change a file beside the document: it is
  made on the Rust side (decker-session, open/receive.rs).
-->
<script lang="ts">
  import { dayText } from "../document/dates";
  import { isGroup, lineName, lineValue, titleOf } from "../document/differences";
  import type { OpenDocument } from "../document/open.svelte";
  import type { Decision } from "../wire/Decision";
  import type { Difference } from "../wire/Difference";
  import type { Keep } from "../wire/Keep";
  import type { Readable } from "../wire/Readable";
  import type { ShownDifference } from "../wire/ShownDifference";
  import { say, told } from "../words/words";
  import Symbol from "./notations/Symbol.svelte";

  interface Props {
    document: OpenDocument;
    differences: ShownDifference[];
  }
  let { document, differences }: Props = $props();

  /** Why the last choice could not be made, with the difference it was about. */
  let refused = $state<{ id: number; why: string } | null>(null);
  /** The cards that show what the files have. */
  let inSource = $state<Record<number, boolean>>({});

  /** Whether theirs can stay beside ours: it is there, and it is something with a name of its own. */
  function canKeepBoth(one: Difference): boolean {
    return one.theirs != null && !isGroup(one) && ["entry", "notation", "file"].includes(one.of);
  }

  /** Whether a side has something to show besides its source: what cannot be read is shown as it is written. */
  function canRead(read: Readable | null): read is Readable {
    return read !== null && (read.reference !== "" || read.symbol !== null || read.lines.length > 0);
  }

  /** Accepts or rejects a line of the title block that waits because changes are tracked. */
  function decide(one: Difference, decision: Decision): void {
    document.run({ type: "Decide", value: { scope: { type: "Difference", value: one.id }, decision } });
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

{#snippet reference(html: string)}
  <!-- eslint-disable-next-line svelte/no-at-html-tags -- written by decker, which escapes what the entry has -->
  <p>{@html html}</p>
{/snippet}

{#snippet side(one: Difference, name: string, text: string | null | undefined, read: Readable | null, alone: boolean, same: boolean)}
  <div class="side">
    <p class="by">{name}</p>
    {#if text == null}
      <p>{say("review.nothingLeft")}</p>
    {:else if inSource[one.id] || !canRead(read)}
      <pre>{text.trim()}</pre>
    {:else}
      {#if read.reference && !same}
        {@render reference(read.reference)}
      {/if}
      {#if read.symbol}
        {@const { typst, latex } = read.symbol}
        <Symbol entry={{ symbol: [{ language: "", typst, latex }], arguments: read.symbol.arguments }} draw={(symbols) => document.drawSymbols(symbols)} />
      {/if}
      <!-- Beside a reference, only what differs is of use: alone, the reference says it all. -->
      {#if !(read.reference && alone)}
        {#each read.lines as line}
          {@const label = lineName(one, line)}
          <p>{#if label}<span class="name">{label}</span>{/if} {lineValue(one, line)}</p>
        {/each}
      {/if}
    {/if}
  </div>
{/snippet}

{#each differences as { difference: one, ours, ours_read, theirs_read } (one.id)}
  {@const alone = ours == null || one.theirs == null}
  <!-- Both print one reference: it is shown once, over the fields that differ. -->
  {@const same = !!ours_read?.reference && ours_read.reference === theirs_read?.reference}
  <article class="card" aria-label={titleOf(one)} data-difference={one.id}>
    <div class="head">
      <strong>{titleOf(one)}</strong>
      {#if one.of !== "file"}
        <button
          type="button"
          class="quiet"
          data-tip={say("review.source.help")}
          aria-pressed={inSource[one.id] ?? false}
          onclick={() => (inSource[one.id] = !inSource[one.id])}>{say("review.source")}</button
        >
      {/if}
    </div>
    {#if one.of === "file"}
      <p class="by">{one.theirs ? say("review.copyKept", { file: one.theirs }) : `${say("review.theirs", { name: one.author })}: ${say("review.nothingLeft")}`}</p>
    {:else}
      {#if ours_read && same && !inSource[one.id]}
        {@render reference(ours_read.reference)}
      {/if}
      {@render side(one, say(one.proposed ? "review.now" : "review.mine"), ours, ours_read, alone, same)}
      {@render side(one, one.proposed ? say("review.proposedValue") : say("review.theirs", { name: one.author }), one.theirs, theirs_read, alone, same)}
    {/if}
    <p class="by">
      {one.proposed ? one.author || say("review.noAuthor") : say("review.bothChanged", { name: one.author })}
      {dayText(one.date)}
    </p>
    {#if refused?.id === one.id}
      <p class="refused" role="alert">{told(refused.why)}</p>
    {/if}
    <div class="row">
      {#if one.proposed}
        <button type="button" data-decide="Accept" onclick={() => decide(one, "Accept")}>{say("review.accept")}</button>
        <button type="button" data-decide="Reject" onclick={() => decide(one, "Reject")}>{say("review.reject")}</button>
      {:else}
        <button type="button" data-decide="Mine" onclick={() => choose(one, "Mine")}>{say("review.keepMine")}</button>
        <button type="button" data-decide="Theirs" onclick={() => choose(one, "Theirs")}>{say("review.takeTheirs")}</button>
      {/if}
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
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .by,
  .name {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 2px;
    align-items: flex-start;
  }
  pre {
    margin: 0;
    max-height: 12em;
    max-width: 100%;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: var(--text-small);
  }
  .refused {
    color: var(--error);
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 6px;
    overflow-wrap: anywhere;
  }
  .head button {
    flex: none;
    margin-block: -4px;
  }
  /* The buttons stay in sight while a card longer than the panel is read: at the foot of the panel, over the
     12px it leaves under its last card. All three are on one line, to leave the most to what is read. */
  .row {
    position: sticky;
    bottom: -12px;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-bottom: -4px;
    padding-block: 4px;
    background: var(--surface);
  }
  .row button {
    padding-inline: 6px;
  }
</style>
