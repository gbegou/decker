<!--
  Before the keys of entries that are cited are made again, or one is typed over: which ones change, where they are cited,
  and what is to be done. Only what is open can be looked in, and the box says so.
-->
<script lang="ts">
  import { dialog } from "$ui/parts/dialog";
  import type { Citing } from "$ui/wire/Citing";
  import { say } from "$ui/words/words";
  import type { Regeneration } from "./newKeys.svelte";

  interface Props {
    what: Regeneration;
    /** Changes these entries, and has the documents at `places` follow. */
    onchange: (keys: string[], places: Citing[]) => void;
    onclose: () => void;
  }
  let { what, onchange, onclose }: Props = $props();

  /** How many lines are shown: a hundred keys cited would push the buttons off the window. */
  const MOST = 12;

  let follow = $state(true);
  const title = $derived(say(what.write ? "manager.changeKey" : "manager.newKeys"));

  const lines = $derived(
    what.citing.flatMap((one) =>
      one.counts.map(([from, times]) => ({ from, to: what.changes.find(([had]) => had === from)?.[1] ?? "", times, name: one.place.name })),
    ),
  );
  const cited = $derived(new Set(lines.map((line) => line.from)));
  const uncited = $derived(what.changes.map(([from]) => from).filter((from) => !cited.has(from)));
  const names = (some: Citing[]): string => some.map((one) => one.place.name).join(", ");
  const following = $derived(what.citing.filter((one) => one.follows));
  const keeping = $derived(what.citing.filter((one) => !one.follows && !one.reads_it));
  const losing = $derived(what.citing.filter((one) => one.reads_it && !(one.follows && follow)));

  function change(keys: string[]): void {
    onchange(keys, follow ? following : []);
  }
</script>

<div class="veil" role="presentation">
  <div class="dialog box" role="dialog" tabindex="-1" aria-label={title} use:dialog={onclose}>
    <h2>{title}</h2>
    {#if !what.write}<p>{say("manager.newKeys.count", { count: what.changes.length, cited: cited.size })}</p>{/if}
    <ul>
      {#each lines.slice(0, MOST) as line (`${line.name} ${line.from}`)}
        <li>{say("manager.newKeys.use", { from: line.from, to: line.to, count: line.times, name: line.name })}</li>
      {/each}
      {#if lines.length > MOST}<li>{say("manager.newKeys.more", { count: lines.length - MOST })}</li>{/if}
    </ul>
    {#if following.length > 0}
      <label class="check"><input type="checkbox" bind:checked={follow} />{say("manager.newKeys.follow")}</label>
    {/if}
    {#if keeping.length > 0}<p class="hint">{say("manager.newKeys.keeps", { names: names(keeping) })}</p>{/if}
    {#if losing.length > 0}<p class="hint">{say("manager.newKeys.loses", { names: names(losing) })}</p>{/if}
    <p class="hint">{say("manager.newKeys.closed")}</p>
    <div class="actions">
      <button type="button" onclick={onclose}>{say("manager.cancel")}</button>
      {#if !what.write}<button type="button" disabled={uncited.length === 0} onclick={() => change(uncited)}>{say("manager.newKeys.uncited")}</button>{/if}
      <button type="button" class="main" onclick={() => change(what.changes.map(([from]) => from))}>{say(what.write ? "manager.changeKey" : "manager.newKeys.all")}</button>
    </div>
  </div>
</div>

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    width: 520px;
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
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
</style>
