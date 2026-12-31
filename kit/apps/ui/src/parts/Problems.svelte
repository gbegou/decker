<!--
  What decker has to say about a document or a presentation: entries that are not
  found, pictures that are missing, what the typesetter refuses. A click on a problem
  about a place goes there.
-->
<script lang="ts">
  import type { Diagnostic } from "../wire/Diagnostic";
  import type { Words } from "../words/en";
  import { say, told } from "../words/words";

  /**
   * What has problems: an open document or an open presentation. `reach` gives what
   * to do to show the place of a problem, `null` when it has no place to show.
   */
  export interface HasProblems {
    diagnostics: Diagnostic[];
    reach(problem: Diagnostic): (() => void) | null;
  }

  interface Props {
    document: HasProblems;
    /** Called after the place of a problem was shown: the keyboard goes back. */
    onwent?: () => void;
  }
  let { document, onwent }: Props = $props();

  /** The word for each severity. */
  const severities: Record<Diagnostic["severity"], keyof Words> = {
    Error: "problems.error",
    Warning: "problems.warning",
    Note: "problems.note",
  };

  function go(problem: Diagnostic): void {
    const show = document.reach(problem);
    if (!show) return;
    show();
    onwent?.();
  }
</script>

<section class="pane problems" aria-label={say("problems.title")}>
  <h2 class="pane-title">{say("problems.title")}</h2>
  {#each document.diagnostics as problem}
    <button type="button" class="row-button {problem.severity.toLowerCase()}" disabled={!document.reach(problem)} onclick={() => go(problem)}>
      <strong>{say(severities[problem.severity])}</strong>
      {told(problem.message)}
      {#if problem.hint}<em>{told(problem.hint)}</em>{/if}
      {#if problem.place.type === "Elements"}
        <span class="show">{say(problem.place.value.length > 1 ? "problems.showNext" : "problems.show")}</span>
      {/if}
    </button>
  {:else}
    <p>{say("problems.empty")}</p>
  {/each}
</section>

<style>
  .problems {
    overflow: auto;
  }
  button {
    display: block;
    flex: none;
    /* With the line at its left, its words are under the title. */
    padding: 6px 12px 6px 9px;
    border: 0;
    border-left: 3px solid var(--note);
    border-radius: 0;
    color: var(--ink);
    opacity: 1;
    overflow-wrap: anywhere;
    user-select: text;
  }
  button.error {
    border-left-color: var(--error);
  }
  button.warning {
    border-left-color: var(--warning);
  }
  strong {
    display: block;
    font-size: var(--text-small);
  }
  em {
    display: block;
    color: var(--ink-soft);
  }
  .show {
    color: var(--accent);
  }
  p {
    padding: 4px 12px;
    color: var(--ink-soft);
  }
  button.error strong {
    color: var(--error);
  }
  button.warning strong {
    color: var(--warning);
  }
</style>
