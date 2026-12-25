<!--
  The panel of the slide shown, when no element of it is selected: its name, its
  layout, its background, its section, its visibility, its transition.
-->
<script lang="ts">
  import type { Slide } from "../../wire/Slide";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { SLIDE, slideChanges } from "../../slides/fields";
  import { isOffLayout } from "../../slides/placeholders";
  import { say } from "../../words/words";
  import Fields from "../inspect/Fields.svelte";
  import LayoutChoice from "./LayoutChoice.svelte";

  interface Props {
    slide: Slide;
    /** The presentation, for its layouts and their pictures. */
    presentation: OpenPresentation;
    /** Runs a command on the slide (it is the one shown). */
    run: (command: SlideCommand) => void;
  }
  let { slide, presentation, run }: Props = $props();
</script>

<div class="panel" data-slide-panel={slide.id}>
  <LayoutChoice {presentation} layout={slide.attrs.layout} onchoose={(layout) => run({ type: "UseLayout", value: layout })} />
  {#if isOffLayout(presentation.model, slide)}
    <!-- The layout the slide has, given again: every text goes back to its place. -->
    <button type="button" data-layout-reset onclick={() => run({ type: "UseLayout", value: slide.attrs.layout })}>{say("inspect.resetLayout")}</button>
  {/if}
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
</style>
