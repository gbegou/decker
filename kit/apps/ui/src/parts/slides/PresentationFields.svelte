<!--
  What the whole presentation says of itself, under the panel of a slide: its title and its
  date, which the footers and the title slide show (`{{presentation}}`, `{{date}}`) and which go
  in the exported PDF. A new one is called by the name of its file, which is seldom its title.
  Then the size of its slides, how they are numbered, and its own editions.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { plainOf, textOf } from "../../document/plain";
  import type { Edition } from "../../wire/Edition";
  import type { Metadata } from "../../wire/Metadata";
  import type { Settings } from "../../wire/Settings";
  import type { SlideNumbers } from "../../wire/SlideNumbers";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import { say } from "../../words/words";
  import Editions from "../inspect/Editions.svelte";
  import Tags from "../inspect/Tags.svelte";
  import SlideSize from "./SlideSize.svelte";

  interface Props {
    meta: Metadata;
    settings: Settings;
    /** Its tags, but for those that decker gives a meaning to. */
    tags: string[];
    /** Runs a command on the presentation. */
    run: (command: SlideCommand) => void;
  }
  let { meta, settings, tags, run }: Props = $props();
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

  function changeEditions(edit: (copy: Edition[]) => void): void {
    const editions = structuredClone(now.editions);
    edit(editions);
    change({ editions });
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
  <SlideSize size={settings.size} {run} />
  <label data-tip={say("whole.slideNumbersHint")}>
    <span>{say("whole.slideNumbers")}</span>
    <select
      data-slide-numbers
      value={settings.slide_numbers}
      onchange={(event) => run({ type: "SetSettings", value: { ...settings, slide_numbers: event.currentTarget.value as SlideNumbers } })}
    >
      <option value="talk">{say("whole.numbersTalk")}</option>
      <option value="each">{say("whole.numbersEach")}</option>
    </select>
  </label>
  <Editions slides editions={now.editions} onchange={changeEditions} />
  <Tags {tags} onrename={(from, to) => run({ type: "RenameTag", value: { from, to } })} />
</section>

<style>
  section {
    /* Not a flex column, for its fieldsets: see controls.css. */
    display: grid;
    grid-template-columns: minmax(0, 1fr);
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
