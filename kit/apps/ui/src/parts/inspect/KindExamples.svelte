<!--
  Which kind of thing the options of captions and references are about, and what they print now: a caption
  (`of` "captions") or references in a sentence, in the language of the document.
-->
<script lang="ts">
  import type { KindSample } from "../../wire/KindSample";
  import { nameOfKind } from "../../words/kindNames";
  import { say } from "../../words/words";

  interface Props {
    /** Every kind, with its example. */
    samples: readonly KindSample[];
    /** The key of the kind chosen; `null` for all of them. */
    kind: string | null;
    /** The kinds with options of their own. */
    changed: ReadonlySet<string>;
    of: "captions" | "references";
    onchoose: (kind: string | null) => void;
  }
  let { samples, kind, changed, of, onchoose }: Props = $props();

  /** Those that have options here. */
  const offered = $derived(samples.filter((sample) => (of === "captions" ? sample.has.label : sample.has.reference)));
  /** The examples: that of the kind, or the first ones, which differ most. */
  const FIRST = ["figure", "table", "equation", "section", "theorem"];
  const shown = $derived(offered.filter((sample) => (kind === null ? FIRST.includes(sample.key) : sample.key === kind)));
</script>

<label>
  <span class="name">{say("layout.kind")}</span>
  <select data-field="{of}-kind" value={kind ?? ""} onchange={(event) => onchoose(event.currentTarget.value || null)}>
    <option value="">{say("layout.allKinds")}</option>
    {#each offered as sample (sample.key)}
      <option value={sample.key}>{changed.has(sample.key) ? say("layout.kindChanged", { kind: nameOfKind(sample.key, sample.name) }) : nameOfKind(sample.key, sample.name)}</option>
    {/each}
  </select>
</label>
<div class="examples" role="group" aria-label={say("layout.example")} data-examples={of}>
  {#each shown as sample (sample.key)}
    {#if of === "captions"}
      <p><span class={sample.style}>{sample.head}{sample.separator}</span>{sample.words}</p>
    {:else}
      <p>{sample.reference}{#if sample.references}<span class="apart"></span>{sample.references}{/if}</p>
    {/if}
  {/each}
</div>

<style>
  /* Each on a line of its own, in the two columns of the fields. */
  label,
  .examples {
    grid-column: 1 / -1;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .name {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .examples {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius-small);
    background: var(--paper, transparent);
  }
  p {
    margin: 0;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .apart {
    display: inline-block;
    width: 1.5em;
  }
  .bold {
    font-weight: 700;
  }
  .italic {
    font-style: italic;
  }
  .small-caps {
    font-variant-caps: small-caps;
  }
</style>
