<!--
  A summary as it reads: paragraphs, lists, emphasis, formulas drawn by Typst, citations of
  other entries. Used in decker Library, and beside a citation in decker Write.

  Nothing in it is put in the page as HTML: it may come from an assistant or another program.
  Formulas are pictures.
-->
<script lang="ts">
  import type { Piece } from "../../library/summary";
  import { blocksOf, formulasOf } from "../../library/summary";
  import type { Spelled } from "../../wire/Spelled";

  interface Props {
    /** The summary, in Markdown. */
    text: string;
    /** Draws formulas, each an SVG. */
    draw: (symbols: Spelled[]) => Promise<(string | null)[]>;
    /** Goes to an entry that is cited; without it citations are plain words. */
    oncite?: (key: string) => void;
  }
  let { text, draw, oncite }: Props = $props();

  const blocks = $derived(blocksOf(text));
  /** The formulas that were drawn, by their source. */
  let drawings: Record<string, string> = $state({});

  $effect(() => {
    const missing = formulasOf(blocks).filter((source) => !(source in drawings));
    if (missing.length === 0) return;
    void draw(missing.map((typst) => ({ language: "en", latex: "", typst }))).then((svgs) => {
      const made = missing.flatMap((source, rank) => (svgs[rank] ? [[source, svgs[rank]]] : []));
      drawings = { ...drawings, ...(Object.fromEntries(made) as Record<string, string>) };
    });
  });
</script>

{#snippet line(pieces: Piece[])}
  {#each pieces as piece, rank (rank)}
    {#if piece.type === "strong"}<strong>{piece.text}</strong>
    {:else if piece.type === "emphasis"}<em>{piece.text}</em>
    {:else if piece.type === "code"}<code>{piece.text}</code>
    {:else if piece.type === "link"}<span data-tip={piece.address}>{piece.text}</span>
    {:else if piece.type === "cite"}{#if oncite && piece.keys[0]}<button type="button" class="link" onclick={() => oncite(piece.keys[0] ?? "")}>[{piece.text}]</button>{:else}[{piece.text}]{/if}
    {:else if piece.type === "math"}{#if drawings[piece.source]}<img class="math" src="data:image/svg+xml;utf8,{encodeURIComponent(drawings[piece.source] ?? "")}" alt={piece.source} data-tip={piece.source} />{:else}<code>{piece.source}</code>{/if}
    {:else}{piece.text}{/if}
  {/each}
{/snippet}

<div class="summary">
  {#each blocks as block, rank (rank)}
    {#if block.type === "heading"}
      <h4>{@render line(block.pieces)}</h4>
    {:else if block.type === "list"}
      <svelte:element this={block.ordered ? "ol" : "ul"}>
        {#each block.items as item, number (number)}<li>{@render line(item)}</li>{/each}
      </svelte:element>
    {:else}
      <p>{@render line(block.pieces)}</p>
    {/if}
  {/each}
</div>

<style>
  .summary {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    line-height: 1.5;
    overflow-wrap: anywhere;
    user-select: text;
  }
  h4 {
    margin: 0;
    font-size: var(--text);
  }
  ul,
  ol {
    margin: 0;
    padding-left: 1.3em;
  }
  .math {
    /* A formula is drawn at 14 points, for the managers' lists; the words here are smaller. */
    zoom: 0.76;
    max-width: 100%;
    vertical-align: middle;
  }
  /* Drawn in black, as on paper. */
  @media (prefers-color-scheme: dark) {
    .math {
      filter: invert(1);
    }
  }
</style>
