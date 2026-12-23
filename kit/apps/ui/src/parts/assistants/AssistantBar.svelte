<!--
  A line for each assistant that works on what is open: that it is there, what it last did,
  what it asks the person, and the button that stops it.

  A window puts this once, under its menus. Nothing shows when no assistant is connected.
-->
<script lang="ts">
  import type { Assistants } from "../../assistants/assistants.svelte";
  import { say } from "../../words/words";

  interface Props {
    assistants: Assistants;
  }
  let { assistants }: Props = $props();

  // The window hears of assistants for as long as it is open.
  $effect(() => assistants.listen());
</script>

{#each assistants.all as one (one.id)}
  {@const question = one.question}
  <div class="bar" class:asks={question} role={question ? "alertdialog" : "status"} aria-label={one.name} data-assistant={one.standing}>
    <span class="dot" class:working={one.standing === "Working"} aria-hidden="true"></span>
    <strong>{one.name}</strong>
    {#if question}
      <span class="what">{question.sentence}</span>
      <button type="button" data-answer="once" onclick={() => assistants.answer(one.id, question.number, "Once")}>{say("assistant.once")}</button>
      <button type="button" data-answer="while" onclick={() => assistants.answer(one.id, question.number, "WhileRunning")}>{say("assistant.while")}</button>
      <button type="button" data-answer="no" onclick={() => assistants.answer(one.id, question.number, "No")}>{say("assistant.no")}</button>
    {:else}
      <span class="what">
        {#if one.standing === "Stopped"}{say("assistant.stopped")}
        {:else if one.last === ""}{say("assistant.connected")}
        {:else}{say("assistant.last", { what: one.last })}{/if}
      </span>
    {/if}
    {#if one.standing === "Stopped"}
      <button type="button" data-assistant-stop="false" onclick={() => assistants.stop(one.id, false)}>{say("assistant.letIn")}</button>
    {:else}
      <button type="button" data-assistant-stop="true" data-tip={say("assistant.stopHelp")} onclick={() => assistants.stop(one.id, true)}>{say("assistant.stop")}</button>
    {/if}
  </div>
{/each}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 12px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
  }
  .asks {
    background: var(--warning-soft);
    padding-block: 8px;
  }
  .what {
    flex: 1;
    min-width: 0;
    color: var(--ink-soft);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* A question is read whole before it is answered. */
  .asks .what {
    color: inherit;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ink-soft);
  }
  .working {
    background: var(--accent);
  }
</style>
