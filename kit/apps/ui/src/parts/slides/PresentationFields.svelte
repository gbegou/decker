<!--
  What the whole presentation says of itself, under the panel of a slide: its title and its
  date, which the footers and the title slide show (`{{presentation}}`, `{{date}}`) and which go
  in the exported PDF. A new one is called by the name of its file, which is seldom its title.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { plainOf, textOf } from "../../document/plain";
  import type { Metadata } from "../../wire/Metadata";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import { say } from "../../words/words";

  interface Props {
    meta: Metadata;
    /** Runs a command on the presentation. */
    run: (command: SlideCommand) => void;
  }
  let { meta, run }: Props = $props();
  const kept = keptFields();

  /**
   * The title block with the changes made here, until the session gives it back: the date typed
   * right after the title starts from the new title, or it would undo it.
   */
  let now = $derived(meta);
  const title = $derived(plainOf(now.title));
  function change(changed: Partial<Metadata>): void {
    now = { ...now, ...changed };
    run({ type: "SetMetadata", value: now });
  }
</script>

<section data-presentation-fields aria-label={say("presentation.title")}>
  <h3>{say("presentation.title")}</h3>
  <label>
    <span>{say("whole.documentTitle")}</span>
    {#if title === null}
      <em>{say("whole.inSource")}</em>
    {:else}
      <input {@attach kept(() => title, (typed) => change({ title: textOf(typed.trim()) }))} />
    {/if}
  </label>
  <label>
    <span>{say("whole.date")}</span>
    <input {@attach kept(() => now.date, (typed) => change({ date: typed.trim() }))} />
  </label>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 16px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  label > span,
  em {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
</style>
