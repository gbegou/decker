<!--
  What decker has to say about the document: works that are not found, pictures that
  are missing, what the typesetter refuses. A click on a remark about a place of the
  document goes there.
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import type { Diagnostic } from "../wire/Diagnostic";
  import type { Selection } from "../wire/Selection";
  import type { Words } from "../words/en";
  import { say } from "../words/words";

  interface Props {
    document: OpenDocument;
    onwent?: () => void;
  }
  let { document, onwent }: Props = $props();

  /** The word for each severity. */
  const severities: Record<Diagnostic["severity"], keyof Words> = {
    Error: "remarks.error",
    Warning: "remarks.warning",
    Note: "remarks.note",
  };

  /** What to select to show the place of a remark; `null` when it has no place. */
  function target(remark: Diagnostic): Selection | null {
    const place = remark.place;
    if (place.type === "Block") return { type: "Block", value: place.value };
    if (place.type === "Text") {
      const { block, part, start, end } = place.value;
      return {
        type: "Text",
        value: { anchor: { block, part, offset: start }, focus: { block, part, offset: end } },
      };
    }
    return null;
  }

  function go(remark: Diagnostic): void {
    const selection = target(remark);
    if (!selection) return;
    document.input({ type: "Select", value: selection });
    onwent?.();
  }
</script>

<section class="remarks" aria-label={say("remarks.title")}>
  <h2>{say("remarks.title")}</h2>
  {#each document.diagnostics as remark}
    <button type="button" class={remark.severity.toLowerCase()} disabled={!target(remark)} onclick={() => go(remark)}>
      <strong>{say(severities[remark.severity])}</strong>
      {remark.message}
      {#if remark.hint}<em>{remark.hint}</em>{/if}
    </button>
  {:else}
    <p>{say("remarks.empty")}</p>
  {/each}
</section>

<style>
  .remarks {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: auto;
    background: var(--panel);
  }
  h2 {
    margin: 0;
    padding: 10px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  button {
    border: 0;
    border-left: 3px solid var(--note);
    background: none;
    text-align: left;
    padding: 6px 10px;
    margin-bottom: 2px;
    cursor: pointer;
    flex: none;
    color: var(--ink);
  }
  button:disabled {
    cursor: default;
  }
  button:hover:not(:disabled) {
    background: var(--hover);
  }
  button.error {
    border-left-color: var(--error);
  }
  button.warning {
    border-left-color: var(--warning);
  }
  strong {
    display: block;
    font-size: 11px;
    color: var(--ink-soft);
  }
  em {
    display: block;
    color: var(--ink-soft);
  }
  p {
    margin: 0;
    padding: 4px 10px;
    color: var(--ink-soft);
  }
</style>
