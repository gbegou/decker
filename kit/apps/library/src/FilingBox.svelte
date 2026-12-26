<!--
  Before the files of entries are stored in the person's folder, or named by the pattern: how many, and
  the first ones, with the place each has and the one it gets.
-->
<script lang="ts">
  import { dialog } from "$ui/parts/dialog";
  import type { FilePlan } from "$ui/wire/FilePlan";
  import type { Filing } from "$ui/wire/Filing";
  import { say } from "$ui/words/words";

  interface Props {
    what: Filing;
    plan: FilePlan;
    /** Whether the files leave the place they have; else they are copied. */
    moves: boolean;
    onfile: () => void;
    onclose: () => void;
  }
  let { what, plan, moves, onfile, onclose }: Props = $props();

  /** How many files are shown. */
  const MOST = 8;
  const title = $derived(say(what === "Store" ? "manager.storeFiles" : "manager.renameFiles"));
  const hint = $derived(what === "Rename" ? "manager.filing.renamed" : moves ? "manager.filing.moved" : "manager.filing.copied");
</script>

<div class="veil" role="presentation">
  <div class="dialog box" role="dialog" tabindex="-1" aria-label={title} use:dialog={onclose}>
    <h2>{title}</h2>
    <p>{say(what === "Store" ? "manager.filing.store" : "manager.filing.rename", { count: plan.moves.length })}</p>
    <ul>
      {#each plan.moves.slice(0, MOST) as [from, to], rank (rank)}<li>{from} → {to}</li>{/each}
      {#if plan.moves.length > MOST}<li>{say("manager.newKeys.more", { count: plan.moves.length - MOST })}</li>{/if}
    </ul>
    {#if plan.missing > 0}<p class="hint">{say("manager.filing.missing", { count: plan.missing })}</p>{/if}
    <p class="hint">{say(hint)}</p>
    <div class="actions">
      <button type="button" onclick={onclose}>{say("manager.cancel")}</button>
      <button type="button" class="main" onclick={onfile}>{title}</button>
    </div>
  </div>
</div>

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    width: 560px;
    max-width: 100%;
    max-height: 88vh;
    overflow: auto;
    padding: 20px;
  }
  ul {
    margin: 0;
    padding-left: 1.2em;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
</style>
