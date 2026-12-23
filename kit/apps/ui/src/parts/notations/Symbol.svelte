<!--
  A symbol as it prints, drawn by the program; as its source while it is drawn, and when
  Typst refuses it. It is on white, as on the page.
-->
<script lang="ts">
  import type { EntryEdit } from "../../wire/EntryEdit";
  import type { Spelled } from "../../wire/Spelled";
  import { sampleOf } from "./notations";

  interface Props {
    entry: Pick<EntryEdit, "symbol" | "arguments">;
    /** Draws symbols: an SVG for each, `null` for one that is refused. */
    draw: (symbols: Spelled[]) => Promise<(string | null)[]>;
  }
  let { entry, draw }: Props = $props();

  const sample = $derived(sampleOf(entry));
  /** The drawing, and what it is a drawing of: another symbol typed since is not it. */
  let drawn = $state.raw<{ of: string; svg: string | null } | null>(null);
  $effect(() => {
    const wanted = sample;
    if (!wanted) return;
    const of = JSON.stringify(wanted);
    // After a pause: a symbol being typed is not drawn at each letter.
    const timer = setTimeout(() => void draw([wanted]).then(([svg]) => (drawn = { of, svg: svg ?? null })), 150);
    return () => clearTimeout(timer);
  });
  const svg = $derived(drawn && sample && drawn.of === JSON.stringify(sample) ? drawn.svg : null);
  const source = $derived(entry.symbol[0]?.typst || entry.symbol[0]?.latex || "");
</script>

{#if svg}
  <img class="drawn" data-symbol src="data:image/svg+xml;utf8,{encodeURIComponent(svg)}" alt={source} data-tip={source} />
{:else}
  <code>{source || "·"}</code>
{/if}

<style>
  .drawn {
    display: block;
    max-width: 100%;
    background: var(--whiteboard);
    border-radius: var(--radius);
    padding: 1px 4px;
  }
  code {
    font-family: var(--mono);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
</style>
