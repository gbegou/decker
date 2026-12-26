<!--
  What an import did not take over, until the person has read it.

  Each thing is said once, with how many times it happened: a talk with forty arrows of a kind
  would be forty lines. The list scrolls by itself, so the button that closes stays in view.
-->
<script lang="ts">
  import { counted } from "../document/counted";
  import type { Diagnostic } from "../wire/Diagnostic";
  import { say } from "../words/words";

  interface Props {
    /** What the import said. */
    imported: Diagnostic[];
    /** What is said of the file now that it is open: its fonts that are missing are part of the news. */
    now: Diagnostic[];
    /** Called when the person has read it. */
    onclose: () => void;
  }
  let { imported, now, onclose }: Props = $props();

  const lines = $derived(counted([...imported, ...now.filter((one) => one.code === "typeset.font-missing")].map((one) => one.message)));
</script>

<div class="toast import" role="status">
  {say("import.done")}
  {#if lines.length > 0}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (a list that scrolls is reached by the keyboard) -->
    <ul aria-label={say("import.problems")} tabindex="0">
      {#each lines as { text, times } (text)}
        <li>{times === 1 ? text : say("import.times", { what: text, count: times })}</li>
      {/each}
    </ul>
  {/if}
  <button type="button" onclick={onclose}>{say("news.close")}</button>
</div>

<style>
  .import {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    overflow: hidden;
  }
  ul {
    min-height: 0;
    margin: 0;
    padding-left: 1.2rem;
    overflow-y: auto;
  }
  button {
    flex: none;
  }
</style>
