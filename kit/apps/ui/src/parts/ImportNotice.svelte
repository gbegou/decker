<!--
  What an import did not take over, until the person has read it.

  Each thing is said once, with how many times it happened: a talk with forty arrows of a kind
  would be forty lines. The list scrolls by itself, so the button that closes stays in view.
-->
<script lang="ts">
  import { counted } from "../document/counted";
  import type { Diagnostic } from "../wire/Diagnostic";
  import { say, told } from "../words/words";

  interface Props {
    /** What the import said. */
    imported: Diagnostic[];
    /** What is said of the file now that it is open: its fonts that are missing are part of the news. */
    now: Diagnostic[];
    /** What the window can do about something the import said (its code), once: a command with its words. */
    offer?: { code: string; label: string; run: () => void };
    /** Called when the person has read it. */
    onclose: () => void;
  }
  let { imported, now, offer, onclose }: Props = $props();

  /** Whether the person has taken the offer. */
  let taken = $state(false);

  const said = $derived(imported.map((one) => told(one.message)));
  /** The fonts the import did not speak of already. */
  const fonts = $derived(now.filter((one) => one.code === "typeset.font-missing").map((one) => told(one.message)));
  const lines = $derived(counted([...said, ...fonts.filter((one) => !said.includes(one))]));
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
  {#if offer && !taken && imported.some((one) => one.code === offer.code)}
    <button type="button" data-offer onclick={() => { taken = true; offer.run(); }}>{offer.label}</button>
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
