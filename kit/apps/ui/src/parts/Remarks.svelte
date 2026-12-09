<!--
  What decker has to say about a document or a presentation: works that are not
  found, pictures that are missing, what the typesetter refuses. A click on a remark
  about a place goes there.
-->
<script lang="ts">
  import type { Diagnostic } from "../wire/Diagnostic";
  import type { Words } from "../words/en";
  import { say } from "../words/words";

  /**
   * What has remarks: an open document or an open presentation. `reach` gives what
   * to do to show the place of a remark, `null` when it has no place to show.
   */
  export interface Remarked {
    diagnostics: Diagnostic[];
    reach(remark: Diagnostic): (() => void) | null;
  }

  interface Props {
    document: Remarked;
    /** Called after the place of a remark was shown: the keyboard goes back. */
    onwent?: () => void;
  }
  let { document, onwent }: Props = $props();

  /** The word for each severity. */
  const severities: Record<Diagnostic["severity"], keyof Words> = {
    Error: "remarks.error",
    Warning: "remarks.warning",
    Note: "remarks.note",
  };

  function go(remark: Diagnostic): void {
    const show = document.reach(remark);
    if (!show) return;
    show();
    onwent?.();
  }
</script>

<section class="remarks" aria-label={say("remarks.title")}>
  <h2>{say("remarks.title")}</h2>
  {#each document.diagnostics as remark}
    <button type="button" class={remark.severity.toLowerCase()} disabled={!document.reach(remark)} onclick={() => go(remark)}>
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
