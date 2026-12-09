<!--
  The panel of the slide shown, when no element of it is selected: its name, its
  layout, its background, its section, whether it is hidden, its transition.
-->
<script lang="ts">
  import type { Slide } from "../../wire/Slide";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import { SLIDE, slideChanges } from "../../slides/fields";
  import { say } from "../../words/words";
  import Fields from "../inspect/Fields.svelte";

  interface Props {
    slide: Slide;
    /** The layouts (and themes) the slide can use, by name. */
    layouts: string[];
    /** Runs a command on the slide (it is the one shown). */
    run: (command: SlideCommand) => void;
  }
  let { slide, layouts, run }: Props = $props();
</script>

<div class="panel" data-slide-panel={slide.id}>
  <label>
    <span>{say("inspect.layout")}</span>
    <select
      data-field="layout"
      value={slide.attrs.layout ?? ""}
      onchange={(event) => run({ type: "UseLayout", value: event.currentTarget.value || null })}
    >
      <option value="">{say("inspect.noLayout")}</option>
      {#each layouts as name}
        <option value={name}>{name}</option>
      {/each}
    </select>
  </label>
  <Fields
    of={slide.attrs}
    groups={SLIDE}
    onchange={(attrs) => {
      for (const change of slideChanges(slide.attrs, attrs)) run({ type: "ChangeSlides", value: change });
    }}
  />
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  label > span {
    color: var(--ink-soft);
  }
  select {
    height: 26px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
  }
</style>
