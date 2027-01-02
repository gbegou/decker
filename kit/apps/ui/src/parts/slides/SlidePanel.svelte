<!--
  The panel of the slide shown, when no element of it is selected: its name, its
  layout, its background, its section, the editions it is in, its transition.
-->
<script lang="ts">
  import type { Slide } from "../../wire/Slide";
  import type { SlideAttrs } from "../../wire/SlideAttrs";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { SLIDE, slideChanges, TRANSITION } from "../../slides/fields";
  import { BUILT_IN, tagName, tagsInUse } from "../../slides/editions";
  import { isOffLayout } from "../../slides/placeholders";
  import { say } from "../../words/words";
  import Fields from "../inspect/Fields.svelte";
  import OnlyInField from "../inspect/OnlyInField.svelte";
  import LayoutChoice from "./LayoutChoice.svelte";

  interface Props {
    slide: Slide;
    /** The presentation, for its layouts and their pictures. */
    presentation: OpenPresentation;
    /** Runs a command on the slide (it is the one shown). */
    run: (command: SlideCommand) => void;
  }
  let { slide, presentation, run }: Props = $props();
  const attrs = $derived(slide.attrs);
  /** The tags to offer. */
  const known = $derived([...BUILT_IN, ...tagsInUse(presentation.model)]);

  function change(after: SlideAttrs): void {
    for (const value of slideChanges(attrs, after)) run({ type: "ChangeSlides", value });
  }
</script>

<div class="panel" data-slide-panel={slide.id}>
  <LayoutChoice {presentation} layout={slide.attrs.layout} onchoose={(layout) => run({ type: "UseLayout", value: layout })} />
  {#if isOffLayout(presentation.model, slide)}
    <!-- The layout the slide has, given again: every text goes back to its place. -->
    <button type="button" data-layout-reset onclick={() => run({ type: "UseLayout", value: slide.attrs.layout })}>{say("inspect.resetLayout")}</button>
  {/if}
  <Fields of={attrs} groups={[SLIDE]} onchange={change} />
  <OnlyInField
    only={slide.attrs.only}
    about={`${slide.id}`}
    {known}
    name={tagName}
    hint={say("only.slideHint")}
    onchange={(value) => run({ type: "ChangeSlides", value: { type: "Only", value } })}
  />
  <Fields of={attrs} groups={TRANSITION} onchange={change} />
</div>

<style>
  .panel {
    /* Not a flex column, for its fieldsets: see controls.css. */
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
</style>
